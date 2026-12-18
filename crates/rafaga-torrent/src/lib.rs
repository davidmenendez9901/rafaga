//! Torrent support (magnet and `.torrent`) built on librqbit: implements
//! [`rafaga_core::torrent::TorrentRunner`]. Design and findings in
//! `docs/torrent.md`.
//!
//! The session is created on first use, so a user who never opens a torrent
//! never joins the DHT or opens a listening port. librqbit's own persistence
//! is off: Ráfaga's database keeps the metainfo and the file selection, and
//! a resumed torrent re-checks the pieces already on disk.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use librqbit::api::TorrentIdOrHash;
use librqbit::dht::{DhtPersistenceConfig, Id20};
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ListenerMode, ListenerOptions, Magnet,
    ManagedTorrent, Session, SessionOptions, ValidatedTorrentMetaV1Info,
};
use rafaga_core::db::TorrentRecord;
use rafaga_core::probe::sanitize_file_name;
use rafaga_core::ratelimit::{RateLimiter, leftover_budget};
use rafaga_core::torrent::{BoxFuture, TorrentProgress, TorrentRun, TorrentRunner};
use rafaga_core::{Error, Result, RunOutcome};
use tokio::sync::OnceCell;

/// How the torrent session connects.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where the DHT routing table is kept between runs (`dht.json`).
    pub data_dir: PathBuf,
    /// DHT, needed by magnets without trackers. Off in tests.
    pub dht: bool,
    /// Listen on 127.0.0.1 only, TCP only (tests).
    pub localhost_only: bool,
    /// Peers to contact besides trackers and DHT (tests).
    pub extra_peers: Vec<SocketAddr>,
}

impl Config {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            dht: true,
            localhost_only: false,
            extra_peers: Vec::new(),
        }
    }
}

/// A torrent's name, info hash and files, for the file picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentInfo {
    /// Lowercase hex.
    pub info_hash: String,
    pub name: String,
    /// Path inside the torrent and size, in torrent order (the index is
    /// what `only_files` refers to).
    pub files: Vec<(PathBuf, u64)>,
    /// The `.torrent` bytes (also when resolved from a magnet).
    pub metainfo: Vec<u8>,
}

impl TorrentInfo {
    /// Sum of the sizes of the selected files (`None` = all).
    pub fn selected_size(&self, only_files: Option<&[usize]>) -> u64 {
        self.files
            .iter()
            .enumerate()
            .filter(|(i, _)| only_files.is_none_or(|f| f.contains(i)))
            .map(|(_, (_, len))| len)
            .sum()
    }

    /// Where the torrent goes in `dir`: a single file directly, several in
    /// a folder named after the torrent (librqbit's layout).
    pub fn root_in(&self, dir: &Path) -> PathBuf {
        match self.files.as_slice() {
            [(single, _)] => dir.join(single),
            _ => {
                // Never the download folder itself (a torrent named "..").
                let name = sanitize_file_name(&self.name);
                dir.join(if name.is_empty() {
                    &self.info_hash
                } else {
                    &name
                })
            }
        }
    }

    fn output_folder(&self, dir: &Path) -> PathBuf {
        if self.files.len() == 1 {
            dir.to_path_buf()
        } else {
            self.root_in(dir)
        }
    }
}

/// Reads a `.torrent` file's contents.
pub fn parse_torrent(bytes: &[u8]) -> Result<TorrentInfo> {
    let t = librqbit::torrent_from_bytes(bytes).map_err(err)?;
    let info_hash = t.info_hash.as_string();
    let info = t.info.data.validate().map_err(err)?;
    let mut parsed = info_of(&info, info_hash)?;
    parsed.metainfo = bytes.to_vec();
    Ok(parsed)
}

/// Info hash (lowercase hex) and display name (`dn`) of a magnet link.
pub fn parse_magnet(url: &str) -> Result<(String, Option<String>)> {
    let m = Magnet::parse(url).map_err(err)?;
    let hash = m
        .as_id20()
        .ok_or_else(|| Error::Torrent("only BitTorrent v1 magnets are supported".into()))?;
    Ok((hash.as_string(), m.name))
}

