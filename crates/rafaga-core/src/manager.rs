//! Runs several downloads at once on behalf of a UI (desktop app, Android).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tokio::runtime::Handle;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::db::{Download, Kind, NewTorrent, Priority, Status};
use crate::engine::{AddOptions, Engine, RunOutcome};
use crate::error::{Error, Result};
use crate::events::Event;
use crate::queue::{self, Candidate};
use crate::schedule::ScheduleAction;

/// Default number of downloads that run at the same time.
pub const DEFAULT_MAX_CONCURRENT: usize = 3;

/// A download as shown by a UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadView {
    pub id: i64,
    pub url: String,
    pub file_path: PathBuf,
    pub file_name: String,
    pub total_size: Option<u64>,
    pub downloaded: u64,
    pub status: Status,
    pub error: Option<String>,
    pub priority: Priority,
    /// Own speed limit in bytes per second; 0 = none.
    pub speed_limit: u64,
    pub kind: Kind,
    /// Torrents: bytes sent to other peers after completion.
    pub uploaded: u64,
    /// Torrents: completed and still sharing (or will at next launch).
    pub seeding: bool,
    /// Segment map for the inspector.
    pub segments: Vec<SegmentView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentView {
    pub start: u64,
    pub end: Option<u64>,
    pub downloaded: u64,
}

struct Running {
    cancel: CancellationToken,
    task: JoinHandle<()>,
    /// Distinguishes a restarted task from the one it replaced.
    generation: u64,
}

/// Owns the engine, the queue and the running download tasks.
///
/// `start` puts a download in the queue (`Queued`); the queue starts the
/// best waiting ones whenever a slot is free (see [`queue::pick`]). `Paused`
/// and `Failed` downloads never start on their own.
pub struct Manager {
    engine: Arc<Engine>,
    runtime: Handle,
    running: Mutex<HashMap<i64, Running>>,
    max_concurrent: AtomicUsize,
    generation: AtomicU64,
    /// Set by `shutdown`: nothing new starts.
    closing: AtomicBool,
    /// Data saver on a very slow connection: one download at a time.
    low_bandwidth: AtomicBool,
    /// Outcomes since the queue was last idle, for [`Event::QueueFinished`].
    batch_completed: AtomicU32,
    batch_failed: AtomicU32,
}

impl Manager {
    /// Must be called inside a Tokio runtime. Rows left `downloading` or
    /// `queued` by the previous run are reset to `paused`: nothing runs
    /// before the user (or a schedule) starts it.
    pub fn new(engine: Engine) -> Result<Arc<Self>> {
        for d in engine.db().list()? {
            if matches!(d.status, Status::Downloading | Status::Queued) {
                engine.db().set_status(d.id, Status::Paused, None)?;
            }
        }
        Ok(Arc::new(Self {
            engine: Arc::new(engine),
            runtime: Handle::current(),
            running: Mutex::new(HashMap::new()),
            max_concurrent: AtomicUsize::new(DEFAULT_MAX_CONCURRENT),
            generation: AtomicU64::new(0),
            closing: AtomicBool::new(false),
            low_bandwidth: AtomicBool::new(false),
            batch_completed: AtomicU32::new(0),
            batch_failed: AtomicU32::new(0),
        }))
    }

    /// Maximum downloads running at once; `0` means no limit. Raising it
    /// starts waiting downloads right away; lowering it lets running ones finish.
    pub fn set_max_concurrent(self: &Arc<Self>, n: usize) {
        self.max_concurrent.store(n, Ordering::Relaxed);
        self.pump();
    }

    /// Very slow connection: run one download at a time (running ones beyond
    /// that finish; nothing new starts). Turning it off fills the slots again.
    pub fn set_low_bandwidth(self: &Arc<Self>, on: bool) {
        if self.low_bandwidth.swap(on, Ordering::Relaxed) != on {
            tracing::info!(on, "low-bandwidth mode");
            self.pump();
        }
    }

    pub fn low_bandwidth(&self) -> bool {
        self.low_bandwidth.load(Ordering::Relaxed)
    }

    pub fn max_concurrent(&self) -> usize {
        self.max_concurrent.load(Ordering::Relaxed)
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.engine.subscribe()
    }

    /// Registers a download and either queues it or leaves it paused.
    pub async fn add(self: &Arc<Self>, url: &str, opts: &AddOptions, start: bool) -> Result<i64> {
        let id = self.engine.add(url, opts).await?;
        if start {
            self.start(id)?;
        } else {
            self.engine.set_status(id, Status::Paused, None)?;
        }
        Ok(id)
    }

