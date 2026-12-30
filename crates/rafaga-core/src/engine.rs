//! Download engine: registers downloads and runs them over one connection
//! (fallback) or several with dynamic splitting.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use crate::categories::Category;
use crate::datasaver::Usage;
use crate::db::{Checksum, Db, Download, Kind, NewDownload, NewTorrent, RequestOptions, Status};
use crate::error::{Error, Result};
use crate::events::{Event, FailureKind};
use crate::probe::{RemoteInfo, probe, sanitize_file_name};
use crate::ratelimit::{Limits, RateLimiter};
use crate::retry::{RetryPolicy, is_retryable, retry_after, sleep_or_cancel};
use crate::storage::StorageBackend;
use crate::torrent::{SeedReport, SeedReporter, TorrentProgress, TorrentRun, TorrentRunner};

/// Error text of downloads held back by the data saver.
pub const DATA_CAP_MESSAGE: &str = "data cap reached";

/// How often progress is synced to disk and persisted.
pub(crate) const PERSIST_INTERVAL: Duration = Duration::from_secs(1);

/// Maximum connections per download.
pub const MAX_CONNECTIONS: usize = 16;

/// Connections per download unless the user picks another number.
pub const DEFAULT_CONNECTIONS: usize = MAX_CONNECTIONS;

/// Engine tuning.
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// Connections per download (1..=16).
    pub connections: usize,
    /// Never create segments smaller than this when splitting.
    pub min_split: u64,
    /// How failed requests are retried.
    pub retry: RetryPolicy,
    /// A connection that receives nothing for this long is reconnected.
    pub stall_timeout: Duration,
    /// Bytes buffered per connection before a positional write.
    pub block_size: usize,
    /// Adapt the number of connections: fewer after errors, more when stable.
    pub adaptive: bool,
    /// Proxy for all requests: `http://`, `https://`, `socks5://` or `socks5h://`
    /// (remote DNS), optionally with `user:pass@`. `None` connects directly.
    pub proxy: Option<String>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            connections: DEFAULT_CONNECTIONS,
            min_split: 1024 * 1024,
            retry: RetryPolicy::default(),
            stall_timeout: Duration::from_secs(30),
            block_size: 1024 * 1024,
            adaptive: true,
            proxy: None,
        }
    }
}

impl EngineConfig {
    /// Slow-connection preset: 256 KB blocks (a drop loses little), fewer
    /// connections, retry forever and reconnect quickly.
    pub fn slow() -> Self {
        Self {
            connections: 4,
            min_split: 256 * 1024,
            retry: RetryPolicy {
                max_retries: None,
                base_delay: Duration::from_millis(500),
                max_delay: Duration::from_secs(10),
            },
            stall_timeout: Duration::from_secs(20),
            block_size: 256 * 1024,
            adaptive: true,
            proxy: None,
        }
    }
}

/// What a protocol run needs from the engine.
#[derive(Clone, Copy)]
pub(crate) struct RunCtx<'a> {
    pub db: &'a Db,
    pub client: &'a Client,
    pub config: &'a EngineConfig,
    pub limits: &'a Limits,
}

/// Options for [`Engine::add`].
#[derive(Debug, Clone, Default)]
pub struct AddOptions {
    /// Target directory.
    pub dir: PathBuf,
    /// Overrides the detected file name.
    pub file_name: Option<String>,
    /// Expected checksum, verified after completion.
    pub checksum: Option<Checksum>,
    /// Referer, user agent and cookies to send.
    pub request: RequestOptions,
    /// Folders by file type: a file whose [`Category`] is listed here goes
    /// to that folder instead of `dir`.
    pub category_dirs: Vec<(Category, PathBuf)>,
}

/// Progress snapshot passed to the progress callback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub id: i64,
    /// Bytes durably on disk.
    pub downloaded: u64,
    pub total: Option<u64>,
    /// Bytes per second since the previous snapshot.
    pub speed: f64,
    /// Open connections.
    pub connections: usize,
}

/// How a run ended without error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    Completed,
    Paused,
}