fn info_of<B: AsRef<[u8]>>(
    info: &ValidatedTorrentMetaV1Info<B>,
    info_hash: String,
) -> Result<TorrentInfo> {
    let mut files = Vec::new();
    for f in info.iter_file_details() {
        files.push((f.filename.to_pathbuf(), f.len));
    }
    let name = info
        .name()
        .map(|n| n.into_owned())
        .unwrap_or_else(|| info_hash.clone());
    Ok(TorrentInfo {
        info_hash,
        name,
        files,
        metainfo: Vec::new(),
    })
}

/// Sets the torrent session's download limit. Every `set` builds a new
/// librqbit limiter with a full second of burst, so it only follows real
/// changes (see [`needs_update`]).
fn set_session_budget(session: &Session, budget: Option<u64>) {
    let current = session
        .ratelimits
        .get_download_bps()
        .map(|b| u64::from(b.get()));
    if needs_update(current, budget) {
        session.ratelimits.set_download_bps(budget.map(|b| {
            NonZeroU32::new(u32::try_from(b).unwrap_or(u32::MAX)).unwrap_or(NonZeroU32::MIN)
        }));
    }
}

/// Whether the session limit should move from `current` to `budget`:
/// on/off changes always, otherwise only beyond 20 %.
fn needs_update(current: Option<u64>, budget: Option<u64>) -> bool {
    match (current, budget) {
        (Some(c), Some(b)) => c.abs_diff(b) * 5 > c,
        (c, b) => c.is_some() != b.is_some(),
    }
}

fn err(e: impl std::fmt::Display) -> Error {
    Error::Torrent(format!("{e:#}"))
}

#[derive(Clone)]
pub struct LibrqbitRunner {
    inner: Arc<Inner>,
}