    /// Registers a torrent (or finds it by info hash) and queues it unless
    /// `start` is false. It takes a queue slot like any download until its
    /// files are complete.
    pub fn add_torrent(self: &Arc<Self>, t: &NewTorrent, start: bool) -> Result<i64> {
        let existed = self.engine.db().torrent_by_hash(&t.info_hash)?.is_some();
        let id = self.engine.add_torrent(t)?;
        if start {
            self.start(id)?;
        } else if !existed {
            self.engine.set_status(id, Status::Paused, None)?;
        }
        Ok(id)
    }

    /// Adds a resolved Telegram file; queued if `start`, else paused.
    pub fn add_telegram(self: &Arc<Self>, d: &crate::db::NewDownload, start: bool) -> Result<i64> {
        let id = self.engine.add_telegram(d)?;
        if start {
            self.start(id)?;
        } else {
            self.engine.set_status(id, Status::Paused, None)?;
        }
        Ok(id)
    }

    /// Queues a download; it runs as soon as a slot is free. No-op if it is
    /// running, queued or completed.
    pub fn start(self: &Arc<Self>, id: i64) -> Result<()> {
        if self.is_running(id) {
            return Ok(());
        }
        let d = self.engine.db().get(id)?.ok_or(Error::NotFound(id))?;
        if !matches!(d.status, Status::Completed | Status::Queued) {
            self.engine.set_status(id, Status::Queued, None)?;
        }
        self.pump();
        Ok(())
    }

    /// Queues a download even if it completed (a torrent the user added
    /// files to).
    pub fn requeue(self: &Arc<Self>, id: i64) -> Result<()> {
        if self.is_running(id) {
            return Ok(());
        }
        self.engine.set_status(id, Status::Queued, None)?;
        self.pump();
        Ok(())
    }

    /// Starts the best waiting downloads while slots are free.
    pub fn pump(self: &Arc<Self>) {
        if self.closing.load(Ordering::Relaxed) || self.engine.usage().over_cap() {
            return;
        }
        let mut running = self.running.lock().unwrap();
        running.retain(|_, r| !r.task.is_finished());
        let waiting: Vec<Candidate> = match self.engine.db().list() {
            Ok(list) => list
                .into_iter()
                .filter(|d| d.status == Status::Queued && !running.contains_key(&d.id))
                .map(|d| Candidate {
                    id: d.id,
                    priority: d.priority,
                    position: d.position,
                })
                .collect(),
            Err(e) => {
                tracing::warn!(error = %e, "cannot read the queue");
                return;
            }
        };
        let max = if self.low_bandwidth.load(Ordering::Relaxed) {
            1
        } else {
            self.max_concurrent()
        };
        for id in queue::pick(&waiting, running.len(), max) {
            self.spawn(id, &mut running);
        }
    }

    fn spawn(self: &Arc<Self>, id: i64, running: &mut HashMap<i64, Running>) {
        let generation = self.generation.fetch_add(1, Ordering::Relaxed);
        let cancel = CancellationToken::new();
        let me = self.clone();
        let token = cancel.clone();
        let task = self.runtime.spawn(async move {
            // The engine stores the final status and emits the events.
            let outcome = me.engine.run(id, token, |_| {}).await;
            match outcome {
                Ok(RunOutcome::Completed) => me.batch_completed.fetch_add(1, Ordering::Relaxed),
                Ok(RunOutcome::Paused) => 0,
                Err(_) => me.batch_failed.fetch_add(1, Ordering::Relaxed),
            };
            {
                let mut running = me.running.lock().unwrap();
                if running.get(&id).is_some_and(|r| r.generation == generation) {
                    running.remove(&id);
                }
            }
            me.pump();
            if !matches!(outcome, Ok(RunOutcome::Paused)) {
                me.check_finished();
            }
        });
        running.insert(
            id,
            Running {
                cancel,
                task,
                generation,
            },
        );
    }

    /// Emits [`Event::QueueFinished`] when nothing runs or waits any more.
    fn check_finished(&self) {
        if self.closing.load(Ordering::Relaxed) {
            return;
        }
        let idle = {
            let mut running = self.running.lock().unwrap();
            // The finishing task already removed itself.
            running.retain(|_, r| !r.task.is_finished());
            running.is_empty()
        };
        let waiting = self
            .engine
            .db()
            .list()
            .map(|l| l.iter().any(|d| d.status == Status::Queued))
            .unwrap_or(true);
        if idle && !waiting {
            let completed = self.batch_completed.swap(0, Ordering::Relaxed);
            let failed = self.batch_failed.swap(0, Ordering::Relaxed);
            if completed + failed > 0 {
                self.engine.emit(Event::QueueFinished { completed, failed });
            }
        }
    }

    pub fn set_priority(self: &Arc<Self>, id: i64, priority: Priority) -> Result<()> {
        if !self.engine.db().set_priority(id, priority)? {
            return Err(Error::NotFound(id));
        }
        self.pump();
        Ok(())
    }