/// The download engine.
pub struct Engine {
    db: Arc<Db>,
    backend: Arc<dyn StorageBackend>,
    client: Client,
    config: EngineConfig,
    /// Connection limit for downloads started from now on (settings change).
    connections: std::sync::atomic::AtomicUsize,
    events: broadcast::Sender<Event>,
    /// Shared by every transfer.
    global_limit: Arc<RateLimiter>,
    /// Data saver: bytes per day and caps.
    usage: Arc<Usage>,
    /// Own limiters of running downloads, so a change applies immediately.
    own_limits: std::sync::Mutex<std::collections::HashMap<i64, Arc<RateLimiter>>>,
    /// Downloads of kind torrent; `None` in builds without torrent support.
    torrent_runner: std::sync::RwLock<Option<Arc<dyn TorrentRunner>>>,
    telegram: std::sync::RwLock<Option<Arc<dyn crate::telegram::TelegramProvider>>>,
}

impl Engine {
    pub fn new(db: Arc<Db>, backend: Arc<dyn StorageBackend>) -> Result<Self> {
        Self::with_config(db, backend, EngineConfig::default())
    }

    pub fn with_config(
        db: Arc<Db>,
        backend: Arc<dyn StorageBackend>,
        mut config: EngineConfig,
    ) -> Result<Self> {
        config.connections = config.connections.clamp(1, MAX_CONNECTIONS);
        config.min_split = config.min_split.max(1);
        config.block_size = config.block_size.clamp(16 * 1024, 16 * 1024 * 1024);
        let usage = Arc::new(Usage::new(Arc::clone(&db)));
        Ok(Self {
            db,
            backend,
            client: http_client(config.proxy.as_deref())?,
            connections: config.connections.into(),
            config,
            events: broadcast::channel(1024).0,
            global_limit: Arc::new(RateLimiter::unlimited()),
            usage,
            own_limits: Default::default(),
            torrent_runner: Default::default(),
            telegram: Default::default(),
        })
    }

    /// Receives every [`Event`] the engine emits. Slow receivers may miss
    /// events (`RecvError::Lagged`); progress events are periodic anyway.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    /// Publishes an event (no receivers is fine).
    pub fn emit(&self, event: Event) {
        let _ = self.events.send(event);
    }

    /// Global speed limit in bytes per second (0 = none). Applies at once.
    pub fn set_global_limit(&self, bytes_per_sec: u64) {
        self.global_limit.set_rate(bytes_per_sec);
    }

    pub fn global_limit(&self) -> u64 {
        self.global_limit.rate()
    }

    /// Asks the server about a link (size, name) without downloading it.
    pub async fn probe(&self, url: &str, request: &RequestOptions) -> Result<RemoteInfo> {
        probe(&self.client, url, request).await
    }

    /// Data saver counters and caps.
    pub fn usage(&self) -> &Usage {
        &self.usage
    }

    /// One download's own limit (0 = none). Applies at once if it is running.
    pub fn set_download_limit(&self, id: i64, bytes_per_sec: u64) -> Result<()> {
        if !self.db.set_speed_limit(id, bytes_per_sec)? {
            return Err(Error::NotFound(id));
        }
        if let Some(l) = self.own_limits.lock().unwrap().get(&id) {
            l.set_rate(bytes_per_sec);
        }
        Ok(())
    }

    /// Installs Telegram support (builds with the `telegram` feature).
    pub fn set_telegram_provider(&self, p: Arc<dyn crate::telegram::TelegramProvider>) {
        *self.telegram.write().unwrap() = Some(p);
    }

    fn telegram_provider(&self) -> Option<Arc<dyn crate::telegram::TelegramProvider>> {
        self.telegram.read().unwrap().clone()
    }

    /// Registers a queued Telegram file (already resolved: size known,
    /// not protected). Does not start it.
    pub fn add_telegram(&self, d: &NewDownload) -> Result<i64> {
        if d.total_size.is_none() {
            return Err(Error::Telegram("file size unknown".into()));
        }
        // Parts can always be fetched from any offset.
        let d = NewDownload {
            accepts_ranges: true,
            ..d.clone()
        };
        let id = self.db.insert_download_of(Kind::Telegram, &d)?;
        self.emit(Event::Added { id });
        Ok(id)
    }

    /// Installs the torrent engine (builds with the `torrent` feature).
    pub fn set_torrent_runner(&self, runner: Arc<dyn TorrentRunner>) {
        *self.torrent_runner.write().unwrap() = Some(runner);
    }

