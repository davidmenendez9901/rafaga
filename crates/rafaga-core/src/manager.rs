//! Runs several downloads at once on behalf of a UI (desktop app, Android).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tokio::runtime::Handle;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::db::{Download, Status};
use crate::engine::{AddOptions, Engine};
use crate::error::{Error, Result};
use crate::events::Event;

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
}

/// Owns the engine and the running download tasks.
pub struct Manager {
    engine: Arc<Engine>,
    runtime: Handle,
    running: Mutex<HashMap<i64, Running>>,
}

impl Manager {
    /// Must be called inside a Tokio runtime. Rows left `downloading` by a
    /// crash or kill are reset to `paused`: nothing runs before `start`.
    pub fn new(engine: Engine) -> Result<Arc<Self>> {
        for d in engine.db().list()? {
            if d.status == Status::Downloading {
                engine.db().set_status(d.id, Status::Paused, None)?;
            }
        }
        Ok(Arc::new(Self {
            engine: Arc::new(engine),
            runtime: Handle::current(),
            running: Mutex::new(HashMap::new()),
        }))
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.engine.subscribe()
    }

    /// Registers a download and optionally starts it.
    pub async fn add(self: &Arc<Self>, url: &str, opts: &AddOptions, start: bool) -> Result<i64> {
        let id = self.engine.add(url, opts).await?;
        if start {
            self.start(id)?;
        }
        Ok(id)
    }

    /// Starts or resumes a download in the background. No-op if running.
    pub fn start(self: &Arc<Self>, id: i64) -> Result<()> {
        let mut running = self.running.lock().unwrap();
        if let Some(r) = running.get(&id)
            && !r.task.is_finished()
        {
            return Ok(());
        }
        let d = self.engine.db().get(id)?.ok_or(Error::NotFound(id))?;
        if d.status == Status::Completed {
            return Ok(());
        }
        let cancel = CancellationToken::new();
        let me = self.clone();
        let token = cancel.clone();
        let task = self.runtime.spawn(async move {
            // The engine stores the final status and emits the events.
            let _ = me.engine.run(id, token, |_| {}).await;
            me.running.lock().unwrap().remove(&id);
        });
        running.insert(id, Running { cancel, task });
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
        self.engine.remove(id, delete_file)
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

    pub async fn pause_all(&self) -> Result<()> {
        let ids: Vec<i64> = self.running.lock().unwrap().keys().copied().collect();
        for id in ids {
            self.pause(id).await?;
        }
        Ok(())
    }

    /// Starts every paused or queued download.
    pub fn resume_all(self: &Arc<Self>) -> Result<()> {
        for d in self.engine.db().list()? {
            if matches!(d.status, Status::Paused | Status::Queued) {
                self.start(d.id)?;
            }
        }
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
            segments,
        })
    }

    /// Pauses everything (progress saved). Call before the app exits.
    pub async fn shutdown(&self) {
        let _ = self.pause_all().await;
    }
}