struct Inner {
    config: Config,
    session: OnceCell<Arc<Session>>,
    /// Own limit each torrent was added with (info hash → bytes/s).
    own_limits: Mutex<HashMap<String, u64>>,
    /// Bytes torrents charged to the global limiter.
    torrent_bytes: Arc<AtomicU64>,
    coordinator: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl LibrqbitRunner {
    pub fn new(config: Config) -> Self {
        Self {
            inner: Arc::new(Inner {
                config,
                session: OnceCell::new(),
                own_limits: Default::default(),
                torrent_bytes: Default::default(),
                coordinator: Default::default(),
            }),
        }
    }

    /// Lists a magnet's files (fetches the metadata from peers; can take a
    /// while) or a `.torrent`'s, without downloading anything.
    pub async fn inspect_magnet(&self, magnet: &str) -> Result<TorrentInfo> {
        self.inner.resolve(magnet).await
    }

    /// Stops every torrent (app exit).
    pub async fn shutdown(&self) {
        if let Some(t) = self.inner.coordinator.lock().unwrap().take() {
            t.abort();
        }
        if let Some(s) = self.inner.session.get() {
            s.stop().await;
        }
    }
}

impl Inner {
    async fn session(&self) -> Result<&Arc<Session>> {
        self.session
            .get_or_try_init(|| async {
                let c = &self.config;
                std::fs::create_dir_all(&c.data_dir)?;
                let mut listen = ListenerOptions {
                    enable_upnp_port_forwarding: false,
                    ..Default::default()
                };
                if c.localhost_only {
                    listen.mode = ListenerMode::TcpOnly;
                    listen.listen_addr = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
                }
                let opts = SessionOptions {
                    dht: c.dht.then(|| librqbit::DhtSessionConfig {
                        persistence: Some(DhtPersistenceConfig {
                            config_filename: Some(c.data_dir.join("dht.json")),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    disable_local_service_discovery: true,
                    listen: Some(listen),
                    fastresume: false,
                    persistence: None,
                    ..Default::default()
                };
                tracing::info!(dht = c.dht, "starting torrent session");
                Session::new_with_opts(c.data_dir.clone(), opts)
                    .await
                    .map_err(err)
            })
            .await
    }

    fn initial_peers(&self) -> Option<Vec<SocketAddr>> {
        let p = &self.config.extra_peers;
        (!p.is_empty()).then(|| p.clone())
    }

    async fn resolve(&self, magnet: &str) -> Result<TorrentInfo> {
        let session = self.session().await?;
        let res = session
            .add_torrent(
                AddTorrent::from_url(magnet),
                Some(AddTorrentOptions {
                    list_only: true,
                    initial_peers: self.initial_peers(),
                    ..Default::default()
                }),
            )
            .await
            .map_err(err)?;
        let AddTorrentResponse::ListOnly(l) = res else {
            return Err(Error::Torrent("unexpected answer to a file listing".into()));
        };
        let mut info = info_of(&l.info, l.info_hash.as_string())?;
        info.metainfo = l.torrent_bytes.to_vec();
        Ok(info)
    }

    fn managed(&self, info_hash: &str) -> Option<Arc<ManagedTorrent>> {
        let hash = Id20::from_str(info_hash).ok()?;
        self.session.get()?.get(TorrentIdOrHash::Hash(hash))
    }

    async fn run(&self, run: TorrentRun) -> Result<RunOutcome> {
        let TorrentRun {
            id,
            record,
            file_path,
            limits,
            cancel,
            db,
            progress,
        } = run;
        let session = self.session().await?.clone();
        let dir = file_path
            .parent()
            .ok_or_else(|| Error::Torrent("no download folder".into()))?
            .to_path_buf();

        // Metadata: stored, or fetched from peers for a new magnet.
        let info = match &record.metainfo {
            Some(bytes) => parse_torrent(bytes)?,
            None => {
                let magnet = record
                    .magnet
                    .as_deref()
                    .ok_or_else(|| Error::Torrent("neither metadata nor magnet".into()))?;
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => return Ok(RunOutcome::Paused),
                    info = self.resolve(magnet) => info?,
                }
            }
        };
        let only = record.only_files.clone();
        let total = info.selected_size(only.as_deref());
        db.set_torrent_metainfo(id, &info.metainfo, &info.root_in(&dir), total)?;

        let own = limits.own.rate();
        self.start_coordinator(&session, &limits.global);
        let mut handle = match self.managed(&record.info_hash) {
            Some(h) if self.applied_own(&record.info_hash) == Some(own) => {
                if let Some(files) = &only {
                    session
                        .update_only_files(&h, &files.iter().copied().collect())
                        .await
                        .map_err(err)?;
                }
                if h.is_paused() {
                    session.unpause(&h).await.map_err(err)?;
                }
                h
            }
            existing => {
                if let Some(h) = existing {
                    session
                        .delete(TorrentIdOrHash::Id(h.id()), false)
                        .await
                        .map_err(err)?;
                }
                self.add(&session, &record, &info, &dir, own).await?
            }
        };

        // Counters of the live torrent (they restart from zero after a
        // pause or a re-add): received+sent for the data saver, received
        // for the shared global limit.
        let mut counted = 0u64;
        let mut fetched = 0u64;
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let stopped = tokio::select! {
                biased;
                _ = cancel.cancelled() => true,
                _ = tick.tick() => false,
            };
            let stats = handle.stats();
            if let Some(e) = &stats.error {
                return Err(Error::Torrent(e.clone()));
            }
            let (speed, peers) = match &stats.live {
                Some(l) => {
                    let moved = l.snapshot.fetched_bytes + l.snapshot.uploaded_bytes;
                    if let Some(usage) = &limits.usage {
                        usage.add(moved.saturating_sub(counted));
                    }
                    counted = counted.max(moved);
                    // Debt in the shared bucket slows HTTP transfers down.
                    let got = l.snapshot.fetched_bytes.saturating_sub(fetched);
                    if got > 0 {
                        limits.global.reserve(got);
                        self.torrent_bytes.fetch_add(got, Ordering::Relaxed);
                    }
                    fetched = fetched.max(l.snapshot.fetched_bytes);
                    (
                        l.download_speed.as_bytes() as f64,
                        l.snapshot.peer_stats.live as usize,
                    )
                }
                None => (0.0, 0),
            };
            // Per selected file: whole pieces also cover parts of unselected
            // files, so `progress_bytes` overshoots the selection.
            let downloaded: u64 = stats
                .file_progress
                .iter()
                .enumerate()
                .filter(|(i, _)| only.as_deref().is_none_or(|f| f.contains(i)))
                .map(|(_, b)| b)
                .sum();
            progress(TorrentProgress {
                downloaded: downloaded.min(total),
                total: Some(total),
                speed,
                peers,
            });
            if stats.finished {
                // Seeding with its own limits comes in Sprint 13; until then
                // a finished torrent stops sharing.
                session.pause(&handle).await.map_err(err)?;
                return Ok(RunOutcome::Completed);
            }
            if stopped {
                if !handle.is_paused() {
                    session.pause(&handle).await.map_err(err)?;
                }
                return Ok(RunOutcome::Paused);
            }
            // librqbit fixes a torrent's own limit when it is added: a new
            // limit means adding it again (the pieces on disk are re-checked).
            let own_now = limits.own.rate();
            if self.applied_own(&record.info_hash) != Some(own_now) {
                tracing::info!(id, own_now, "applying the new torrent speed limit");
                session
                    .delete(TorrentIdOrHash::Id(handle.id()), false)
                    .await
                    .map_err(err)?;
                handle = self.add(&session, &record, &info, &dir, own_now).await?;
                counted = 0;
                fetched = 0;
            }
        }
    }

    fn applied_own(&self, info_hash: &str) -> Option<u64> {
        self.own_limits.lock().unwrap().get(info_hash).copied()
    }

    async fn add(
        &self,
        session: &Arc<Session>,
        record: &TorrentRecord,
        info: &TorrentInfo,
        dir: &Path,
        own: u64,
    ) -> Result<Arc<ManagedTorrent>> {
        // A stored magnet's metainfo has no tracker list: keep the magnet's.
        let trackers = record
            .magnet
            .as_deref()
            .and_then(|m| Magnet::parse(m).ok())
            .map(|m| m.trackers)
            .filter(|t| !t.is_empty());
        let handle = session
            .add_torrent(
                AddTorrent::from_bytes(info.metainfo.clone()),
                Some(AddTorrentOptions {
                    only_files: record.only_files.clone(),
                    // Resume over what is already on disk (pieces are re-checked).
                    overwrite: true,
                    output_folder: Some(info.output_folder(dir).to_string_lossy().into()),
                    initial_peers: self.initial_peers(),
                    trackers,
                    ratelimits: LimitsConfig {
                        download_bps: u32::try_from(own).ok().and_then(NonZeroU32::new),
                        upload_bps: None,
                    },
                    ..Default::default()
                }),
            )
            .await
            .map_err(err)?
            .into_handle()
            .ok_or_else(|| Error::Torrent("torrent was not added".into()))?;
        self.own_limits
            .lock()
            .unwrap()
            .insert(record.info_hash.clone(), own);
        Ok(handle)
    }

    /// Once per second, gives the torrent session its share of the global
    /// limit (see [`leftover_budget`]). Other transfers are active when the
    /// shared bucket saw more bytes than torrents charged to it.
    fn start_coordinator(&self, session: &Arc<Session>, global: &Arc<RateLimiter>) {
        let mut slot = self.coordinator.lock().unwrap();
        if slot.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        // Before the first torrent starts: the task's first tick may come
        // after a fast peer already delivered everything.
        set_session_budget(session, leftover_budget(global.rate(), false));
        let session = Arc::downgrade(session);
        let global = global.clone();
        let torrent_bytes = self.torrent_bytes.clone();
        *slot = Some(tokio::spawn(async move {
            let mut last_total = global.consumed();
            let mut last_torrent = torrent_bytes.load(Ordering::Relaxed);
            // Seconds since another transfer last reserved bytes: a throttled
            // HTTP download reserves one chunk and then waits, so a quiet
            // second does not mean it is gone.
            let mut idle = u32::MAX;
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            loop {
                tick.tick().await;
                let Some(session) = session.upgrade() else {
                    return;
                };
                let total = global.consumed();
                let torrent = torrent_bytes.load(Ordering::Relaxed);
                let others = (total - last_total).saturating_sub(torrent - last_torrent);
                (last_total, last_torrent) = (total, torrent);
                idle = if others > 0 {
                    0
                } else {
                    idle.saturating_add(1)
                };
                set_session_budget(&session, leftover_budget(global.rate(), idle < 3));
            }
        }));
    }

    async fn remove(
        &self,
        record: TorrentRecord,
        file_path: PathBuf,
        delete_files: bool,
    ) -> Result<()> {
        let session = self.session().await?.clone();
        let handle = match self.managed(&record.info_hash) {
            Some(h) => Some(h),
            // Not running since the app started: load it paused so librqbit
            // deletes exactly the torrent's files.
            None if delete_files => match (&record.metainfo, file_path.parent()) {
                (Some(bytes), Some(dir)) => {
                    let info = parse_torrent(bytes)?;
                    session
                        .add_torrent(
                            AddTorrent::from_bytes(bytes.clone()),
                            Some(AddTorrentOptions {
                                paused: true,
                                overwrite: true,
                                only_files: record.only_files.clone(),
                                output_folder: Some(
                                    info.output_folder(dir).to_string_lossy().into(),
                                ),
                                ..Default::default()
                            }),
                        )
                        .await
                        .map_err(err)?
                        .into_handle()
                }
                _ => None,
            },
            None => None,
        };
        if let Some(h) = handle {
            session
                .delete(TorrentIdOrHash::Id(h.id()), delete_files)
                .await
                .map_err(err)?;
        }
        Ok(())
    }
}

impl TorrentRunner for LibrqbitRunner {
    fn run(&self, run: TorrentRun) -> BoxFuture<Result<RunOutcome>> {
        let inner = self.inner.clone();
        Box::pin(async move { inner.run(run).await })
    }

    fn remove(
        &self,
        record: TorrentRecord,
        file_path: PathBuf,
        delete_files: bool,
    ) -> BoxFuture<Result<()>> {
        let inner = self.inner.clone();
        Box::pin(async move { inner.remove(record, file_path, delete_files).await })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A single-file .torrent whose file name is `name`.
    fn single(name: &str) -> Vec<u8> {
        let mut t = format!(
            "d4:infod6:lengthi5e4:name{}:{name}12:piece lengthi16384e6:pieces20:",
            name.len()
        )
        .into_bytes();
        t.extend_from_slice(&[7u8; 20]);
        t.extend_from_slice(b"ee");
        t
    }

    #[test]
    fn file_names_cannot_leave_the_download_folder() {
        let ok = parse_torrent(&single("ubuntu.iso")).unwrap();
        assert_eq!(ok.root_in(Path::new("/dl")), Path::new("/dl/ubuntu.iso"));
        for bad in ["..", "../evil", "/etc/passwd", "a\\..\\b"] {
            assert!(parse_torrent(&single(bad)).is_err(), "{bad} accepted");
        }
        // A multi-file torrent's folder is named after it, never "..".
        let multi = TorrentInfo {
            info_hash: "abc".into(),
            name: "..".into(),
            files: vec![("a".into(), 1), ("b".into(), 1)],
            metainfo: Vec::new(),
        };
        assert_eq!(multi.root_in(Path::new("/dl")), Path::new("/dl/abc"));
    }

    #[test]
    fn session_limit_follows_only_real_changes() {
        assert!(needs_update(None, Some(1000)));
        assert!(needs_update(Some(1000), None));
        assert!(!needs_update(None, None));
        assert!(!needs_update(Some(1000), Some(1100)));
        assert!(needs_update(Some(1000), Some(1300)));
        assert!(needs_update(Some(1000), Some(700)));
    }
}
