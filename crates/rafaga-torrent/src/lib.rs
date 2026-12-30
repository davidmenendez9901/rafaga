//! Torrent support (magnet and `.torrent`) built on librqbit: implements
//! [`rafaga_core::torrent::TorrentRunner`]. Design and findings in
//! `docs/torrent.md`.
//!
//! The session is created on first use, so a user who never opens a torrent
//! never joins the DHT or opens a listening port. librqbit's own persistence
//! is off: Ráfaga's database keeps the metainfo and the file selection, and
//! a resumed torrent re-checks the pieces already on disk.

mod storage;
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use librqbit::TorrentStatsState;
use librqbit::api::TorrentIdOrHash;
use librqbit::dht::{DhtPersistenceConfig, Id20};
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ListenerMode, ListenerOptions, Magnet,
    ManagedTorrent, PeerConnectionOptions, Session, SessionOptions, ValidatedTorrentMetaV1Info,
};
use rafaga_core::datasaver::Usage;
use rafaga_core::db::{SeedState, TorrentRecord};
use rafaga_core::probe::sanitize_file_name;
use rafaga_core::ratelimit::{RateLimiter, leftover_budget};
use rafaga_core::torrent::{
    BoxFuture, SeedReport, SeedReporter, TorrentProgress, TorrentRun, TorrentRunner,
};
use rafaga_core::{Error, Result, RunOutcome};
use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;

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
    /// How often seeding is checked against its limits and reported.
    pub seed_tick: Duration,
}

impl Config {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            dht: true,
            localhost_only: false,
            extra_peers: Vec::new(),
            seed_tick: Duration::from_secs(5),
        }
    }
}

/// How long a connected peer may stay silent before it is dropped. librqbit
/// waits 10 s, then retries the peer after 10 s, 1 min, 6 min, 36 min… In a
/// small swarm, peers that keep us choked for a while (normal: they serve
/// others first) were all dropped within a minute and the torrent sat at 0
/// connections. Other clients wait about two minutes (keep-alives come
/// every two minutes).
const PEER_SILENCE: Duration = Duration::from_secs(150);

fn peer_opts() -> Option<PeerConnectionOptions> {
    Some(PeerConnectionOptions {
        read_write_timeout: Some(PEER_SILENCE),
        ..Default::default()
    })
}

/// Files fetched at once when a torrent downloads in order: the next one
/// starts while the last pieces of the current one trickle in.
const IN_ORDER: usize = 2;

/// Orders names as people read them: numbers by value (E2 before E10),
/// letters ignoring case. Same order as the desktop file list.
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.next_if(char::is_ascii_digit) {
                        n.push(c);
                    }
                    n.trim_start_matches('0').to_owned()
                };
                let (m, n) = (take(&mut a), take(&mut b));
                let o = m.len().cmp(&n.len()).then_with(|| m.cmp(&n));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Sorts file indices by path in [`natural_cmp`] order.
fn by_name(indices: &mut [usize], files: &[(PathBuf, u64)]) {
    indices.sort_by(|&x, &y| {
        natural_cmp(&files[x].0.to_string_lossy(), &files[y].0.to_string_lossy())
    });
}

/// The selected files (`wanted`, in download order) not complete yet.
fn missing_files(wanted: &[usize], progress: &[u64], files: &[(PathBuf, u64)]) -> Vec<usize> {
    wanted
        .iter()
        .copied()
        .filter(|&i| progress.get(i).copied().unwrap_or(0) < files[i].1)
        .collect()
}

/// What librqbit should fetch: every selected file, or in order only the
/// next [`IN_ORDER`] missing ones. Never nothing (librqbit refuses it).
fn files_to_fetch(missing: &[usize], all: &HashSet<usize>, in_order: bool) -> HashSet<usize> {
    if in_order && !missing.is_empty() {
        missing.iter().take(IN_ORDER).copied().collect()
    } else {
        all.clone()
    }
}

/// What the selection becomes after the user skips or includes files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selected {
    /// Size of the selected files.
    pub total: u64,
    /// Verified bytes of them, as far as known.
    pub downloaded: u64,
}