    /// Stores seeding progress and tells the UI (see [`SeedReporter`]).
    pub fn seed_reporter(&self) -> SeedReporter {
        let db = self.db.clone();
        let events = self.events.clone();
        Arc::new(move |r: SeedReport| {
            if let Err(e) = db.set_seed_state(r.id, r.state) {
                tracing::warn!(id = r.id, error = %e, "seeding state not saved");
            }
            let _ = events.send(Event::Seeding {
                id: r.id,
                uploaded: r.state.uploaded,
                speed: r.speed,
                peers: r.peers,
                active: r.active,
            });
        })
    }

    /// The data saver counter, for transfers outside a run (seeding).
    pub fn usage_arc(&self) -> Arc<Usage> {
        self.usage.clone()
    }

    pub fn torrent_runner(&self) -> Option<Arc<dyn TorrentRunner>> {
        self.torrent_runner.read().unwrap().clone()
    }

    async fn run_torrent(
        &self,
        d: &Download,
        cancel: &CancellationToken,
        limits: &Limits,
    ) -> Result<RunOutcome> {
        let runner = self.torrent_runner().ok_or(Error::NoTorrentSupport)?;
        let record = self.db.torrent(d.id)?.ok_or(Error::NotFound(d.id))?;
        let db = self.db.clone();
        let events = self.events.clone();
        let id = d.id;
        let progress = Arc::new(move |p: TorrentProgress| {
            if let Err(e) = db.set_torrent_progress(id, p.downloaded) {
                tracing::warn!(id, error = %e, "torrent progress not saved");
            }
            let _ = events.send(Event::Progress {
                id,
                downloaded: p.downloaded,
                total: p.total,
                speed: p.speed,
                connections: p.peers,
            });
        });
        runner
            .run(TorrentRun {
                id,
                record,
                file_path: d.file_path.clone(),
                limits: limits.clone(),
                cancel: cancel.clone(),
                db: self.db.clone(),
                progress,
                seed: self.seed_reporter(),
            })
            .await
    }

