//! Torrent support (magnet and `.torrent`) built on librqbit: implements
//! [`rafaga_core::torrent::TorrentRunner`]. Design and findings in
//! `docs/torrent.md`.
//!
//! The session is created on first use, so a user who never opens a torrent
//! never joins the DHT or opens a listening port. librqbit's own persistence
//! is off: Ráfaga's database keeps the metainfo and the file selection, and
//! a resumed torrent re-checks the pieces already on disk.

use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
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
            _ => dir.join(sanitize_file_name(&self.name)),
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
}

impl LibrqbitRunner {
    pub fn new(config: Config) -> Self {
        Self {
            inner: Arc::new(Inner {
                config,
                session: OnceCell::new(),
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

        let handle = match self.managed(&record.info_hash) {
            Some(h) => {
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
            None => session
                .add_torrent(
                    AddTorrent::from_bytes(info.metainfo.clone()),
                    Some(AddTorrentOptions {
                        only_files: only.clone(),
                        // Resume over what is already on disk (pieces are re-checked).
                        overwrite: true,
                        output_folder: Some(info.output_folder(&dir).to_string_lossy().into()),
                        initial_peers: self.initial_peers(),
                        ratelimits: LimitsConfig {
                            download_bps: u32::try_from(limits.own.rate())
                                .ok()
                                .and_then(NonZeroU32::new),
                            upload_bps: None,
                        },
                        ..Default::default()
                    }),
                )
                .await
                .map_err(err)?
                .into_handle()
                .ok_or_else(|| Error::Torrent("torrent was not added".into()))?,
        };

        // Bytes counted by the data saver: received plus sent, since the
        // live counters start (they restart from zero after a pause).
        let mut counted = 0u64;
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
        }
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