/// When a completed torrent stops sharing with other peers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeedPolicy {
    /// Share at all after completion.
    pub enabled: bool,
    /// Stop once sent bytes reach this multiple of the selected size; 0 = no
    /// ratio limit.
    pub ratio: f64,
    /// Stop after seeding this long (across restarts); zero = no time limit.
    pub time: Duration,
}

impl Default for SeedPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            ratio: 1.0,
            time: Duration::from_secs(2 * 60 * 60),
        }
    }
}

impl SeedPolicy {
    /// Whether seeding is over for a torrent of `size` bytes.
    pub fn reached(&self, seed: &SeedState, size: u64) -> bool {
        if !self.enabled {
            return true;
        }
        let by_ratio = self.ratio > 0.0 && seed.uploaded as f64 >= self.ratio * size as f64;
        let by_time = !self.time.is_zero() && seed.seeded_secs >= self.time.as_secs();
        by_ratio || by_time
    }
}

/// What resuming seeding at launch needs.
pub struct SeedStart {
    pub id: i64,
    pub record: TorrentRecord,
    pub file_path: PathBuf,
    /// Data saver: seeding uploads count, and seeding waits while over a cap.
    pub usage: Option<Arc<Usage>>,
    pub report: SeedReporter,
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

    /// The folder the files' paths are relative to.
    pub fn output_folder(&self, dir: &Path) -> PathBuf {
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
        .ok_or_else(|| Error::Torrent("this kind of magnet link is not supported yet".into()))?;
    Ok((hash.as_string(), m.name))
}

fn info_of<B: AsRef<[u8]>>(
    info: &ValidatedTorrentMetaV1Info<B>,
    info_hash: String,
) -> Result<TorrentInfo> {
    let mut files = Vec::new();
    for f in info.iter_file_details() {
        files.push((storage::safe_path(&f.filename.to_pathbuf()), f.len));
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
    /// Bytes torrents fetched (the coordinator turns it into a rate).
    torrent_bytes: Arc<AtomicU64>,
    coordinator: Mutex<Option<tokio::task::JoinHandle<()>>>,
    seed_policy: Arc<Mutex<SeedPolicy>>,
    /// Running seeders by info hash (one each); cancelling one stops it for
    /// good.
    seeders: Arc<Mutex<HashMap<String, CancellationToken>>>,
    /// The app is closing: seeders stop without recording anything.
    closing: CancellationToken,
    /// Each torrent's files (info hash → pool), shared with its storage so
    /// skipped and included files can be moved while it is loaded.
    pools: Mutex<HashMap<String, Arc<storage::FilePool>>>,
    /// Verified bytes per file of torrents run this session (info hash).
    file_progress: Mutex<HashMap<String, Vec<u64>>>,
    /// Torrents downloading their files in order (info hash).
    in_order: Mutex<HashSet<String>>,
    /// Seeders being stopped for a selection change, not by the user: they
    /// may share again once the torrent completes again (info hash).
    pausing_seeders: Arc<Mutex<HashSet<String>>>,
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
                seed_policy: Arc::new(Mutex::new(SeedPolicy::default())),
                seeders: Default::default(),
                closing: CancellationToken::new(),
                pools: Default::default(),
                file_progress: Default::default(),
                in_order: Default::default(),
                pausing_seeders: Default::default(),
            }),
        }
    }

    /// Lists a magnet's files (fetches the metadata from peers; can take a
    /// while) or a `.torrent`'s, without downloading anything.
    pub async fn inspect_magnet(&self, magnet: &str) -> Result<TorrentInfo> {
        self.inner.resolve(magnet).await
    }

    /// Applies to running seeders at their next check.
    pub fn set_seed_policy(&self, policy: SeedPolicy) {
        *self.inner.seed_policy.lock().unwrap() = policy;
    }

    /// Verified bytes of each file (torrent order), if the torrent ran this
    /// session.
    pub fn file_progress(&self, info_hash: &str) -> Option<Vec<u64>> {
        self.inner
            .file_progress
            .lock()
            .unwrap()
            .get(info_hash)
            .cloned()
    }

    /// Closes a file if it is open, so another program can open it: Windows
    /// runs no program, and many players open nothing, that someone has open
    /// for writing. It is opened again when a peer asks for it.
    pub fn release_file(&self, info_hash: &str, index: usize) {
        if let Some(pool) = self.inner.pools.lock().unwrap().get(info_hash) {
            pool.close(index);
        }
    }

    /// Download the selected files one after another (applies while
    /// running too).
    pub fn set_in_order(&self, info_hash: &str, on: bool) {
        let mut set = self.inner.in_order.lock().unwrap();
        if on {
            set.insert(info_hash.to_owned());
        } else {
            set.remove(info_hash);
        }
    }

    /// Changes which files are downloaded (`None` = all): moves the files
    /// that were skipped out of the download folder into the torrent's
    /// parts folder, and the ones included again back, keeping what was
    /// downloaded. The torrent must not be running (pause it first); if it
    /// is loaded, it is paused meanwhile. The caller stores the selection.
    pub async fn select_files(
        &self,
        record: &TorrentRecord,
        file_path: &Path,
        only_files: Option<&[usize]>,
    ) -> Result<Selected> {
        self.inner.select_files(record, file_path, only_files).await
    }

    /// Stops sharing (if it is) and waits until the torrent is no longer
    /// seeding, so it can run again. Unlike [`stop_seeding`](Self::stop_seeding)
    /// it may share again when it completes again.
    pub async fn stop_seeding_and_wait(&self, info_hash: &str) {
        let pausing = self.inner.pausing_seeders.clone();
        pausing.lock().unwrap().insert(info_hash.to_owned());
        if !self.stop_seeding(info_hash) {
            pausing.lock().unwrap().remove(info_hash);
            return;
        }
        for _ in 0..200 {
            if !self.inner.seeders.lock().unwrap().contains_key(info_hash) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // A seeder that ended another way did not take the flag.
        pausing.lock().unwrap().remove(info_hash);
    }

    /// The user stopped sharing this torrent; it will not seed again.
    pub fn stop_seeding(&self, info_hash: &str) -> bool {
        match self.inner.seeders.lock().unwrap().get(info_hash) {
            Some(t) => {
                t.cancel();
                true
            }
            None => false,
        }
    }

    /// Seeds a completed torrent again (app launch). Re-checks the files
    /// first; if they are gone or changed, it does not seed.
    pub async fn resume_seeding(&self, start: SeedStart) -> Result<()> {
        self.inner.resume_seeding(start).await
    }

    /// The address peers connect to (tests).
    pub async fn listen_addr(&self) -> Option<SocketAddr> {
        self.inner.session().await.ok()?.listen_addr()
    }

    /// Stops every torrent (app exit).
    pub async fn shutdown(&self) {
        self.inner.closing.cancel();
        self.inner.seeders.lock().unwrap().clear();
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
                    peer_opts: peer_opts(),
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
            seed,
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

        let hash = record.info_hash.clone();
        {
            let mut in_order = self.in_order.lock().unwrap();
            if record.sequential {
                in_order.insert(hash.clone());
            } else {
                in_order.remove(&hash);
            }
        }
        // Selected files in name order (the order "in order" follows).
        let mut wanted: Vec<usize> = (0..info.files.len())
            .filter(|i| only.as_deref().is_none_or(|f| f.contains(i)))
            .collect();
        by_name(&mut wanted, &info.files);
        let all_wanted: HashSet<usize> = wanted.iter().copied().collect();
        // What librqbit is told to fetch: in order, the next files missing
        // as of the last run, from the start (not a second later).
        let known = record.file_progress.clone().unwrap_or_default();
        let mut asked = files_to_fetch(
            &missing_files(&wanted, &known, &info.files),
            &all_wanted,
            record.sequential,
        );
        let mut ticks = 0u32;
        let own = limits.own.rate();
        self.start_coordinator(&session, &limits.global);
        let mut handle = match self.managed(&record.info_hash) {
            Some(h) if self.applied_own(&record.info_hash) == Some(own) => {
                if h.is_paused() {
                    // librqbit forgets a piece whose hash was being checked
                    // when the torrent was paused: neither had nor queued,
                    // it is never asked for again and the download hangs.
                    // Selecting files queues every piece they still miss,
                    // but only for files that were not selected.
                    session
                        .update_only_files(&h, &HashSet::new())
                        .await
                        .map_err(err)?;
                }
                session.update_only_files(&h, &asked).await.map_err(err)?;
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
                let fetch = Some(asked.iter().copied().collect());
                self.add(&session, &record, &info, &dir, own, false, fetch)
                    .await?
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
            ticks = ticks.wrapping_add(1);
            let (speed, peers) = match &stats.live {
                Some(l) => {
                    let moved = l.snapshot.fetched_bytes + l.snapshot.uploaded_bytes;
                    if let Some(usage) = &limits.usage {
                        usage.add(moved.saturating_sub(counted));
                    }
                    counted = counted.max(moved);
                    // The coordinator sets this rate aside in the shared
                    // bucket, so HTTP transfers share the rest.
                    let got = l.snapshot.fetched_bytes.saturating_sub(fetched);
                    self.torrent_bytes.fetch_add(got, Ordering::Relaxed);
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
            // While files on disk are re-checked the count starts at zero;
            // keep showing what was saved until the check is over.
            let checking = matches!(stats.state, TorrentStatsState::Initializing { .. });
            let missing = missing_files(&wanted, &stats.file_progress, &info.files);
            if !checking {
                progress(TorrentProgress {
                    downloaded: downloaded.min(total),
                    total: Some(total),
                    speed,
                    peers,
                });
                self.file_progress
                    .lock()
                    .unwrap()
                    .insert(hash.clone(), stats.file_progress.clone());
                if ticks.is_multiple_of(30) || stopped || stats.finished {
                    let _ = db.set_torrent_file_progress(id, &stats.file_progress);
                }
                // In order: only the next few missing files.
                let in_order = self.in_order.lock().unwrap().contains(&hash);
                let next = files_to_fetch(&missing, &all_wanted, in_order);
                if !next.is_empty() && next != asked && !stopped {
                    session
                        .update_only_files(&handle, &next)
                        .await
                        .map_err(err)?;
                    asked = next;
                }
            }
            // `finished` covers what librqbit was asked for: in order, that
            // is only the next files.
            if stats.finished && !checking && missing.is_empty() {
                let policy = *self.seed_policy.lock().unwrap();
                if policy.reached(&record.seed, total) || record.seed.done {
                    session.pause(&handle).await.map_err(err)?;
                    seed(SeedReport {
                        id,
                        state: SeedState {
                            done: true,
                            ..record.seed
                        },
                        speed: 0.0,
                        peers: 0,
                        active: false,
                    });
                } else if let Some(stop) = self.claim_seeder(&record.info_hash) {
                    // Outside the queue: the slot frees now.
                    self.spawn_seeder(
                        stop,
                        id,
                        record.info_hash.clone(),
                        handle.clone(),
                        session.clone(),
                        record.seed,
                        total,
                        limits.usage.clone(),
                        seed,
                    );
                }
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
                let fetch = Some(asked.iter().copied().collect());
                handle = self
                    .add(&session, &record, &info, &dir, own_now, false, fetch)
                    .await?;
                counted = 0;
                fetched = 0;
            }
        }
    }

    fn applied_own(&self, info_hash: &str) -> Option<u64> {
        self.own_limits.lock().unwrap().get(info_hash).copied()
    }

    /// Adds the torrent to the session. `fetch` is what librqbit downloads
    /// (the selection, or the next files when in order); where files live
    /// follows the record's selection.
    #[allow(clippy::too_many_arguments)]
    async fn add(
        &self,
        session: &Arc<Session>,
        record: &TorrentRecord,
        info: &TorrentInfo,
        dir: &Path,
        own: u64,
        paused: bool,
        fetch: Option<Vec<usize>>,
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
                    only_files: fetch,
                    storage_factory: Some(self.storage(record, info, dir)),
                    // Resume over what is already on disk (pieces are re-checked).
                    overwrite: true,
                    output_folder: Some(info.output_folder(dir).to_string_lossy().into()),
                    initial_peers: self.initial_peers(),
                    peer_opts: peer_opts(),
                    trackers,
                    ratelimits: LimitsConfig {
                        download_bps: u32::try_from(own).ok().and_then(NonZeroU32::new),
                        upload_bps: None,
                    },
                    paused,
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
    /// limit (see [`leftover_budget`]) and sets the torrents' measured rate
    /// aside in the shared bucket. Other transfers are active when the
    /// bucket saw bytes (torrents do not reserve there).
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
            let mut last_others = global.consumed();
            let mut last_torrent = torrent_bytes.load(Ordering::Relaxed);
            // Seconds since another transfer last reserved bytes: a throttled
            // HTTP download reserves one chunk and then waits, so a quiet
            // second does not mean it is gone.
            let mut idle = u32::MAX;
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            loop {
                tick.tick().await;
                let Some(session) = session.upgrade() else {
                    global.set_external(0);
                    return;
                };
                let total = global.consumed();
                let torrent = torrent_bytes.load(Ordering::Relaxed);
                let others = total.saturating_sub(last_others);
                let torrent_rate = torrent.saturating_sub(last_torrent);
                (last_others, last_torrent) = (total, torrent);
                idle = if others > 0 {
                    0
                } else {
                    idle.saturating_add(1)
                };
                let budget = leftover_budget(global.rate(), idle < 3);
                global.set_external(budget.map_or(0, |b| torrent_rate.min(b)));
                set_session_budget(&session, budget);
            }
        }));
    }

    /// One seeder per torrent: the token that stops it, if none runs yet.
    fn claim_seeder(&self, info_hash: &str) -> Option<CancellationToken> {
        let mut seeders = self.seeders.lock().unwrap();
        if seeders.contains_key(info_hash) {
            return None;
        }
        let stop = CancellationToken::new();
        seeders.insert(info_hash.to_owned(), stop.clone());
        Some(stop)
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_seeder(
        &self,
        stop: CancellationToken,
        id: i64,
        info_hash: String,
        handle: Arc<ManagedTorrent>,
        session: Arc<Session>,
        mut state: SeedState,
        size: u64,
        usage: Option<Arc<Usage>>,
        report: SeedReporter,
    ) {
        let tick = self.config.seed_tick;
        let policy = self.seed_policy.clone();
        let seeders = self.seeders.clone();
        let closing = self.closing.clone();
        let pausing = self.pausing_seeders.clone();
        tokio::spawn(async move {
            tracing::info!(id, "seeding");
            // Upload counters of the live torrent from now on (what was
            // sent while downloading was counted by the run).
            let base = handle.stats().live.map_or(0, |l| l.snapshot.uploaded_bytes);
            let mut sent = 0u64;
            let start_secs = state.seeded_secs;
            let started = tokio::time::Instant::now();
            let mut ticker = tokio::time::interval(tick);
            ticker.tick().await;
            let finish = |state: SeedState, active: bool| {
                report(SeedReport {
                    id,
                    state,
                    speed: 0.0,
                    peers: 0,
                    active,
                })
            };
            loop {
                let user_stop = tokio::select! {
                    biased;
                    _ = closing.cancelled() => return,
                    _ = stop.cancelled() => true,
                    _ = ticker.tick() => false,
                };
                // Removed, or the app is closing: nothing to record.
                let gone = Id20::from_str(&info_hash)
                    .map_or(true, |h| session.get(TorrentIdOrHash::Hash(h)).is_none());
                if gone {
                    seeders.lock().unwrap().remove(&info_hash);
                    return;
                }
                let stats = handle.stats();
                let (now_sent, speed, peers) = stats.live.as_ref().map_or((sent, 0.0, 0), |l| {
                    (
                        l.snapshot.uploaded_bytes.saturating_sub(base),
                        l.upload_speed.as_bytes() as f64,
                        l.snapshot.peer_stats.live as usize,
                    )
                });
                let delta = now_sent.saturating_sub(sent);
                sent = sent.max(now_sent);
                state.uploaded += delta;
                state.seeded_secs = start_secs + started.elapsed().as_secs();
                if let Some(u) = &usage {
                    u.add(delta);
                }
                let policy = *policy.lock().unwrap();
                let over_cap = usage.as_ref().is_some_and(|u| u.over_cap());
                if user_stop || policy.reached(&state, size) || over_cap {
                    let _ = session.pause(&handle).await;
                    // Over the data cap it seeds again at a later launch;
                    // paused for a selection change, once it completes again.
                    let paused = user_stop && pausing.lock().unwrap().remove(&info_hash);
                    state.done = !paused && (user_stop || !over_cap);
                    tracing::info!(id, uploaded = state.uploaded, over_cap, "seeding stopped");
                    finish(state, false);
                    seeders.lock().unwrap().remove(&info_hash);
                    return;
                }
                report(SeedReport {
                    id,
                    state,
                    speed,
                    peers,
                    active: true,
                });
            }
        });
    }

    async fn resume_seeding(&self, start: SeedStart) -> Result<()> {
        let SeedStart {
            id,
            record,
            file_path,
            usage,
            report,
        } = start;
        let policy = *self.seed_policy.lock().unwrap();
        let bytes = record
            .metainfo
            .clone()
            .ok_or_else(|| Error::Torrent("no metadata to seed".into()))?;
        let info = parse_torrent(&bytes)?;
        let size = info.selected_size(record.only_files.as_deref());
        let done = |state: SeedState| {
            report(SeedReport {
                id,
                state: SeedState {
                    done: true,
                    ..state
                },
                speed: 0.0,
                peers: 0,
                active: false,
            })
        };
        if record.seed.done {
            return Ok(());
        }
        // Limits lowered (or sharing turned off) while the app was closed.
        if policy.reached(&record.seed, size) {
            done(record.seed);
            return Ok(());
        }
        if usage.as_ref().is_some_and(|u| u.over_cap()) {
            return Ok(());
        }
        let dir = file_path
            .parent()
            .ok_or_else(|| Error::Torrent("no download folder".into()))?
            .to_path_buf();
        // Moved or deleted files are not created again just to share them.
        let out = info.output_folder(&dir);
        let only = record.only_files.as_deref();
        let missing = info
            .files
            .iter()
            .enumerate()
            .filter(|(i, _)| only.is_none_or(|f| f.contains(i)))
            .any(|(_, (p, len))| std::fs::metadata(out.join(p)).map_or(true, |m| m.len() != *len));
        if missing {
            tracing::warn!(id, "files moved or deleted: not seeding");
            done(record.seed);
            return Ok(());
        }
        // Registered before the re-check, so "stop sharing" meanwhile holds.
        let Some(stop) = self.claim_seeder(&record.info_hash) else {
            return Ok(());
        };
        let checked = self.check_for_seeding(&record, &info, &dir).await;
        let release = || {
            self.seeders.lock().unwrap().remove(&record.info_hash);
        };
        let (session, handle) = match checked {
            Ok(Some(v)) => v,
            Ok(None) => {
                tracing::warn!(id, "files changed: not seeding");
                release();
                done(record.seed);
                return Ok(());
            }
            Err(e) => {
                release();
                return Err(e);
            }
        };
        if self.closing.is_cancelled() {
            return Ok(());
        }
        if stop.is_cancelled() {
            release();
            done(record.seed);
            return Ok(());
        }
        if let Err(e) = session.unpause(&handle).await {
            release();
            return Err(err(e));
        }
        self.spawn_seeder(
            stop,
            id,
            record.info_hash,
            handle,
            session,
            record.seed,
            size,
            usage,
            report,
        );
        Ok(())
    }

    /// Adds a completed torrent paused and re-checks it; `None` if what is
    /// on disk is no longer the whole selection.
    async fn check_for_seeding(
        &self,
        record: &TorrentRecord,
        info: &TorrentInfo,
        dir: &Path,
    ) -> Result<Option<(Arc<Session>, Arc<ManagedTorrent>)>> {
        let session = self.session().await?.clone();
        let handle = match self.managed(&record.info_hash) {
            Some(h) => h,
            None => {
                let fetch = record.only_files.clone();
                self.add(&session, record, info, dir, 0, true, fetch)
                    .await?
            }
        };
        handle.wait_until_initialized().await.map_err(err)?;
        if !handle.stats().finished {
            if !handle.is_paused() {
                session.pause(&handle).await.map_err(err)?;
            }
            return Ok(None);
        }
        Ok(Some((session, handle)))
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
                                storage_factory: Some(self.storage(&record, &info, dir)),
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
        // The unselected files' bytes are only useful to this torrent.
        let _ =
            std::fs::remove_dir_all(storage::parts_dir(&self.config.data_dir, &record.info_hash));
        self.pools.lock().unwrap().remove(&record.info_hash);
        self.file_progress.lock().unwrap().remove(&record.info_hash);
        self.in_order.lock().unwrap().remove(&record.info_hash);
        Ok(())
    }

    /// Storage that keeps unselected files out of the download folder.
    fn storage(
        &self,
        record: &TorrentRecord,
        info: &TorrentInfo,
        dir: &Path,
    ) -> librqbit::storage::BoxStorageFactory {
        use librqbit::storage::StorageFactoryExt;
        storage::SplitStorageFactory {
            output: info.output_folder(dir),
            parts: storage::parts_dir(&self.config.data_dir, &record.info_hash),
            selected: record
                .only_files
                .as_ref()
                .map(|f| f.iter().copied().collect()),
            pool: self.pool(&record.info_hash),
        }
        .boxed()
    }

    fn pool(&self, info_hash: &str) -> Arc<storage::FilePool> {
        self.pools
            .lock()
            .unwrap()
            .entry(info_hash.to_owned())
            .or_insert_with(|| Arc::new(storage::FilePool::new(Vec::new())))
            .clone()
    }

    async fn select_files(
        &self,
        record: &TorrentRecord,
        file_path: &Path,
        only_files: Option<&[usize]>,
    ) -> Result<Selected> {
        let bytes = record
            .metainfo
            .as_deref()
            .ok_or_else(|| Error::Torrent("the file list is not known yet".into()))?;
        let info = parse_torrent(bytes)?;
        let count = info.files.len();
        let new: HashSet<usize> = match only_files {
            Some(f) => f.iter().copied().collect(),
            None => (0..count).collect(),
        };
        if new.is_empty() {
            return Err(Error::Torrent("choose at least one file".into()));
        }
        if new.iter().any(|&i| i >= count) {
            return Err(Error::Torrent("no such file in this torrent".into()));
        }
        let old: HashSet<usize> = match &record.only_files {
            Some(f) => f.iter().copied().collect(),
            None => (0..count).collect(),
        };
        let dir = file_path
            .parent()
            .ok_or_else(|| Error::Torrent("no download folder".into()))?;
        let output = info.output_folder(dir);
        let parts = storage::parts_dir(&self.config.data_dir, &record.info_hash);
        let handle = self.managed(&record.info_hash);
        if let (Some(h), Some(session)) = (&handle, self.session.get())
            && !h.is_paused()
        {
            session.pause(h).await.map_err(err)?;
        }
        let pool = self.pool(&record.info_hash);
        let loaded = pool.is_set();
        let place = |i: usize, selected: bool| {
            storage::file_path(&output, &parts, i, &info.files[i].0, selected)
        };
        let shift = |i: usize, from: bool, to: bool| {
            if loaded {
                pool.relocate(i, place(i, to))
            } else {
                storage::move_file(&place(i, from), &place(i, to))
            }
        };
        let changed: Vec<usize> = (0..count)
            .filter(|i| old.contains(i) != new.contains(i))
            .collect();
        for (n, &i) in changed.iter().enumerate() {
            if let Err(e) = shift(i, old.contains(&i), new.contains(&i)) {
                // Put back the files already moved: the stored selection
                // stays the old one, so they must be where it says.
                for &j in &changed[..n] {
                    let _ = shift(j, new.contains(&j), old.contains(&j));
                }
                let relative = &info.files[i].0;
                return Err(Error::Torrent(format!("could not move {relative:?}: {e}")));
            }
        }
        if let (Some(h), Some(session)) = (&handle, self.session.get()) {
            session.update_only_files(h, &new).await.map_err(err)?;
        }
        let known = self
            .file_progress
            .lock()
            .unwrap()
            .get(&record.info_hash)
            .cloned()
            .or_else(|| record.file_progress.clone())
            .unwrap_or_default();
        let total = new.iter().map(|&i| info.files[i].1).sum();
        let downloaded = new
            .iter()
            .map(|&i| known.get(i).copied().unwrap_or(0).min(info.files[i].1))
            .sum();
        Ok(Selected { total, downloaded })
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

    /// librqbit only refuses `..` and separators inside names.
    #[cfg(windows)]
    #[test]
    fn names_windows_reads_as_other_places_stay_in_the_folder() {
        let paths: [&[&str]; 6] = [
            &["C:", "evil.txt"],
            &["S01", "D:", "evil.txt"],
            &[".. ", "...", "evil.txt"],
            &["What? Part 1: x.mkv"],
            &["nul.txt"],
            &["Season 1", ".hidden E1 [1080p].mkv"],
        ];
        let string = |s: &str| format!("{}:{s}", s.len());
        let files: String = paths
            .iter()
            .map(|p| {
                let path: String = p.iter().map(|c| string(c)).collect();
                format!("d6:lengthi1e4:pathl{path}ee")
            })
            .collect();
        let torrent = format!(
            "d4:infod5:filesl{files}e4:name4:pack12:piece lengthi16384e6:pieces20:{}ee",
            "A".repeat(20)
        );
        let info = parse_torrent(torrent.as_bytes()).unwrap();
        let output = info.output_folder(Path::new(r"C:\dl"));
        for (path, _) in &info.files {
            assert!(output.join(path).starts_with(&output), "{path:?} escapes");
        }
        let names: Vec<_> = info.files.iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(
            names,
            [
                r"C_\evil.txt",
                r"D_\evil.txt",
                r"_\_\evil.txt",
                "What_ Part 1_ x.mkv",
                "_nul.txt",
                r"Season 1\.hidden E1 [1080p].mkv",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn names_sort_as_people_read_them() {
        let mut names = vec![
            "E10.mkv", "e2.mkv", "E1.mkv", "S02/E1", "S10/E1", "S2/E3", "E02.mkv",
        ];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            [
                "E1.mkv", "e2.mkv", "E02.mkv", "E10.mkv", "S02/E1", "S2/E3", "S10/E1"
            ]
        );
    }

    #[test]
    fn in_order_fetches_the_next_missing_files_by_name() {
        // Torrent order differs from name order.
        let files: Vec<(PathBuf, u64)> = [("E3", 10), ("E1", 10), ("E4", 10), ("E2", 10)]
            .iter()
            .map(|(n, l)| (PathBuf::from(n), *l))
            .collect();
        let mut wanted: Vec<usize> = vec![0, 1, 3]; // E4 skipped
        by_name(&mut wanted, &files);
        assert_eq!(wanted, vec![1, 3, 0]); // E1, E2, E3
        let all: HashSet<usize> = wanted.iter().copied().collect();
        let fetch = |progress: &[u64], in_order| {
            files_to_fetch(&missing_files(&wanted, progress, &files), &all, in_order)
        };
        assert_eq!(fetch(&[], true), HashSet::from([1, 3]));
        assert_eq!(fetch(&[0, 10, 0, 4], true), HashSet::from([3, 0]));
        assert_eq!(fetch(&[3, 10, 10, 10], true), HashSet::from([0]));
        assert_eq!(fetch(&[], false), all);
        // All done: still a non-empty set.
        assert_eq!(fetch(&[10, 10, 0, 10], true), all);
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

    #[test]
    fn seeding_stops_at_the_first_limit_reached() {
        let p = SeedPolicy {
            enabled: true,
            ratio: 1.5,
            time: Duration::from_secs(60),
        };
        let at = |uploaded, seeded_secs| SeedState {
            uploaded,
            seeded_secs,
            done: false,
        };
        assert!(!p.reached(&at(100, 10), 100));
        assert!(p.reached(&at(150, 10), 100));
        assert!(p.reached(&at(0, 60), 100));
        let no_limits = SeedPolicy {
            ratio: 0.0,
            time: Duration::ZERO,
            ..p
        };
        assert!(!no_limits.reached(&at(u64::MAX, u64::MAX), 100));
        let off = SeedPolicy {
            enabled: false,
            ..p
        };
        assert!(off.reached(&at(0, 0), 100));
    }
}