    /// Stores a status and emits [`Event::StatusChanged`].
    pub fn set_status(&self, id: i64, status: Status, error: Option<&str>) -> Result<()> {
        self.db.set_status(id, status, error)?;
        self.emit(Event::StatusChanged { id, status });
        Ok(())
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    /// The database handle, for a second engine over the same data (tests).
    pub fn db_arc(&self) -> Arc<Db> {
        self.db.clone()
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Changes the connection limit (1–16) for downloads started afterwards.
    pub fn set_connections(&self, n: usize) {
        self.connections.store(
            n.clamp(1, MAX_CONNECTIONS),
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    pub fn connections(&self) -> usize {
        self.connections.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Registers a queued torrent. Does not start it. If the same torrent
    /// (info hash) is already in the list, returns that download instead.
    pub fn add_torrent(&self, t: &NewTorrent) -> Result<i64> {
        if let Some(id) = self.db.torrent_by_hash(&t.info_hash)? {
            return Ok(id);
        }
        let id = self.db.insert_torrent(t)?;
        tracing::info!(id, info_hash = %t.info_hash, "torrent added");
        self.emit(Event::Added { id });
        Ok(id)
    }

    /// Probes `url` and registers a queued download. Does not start it.
    pub async fn add(&self, url: &str, opts: &AddOptions) -> Result<i64> {
        let info = probe(&self.client, url, &opts.request).await?;
        let name = opts
            .file_name
            .as_deref()
            .map(sanitize_file_name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| info.file_name.clone());
        if info.is_web_page_instead_of(&name) {
            return Err(Error::WebPageInsteadOfFile(name));
        }
        let dir = Category::of(&name)
            .and_then(|c| opts.category_dirs.iter().find(|(k, _)| *k == c))
            .map_or(opts.dir.as_path(), |(_, d)| d.as_path());
        if let Some(size) = info.total_size {
            self.ensure_space(dir, size)?;
        }
        let file_path = self.unique_path(dir, &name)?;
        let id = self.db.insert_download(&NewDownload {
            url: url.to_string(),
            file_path,
            total_size: info.total_size,
            accepts_ranges: info.accepts_ranges,
            etag: info.etag,
            last_modified: info.last_modified,
            checksum: opts.checksum.clone(),
            request: opts.request.clone(),
        })?;
        tracing::info!(id, url = %log_url(url), "download added");
        self.emit(Event::Added { id });
        Ok(id)
    }

    /// Requests a pause. A running download notices within [`PERSIST_INTERVAL`],
    /// even from another process sharing the database.
    pub fn pause(&self, id: i64) -> Result<()> {
        match self.db.status(id)? {
            None => Err(Error::NotFound(id)),
            Some(Status::Completed) => Ok(()),
            Some(_) => self.set_status(id, Status::Paused, None),
        }
    }

    /// Continues a download from a new URL (e.g. an expired signed link), as
    /// long as it is the same file: same size, and same validators when both
    /// links report them.
    pub async fn refresh_url(&self, id: i64, new_url: &str) -> Result<()> {
        let d = self.db.get(id)?.ok_or(Error::NotFound(id))?;
        match d.kind {
            Kind::Http => {}
            Kind::Torrent => return Err(Error::Torrent("not available for torrents".into())),
            // The link names the message; its file reference is refreshed
            // by the provider.
            Kind::Telegram => return Err(Error::Telegram("not available for Telegram".into())),
        }
        let info = probe(&self.client, new_url, &d.request).await?;
        if d.total_size.is_some() && info.total_size != d.total_size {
            return Err(Error::DifferentFile(format!(
                "size {:?} → {:?}",
                d.total_size, info.total_size
            )));
        }
        if d.total_size.is_none() && self.db.downloaded(id)? > 0 {
            return Err(Error::DifferentFile("unknown size; cannot verify".into()));
        }
        self.db.set_url(
            id,
            new_url,
            info.etag.as_deref(),
            info.last_modified.as_deref(),
        )?;
        if d.status == Status::Failed {
            self.set_status(id, Status::Paused, None)?;
        }
        tracing::info!(id, "link refreshed");
        Ok(())
    }

    /// Starts a download over from zero with the server's current file
    /// (the answer to "file changed on server").
    pub async fn restart(&self, id: i64) -> Result<()> {
        let d = self.db.get(id)?.ok_or(Error::NotFound(id))?;
        if d.kind == Kind::Torrent {
            return Err(Error::Torrent("not available for torrents".into()));
        }
        if d.kind == Kind::Telegram {
            self.db.reset_progress(id)?;
            if self.backend.exists(&d.file_path) {
                self.backend.remove(&d.file_path)?;
            }
            self.set_status(id, Status::Paused, None)?;
            return Ok(());
        }
        let info = probe(&self.client, &d.url, &d.request)
            .await
            .map_err(|e| match e {
                Error::Status(c @ (401 | 403 | 404 | 410)) => Error::LinkExpired(c),
                e => e,
            })?;
        self.db.update_remote_info(
            id,
            info.total_size,
            info.accepts_ranges,
            info.etag.as_deref(),
            info.last_modified.as_deref(),
        )?;
        self.db.reset_progress(id)?;
        if self.backend.exists(&d.file_path) {
            self.backend.remove(&d.file_path)?;
        }
        self.set_status(id, Status::Paused, None)?;
        tracing::info!(id, "download restarted from zero");
        Ok(())
    }

    /// Deletes a download, optionally with its file.
    pub async fn remove(&self, id: i64, delete_file: bool) -> Result<()> {
        let d = self.db.get(id)?.ok_or(Error::NotFound(id))?;
        match d.kind {
            Kind::Http | Kind::Telegram => {
                if delete_file {
                    self.backend.remove(&d.file_path)?;
                }
            }
            // The runner stops seeding and knows which files are the torrent's.
            Kind::Torrent => {
                if let (Some(runner), Some(t)) = (self.torrent_runner(), self.db.torrent(id)?) {
                    runner.remove(t, d.file_path.clone(), delete_file).await?;
                }
            }
        }
        self.db.delete(id)?;
        self.emit(Event::Removed { id });
        Ok(())
    }

    /// Runs (or resumes) a download until it completes, is paused or fails.
    /// The final status is stored in the database.
    pub async fn run(
        &self,
        id: i64,
        cancel: CancellationToken,
        on_progress: impl Fn(Progress),
    ) -> Result<RunOutcome> {
        let d = self.db.get(id)?.ok_or(Error::NotFound(id))?;
        if d.status == Status::Completed {
            return Ok(RunOutcome::Completed);
        }
        if self.usage.over_cap() {
            // Waits in the queue until the next day/month (or a higher cap).
            self.set_status(id, Status::Queued, Some(DATA_CAP_MESSAGE))?;
            return Ok(RunOutcome::Paused);
        }
        // Stops on the user's pause or when a data cap is reached. A child of
        // the cap token: crossing the cap cancels every reader synchronously
        // (in `Usage::add`), even if this runtime is busy. The user's pause is
        // forwarded by a small task.
        let cap = self.usage.stop_token();
        let stop = cap.child_token();
        let watcher = {
            let stop = stop.clone();
            let cancel = cancel.clone();
            tokio::spawn(async move {
                tokio::select! {
                    _ = cancel.cancelled() => stop.cancel(),
                    _ = stop.cancelled() => {}
                }
            })
        };
        let cancel = stop;
        self.set_status(id, Status::Downloading, None)?;
        let emit = |ev: Event| {
            if let Event::Progress {
                id,
                downloaded,
                total,
                speed,
                connections,
            } = ev
            {
                on_progress(Progress {
                    id,
                    downloaded,
                    total,
                    speed,
                    connections,
                });
            }
            self.emit(ev);
        };
        let limits = Limits {
            global: self.global_limit.clone(),
            own: Arc::new(RateLimiter::new(d.speed_limit)),
            usage: Some(self.usage.clone()),
        };
        self.own_limits
            .lock()
            .unwrap()
            .insert(id, limits.own.clone());
        let result = match d.kind {
            Kind::Http | Kind::Telegram => self.run_inner(&d, &cancel, &limits, &emit).await,
            Kind::Torrent => self.run_torrent(&d, &cancel, &limits).await,
        };
        self.own_limits.lock().unwrap().remove(&id);
        watcher.abort();
        self.usage.flush();
        if matches!(result, Ok(RunOutcome::Paused)) && cap.is_cancelled() {
            self.set_status(id, Status::Queued, Some(DATA_CAP_MESSAGE))?;
            if self.usage.take_reached() {
                self.emit(Event::DataCapReached);
            }
            return result;
        }
        match &result {
            Ok(RunOutcome::Completed) => {
                self.set_status(id, Status::Completed, None)?;
                self.db.clear_cookies(id)?;
                // A torrent's real root is only known once its metadata is.
                let file_path = match d.kind {
                    Kind::Http | Kind::Telegram => d.file_path.clone(),
                    Kind::Torrent => self
                        .db
                        .get(id)?
                        .map_or(d.file_path.clone(), |x| x.file_path),
                };
                self.emit(Event::Completed { id, file_path });
            }
            Ok(RunOutcome::Paused) => self.set_status(id, Status::Paused, None)?,
            Err(e) => {
                tracing::warn!(id, error = %e, "download failed");
                self.set_status(id, Status::Failed, Some(&e.to_string()))?;
                self.emit(Event::Failed {
                    id,
                    kind: FailureKind::of(e),
                    message: e.to_string(),
                });
            }
        }
        result
    }

    async fn run_inner(
        &self,
        d: &Download,
        cancel: &CancellationToken,
        limits: &Limits,
        emit: &impl Fn(Event),
    ) -> Result<RunOutcome> {
        let config = EngineConfig {
            connections: self.connections(),
            ..self.config.clone()
        };
        let mut d = d.clone();
        let telegram = d.kind == Kind::Telegram;
        if !telegram && self.db.downloaded(d.id)? > 0 {
            let Some(info) = self
                .retrying(
                    d.id,
                    cancel,
                    emit,
                    || probe(&self.client, &d.url, &d.request),
                    || false,
                )
                .await
                .map_err(|e| match e {
                    Error::Status(c @ (401 | 403 | 404 | 410)) => Error::LinkExpired(c),
                    e => e,
                })?
            else {
                return Ok(RunOutcome::Paused);
            };
            check_unchanged(&d, &info)?;
            if !info.accepts_ranges && d.accepts_ranges {
                tracing::info!(id = d.id, "server no longer supports resume; restarting");
                self.db.reset_progress(d.id)?;
                d.accepts_ranges = false;
            }
        }
        // Checked before the file is created: a protected file leaves nothing.
        let telegram_source = if telegram {
            let provider = self.telegram_provider().ok_or(Error::NoTelegramSupport)?;
            Some(tokio::select! {
                _ = cancel.cancelled() => return Ok(RunOutcome::Paused),
                s = provider.open(d.clone()) => s?,
            })
        } else {
            None
        };
        let done = self.db.downloaded(d.id)?;
        if let Some(t) = d.total_size {
            let dir = d.file_path.parent().unwrap_or(Path::new("."));
            self.ensure_space(dir, t.saturating_sub(done))?;
        }

        let storage = self.backend.open(&d.file_path)?;
        let ctx = RunCtx {
            db: &self.db,
            client: &self.client,
            config: &config,
            limits,
        };
        let outcome = match d.total_size {
            _ if let Some(source) = telegram_source => {
                crate::multi::run(&ctx, source, storage.clone(), &d, cancel, emit).await?
            }
            Some(total) if d.accepts_ranges && total > 0 => {
                let source = Arc::new(crate::source::HttpSource {
                    client: self.client.clone(),
                    url: d.url.clone(),
                    request: d.request.clone(),
                });
                crate::multi::run(&ctx, source, storage.clone(), &d, cancel, emit).await?
            }
            _ => {
                if self.db.segments(d.id)?.len() > 1 {
                    self.db.reset_progress(d.id)?;
                }
                // Reset the failure count whenever an attempt made progress.
                // Atomic (not Cell) so the future stays `Send` for spawned tasks.
                let last = std::sync::atomic::AtomicU64::new(self.db.downloaded(d.id)?);
                let progressed = || {
                    let now = self.db.downloaded(d.id).unwrap_or(0);
                    now > last.swap(now, std::sync::atomic::Ordering::Relaxed)
                };
                let run = self
                    .retrying(
                        d.id,
                        cancel,
                        emit,
                        || crate::single::run(&ctx, storage.clone(), &d, cancel, emit),
                        progressed,
                    )
                    .await?;
                run.unwrap_or(RunOutcome::Paused)
            }
        };
        if outcome == RunOutcome::Completed
            && let Some(expected) = d.checksum.clone()
        {
            tracing::info!(
                id = d.id,
                algo = expected.algo.as_str(),
                "verifying checksum"
            );
            blocking(move || crate::verify::verify(storage, &expected)).await?;
        }
        Ok(outcome)
    }

    /// Runs `attempt` until it succeeds, fails for good, or `cancel` fires
    /// (returns `None`). `progressed` resets the consecutive-failure count.
    async fn retrying<T, Fut>(
        &self,
        id: i64,
        cancel: &CancellationToken,
        emit: &impl Fn(Event),
        mut attempt: impl FnMut() -> Fut,
        mut progressed: impl FnMut() -> bool,
    ) -> Result<Option<T>>
    where
        Fut: std::future::Future<Output = Result<T>>,
    {
        let policy = &self.config.retry;
        let mut failures = 0;
        let mut waiting = false;
        loop {
            let result = attempt().await;
            let made_progress = progressed();
            if waiting && (result.is_ok() || made_progress) {
                waiting = false;
                emit(Event::NetworkRestored { id });
            }
            match result {
                Ok(v) => return Ok(Some(v)),
                Err(e) if is_retryable(&e) => {
                    if made_progress {
                        failures = 0;
                    }
                    if matches!(e, Error::Http(_) | Error::Stalled(_)) && !waiting {
                        waiting = true;
                        emit(Event::WaitingForNetwork { id });
                    }
                    failures += 1;
                    if !policy.allows(failures) {
                        return Err(e);
                    }
                    let delay = policy.delay(failures, retry_after(&e));
                    tracing::warn!(error = %e, failures, ?delay, "retrying");
                    if !sleep_or_cancel(delay, cancel).await {
                        return Ok(None);
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn ensure_space(&self, dir: &Path, needed: u64) -> Result<()> {
        let available = self.backend.available_space(dir)?;
        if needed > available {
            return Err(Error::InsufficientSpace { needed, available });
        }
        Ok(())
    }

    /// `dir/name`, or `dir/name (n).ext` when taken on disk or by another download.
    fn unique_path(&self, dir: &Path, name: &str) -> Result<PathBuf> {
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s, Some(e)),
            _ => (name, None),
        };
        for n in 0..10_000 {
            let candidate = match (n, ext) {
                (0, _) => name.to_string(),
                (n, Some(e)) => format!("{stem} ({n}).{e}"),
                (n, None) => format!("{stem} ({n})"),
            };
            let path = dir.join(candidate);
            if !self.backend.exists(&path) && !self.db.path_in_use(&path)? {
                return Ok(path);
            }
        }
        Err(Error::Io(std::io::Error::other("no free file name")))
    }
}

/// Runs blocking storage work off the async threads.
pub(crate) async fn blocking<T, E, F>(f: F) -> Result<T>
where
    T: Send + 'static,
    E: Into<Error> + Send + 'static,
    F: FnOnce() -> std::result::Result<T, E> + Send + 'static,
{
    tokio::task::spawn_blocking(move || f().map_err(Into::into)).await?
}

/// Maps an unsuccessful response to an error (429/503 → [`Error::Throttled`]).
pub(crate) fn status_error(resp: &reqwest::Response) -> Error {
    let status = resp.status().as_u16();
    match status {
        401 | 403 | 404 | 410 => Error::LinkExpired(status),
        429 | 503 => Error::Throttled {
            status,
            retry_after: crate::retry::parse_retry_after(
                resp.headers().get(reqwest::header::RETRY_AFTER),
            ),
        },
        _ => Error::Status(status),
    }
}

/// Safe resume: refuse to continue if the remote file is not the same one.
/// The URL as written to the log: scheme, host and path only. Query strings
/// and user info often carry signed tokens or passwords.
fn log_url(url: &str) -> String {
    match reqwest::Url::parse(url) {
        Ok(u) => format!(
            "{}://{}{}",
            u.scheme(),
            u.host_str().unwrap_or(""),
            u.path()
        ),
        Err(_) => "<invalid url>".into(),
    }
}

fn check_unchanged(d: &Download, info: &RemoteInfo) -> Result<()> {
    if let (Some(a), Some(b)) = (d.total_size, info.total_size)
        && a != b
    {
        return Err(Error::ResumeBlocked(format!("size {a} → {b}")));
    }
    if let (Some(a), Some(b)) = (&d.etag, &info.etag)
        && a != b
    {
        return Err(Error::ResumeBlocked(format!("ETag {a} → {b}")));
    }
    if let (Some(a), Some(b)) = (&d.last_modified, &info.last_modified)
        && a != b
    {
        return Err(Error::ResumeBlocked(format!("Last-Modified {a} → {b}")));
    }
    Ok(())
}

/// What the engine says it is, unless a download carries the browser's.
pub const USER_AGENT: &str = concat!("Rafaga/", env!("CARGO_PKG_VERSION"));

/// HTTP client. HTTP/1.1 only (plan.md §2a): concurrent requests each get
/// their own TCP connection, so N segments really use N connections.
pub fn http_client(proxy: Option<&str>) -> Result<Client> {
    let mut builder = Client::builder()
        .http1_only()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(Duration::from_secs(60))
        .no_proxy();
    if let Some(url) = proxy {
        let scheme = url.split("://").next().unwrap_or("").to_ascii_lowercase();
        if !matches!(scheme.as_str(), "http" | "https" | "socks5" | "socks5h") {
            return Err(Error::InvalidProxy(url.to_string()));
        }
        let p = reqwest::Proxy::all(url).map_err(|_| Error::InvalidProxy(url.to_string()))?;
        builder = builder.proxy(p);
    }
    Ok(builder.build()?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn log_url_drops_tokens_and_credentials() {
        assert_eq!(
            super::log_url("https://user:pw@cdn.example.com/a/b.zip?sig=secret#x"),
            "https://cdn.example.com/a/b.zip"
        );
        assert_eq!(super::log_url("not a url"), "<invalid url>");
    }
}