    /// Puts these downloads first, in this order (drag-to-reorder). Affects
    /// which waiting download starts next; running ones keep going.
    pub fn reorder(self: &Arc<Self>, ids: &[i64]) -> Result<()> {
        self.engine.db().reorder(ids)?;
        self.pump();
        Ok(())
    }

    /// Pauses a download and waits until its progress is saved.
    pub async fn pause(&self, id: i64) -> Result<()> {
        let running = self.running.lock().unwrap().remove(&id);
        match running {
            Some(r) => {
                r.cancel.cancel();
                let _ = r.task.await;
                Ok(())
            }
            None => self.engine.pause(id),
        }
    }

    /// Removes a download (stopping it first), optionally deleting the file.
    pub async fn remove(&self, id: i64, delete_file: bool) -> Result<()> {
        self.pause(id).await?;
        self.engine.remove(id, delete_file).await
    }

    /// Continues a failed or paused download from a new link.
    pub async fn refresh_url(self: &Arc<Self>, id: i64, url: &str) -> Result<()> {
        self.pause(id).await?;
        self.engine.refresh_url(id, url).await
    }

    /// Throws away the partial file and starts again from zero.
    pub async fn restart(self: &Arc<Self>, id: i64) -> Result<()> {
        self.pause(id).await?;
        self.engine.restart(id).await?;
        self.start(id)
    }

    /// Runs a schedule action (see [`crate::schedule::due`]).
    pub async fn apply_schedule(self: &Arc<Self>, action: ScheduleAction) -> Result<()> {
        tracing::info!(?action, "schedule");
        match action {
            ScheduleAction::Start => self.resume_all(),
            ScheduleAction::Pause => self.pause_all().await,
        }
    }

    /// Pauses running downloads and takes waiting ones out of the queue.
    pub async fn pause_all(&self) -> Result<()> {
        // Waiting ones first, so freed slots do not start them.
        for d in self.engine.db().list()? {
            if d.status == Status::Queued {
                self.engine.pause(d.id)?;
            }
        }
        let ids: Vec<i64> = self.running.lock().unwrap().keys().copied().collect();
        for id in ids {
            self.pause(id).await?;
        }
        Ok(())
    }

    /// Queues every paused download.
    pub fn resume_all(self: &Arc<Self>) -> Result<()> {
        for d in self.engine.db().list()? {
            if d.status == Status::Paused {
                self.engine.set_status(d.id, Status::Queued, None)?;
            }
        }
        self.pump();
        Ok(())
    }

    pub fn is_running(&self, id: i64) -> bool {
        self.running
            .lock()
            .unwrap()
            .get(&id)
            .is_some_and(|r| !r.task.is_finished())
    }

    /// Number of downloads currently running.
    pub fn active(&self) -> usize {
        self.running
            .lock()
            .unwrap()
            .values()
            .filter(|r| !r.task.is_finished())
            .count()
    }

    pub fn list(&self) -> Result<Vec<DownloadView>> {
        self.engine
            .db()
            .list()?
            .into_iter()
            .map(|d| self.view(d))
            .collect()
    }

    pub fn get(&self, id: i64) -> Result<DownloadView> {
        let d = self.engine.db().get(id)?.ok_or(Error::NotFound(id))?;
        self.view(d)
    }

    fn view(&self, d: Download) -> Result<DownloadView> {
        let seed = match d.kind {
            Kind::Torrent => self
                .engine
                .db()
                .torrent(d.id)?
                .map(|t| t.seed)
                .unwrap_or_default(),
            Kind::Http | Kind::Telegram => Default::default(),
        };
        let segments: Vec<SegmentView> = self
            .engine
            .db()
            .segments(d.id)?
            .into_iter()
            .map(|s| SegmentView {
                start: s.start,
                end: s.end,
                downloaded: s.downloaded,
            })
            .collect();
        Ok(DownloadView {
            id: d.id,
            file_name: d
                .file_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            url: d.url,
            file_path: d.file_path,
            total_size: d.total_size,
            downloaded: segments.iter().map(|s| s.downloaded).sum(),
            status: d.status,
            error: d.error,
            priority: d.priority,
            speed_limit: d.speed_limit,
            kind: d.kind,
            uploaded: seed.uploaded,
            seeding: d.kind == Kind::Torrent && d.status == Status::Completed && !seed.done,
            segments,
        })
    }

    /// Pauses everything (progress saved). Call before the app exits.
    pub async fn shutdown(&self) {
        self.closing.store(true, Ordering::Relaxed);
        let ids: Vec<i64> = self.running.lock().unwrap().keys().copied().collect();
        for id in ids {
            let _ = self.pause(id).await;
        }
    }
}
