//! Download engine. Sprint 2: single-connection downloads with crash-safe resume.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::header;
use reqwest::{Client, StatusCode};
use tokio_util::sync::CancellationToken;

use crate::db::{Db, Download, NewDownload, Status};
use crate::error::{Error, Result};
use crate::probe::{RemoteInfo, probe, sanitize_file_name};
use crate::storage::{Storage, StorageBackend};

/// Bytes buffered in memory before a positional write.
const WRITE_BUFFER: usize = 1024 * 1024;
/// How often progress is synced to disk and persisted.
const PERSIST_INTERVAL: Duration = Duration::from_secs(1);

/// Options for [`Engine::add`].
#[derive(Debug, Clone)]
pub struct AddOptions {
    /// Target directory.
    pub dir: PathBuf,
    /// Overrides the detected file name.
    pub file_name: Option<String>,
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
}

impl Engine {
    pub fn new(db: Arc<Db>, backend: Arc<dyn StorageBackend>) -> Result<Self> {
        Ok(Self {
            db,
            backend,
            client: http_client()?,
        })
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    /// Probes `url` and registers a queued download. Does not start it.
    pub async fn add(&self, url: &str, opts: &AddOptions) -> Result<i64> {
        let info = probe(&self.client, url).await?;
        if let Some(size) = info.total_size {
            self.ensure_space(&opts.dir, size)?;
        }
        let name = opts
            .file_name
            .as_deref()
            .map(sanitize_file_name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| info.file_name.clone());
        let file_path = self.unique_path(&opts.dir, &name)?;
        let id = self.db.insert_download(&NewDownload {
            url: url.to_string(),
            file_path,
            total_size: info.total_size,
            accepts_ranges: info.accepts_ranges,
            etag: info.etag,
            last_modified: info.last_modified,
        })?;
        tracing::info!(id, url, "download added");
        Ok(id)
    }

    /// Requests a pause. A running download notices within [`PERSIST_INTERVAL`],
    /// even from another process sharing the database.
    pub fn pause(&self, id: i64) -> Result<()> {
        match self.db.status(id)? {
            None => Err(Error::NotFound(id)),
            Some(Status::Completed) => Ok(()),
            Some(_) => Ok(self.db.set_status(id, Status::Paused, None)?),
        }
    }

    /// Deletes a download, optionally with its file.
    pub fn remove(&self, id: i64, delete_file: bool) -> Result<()> {
        let d = self.db.get(id)?.ok_or(Error::NotFound(id))?;
        if delete_file {
            self.backend.remove(&d.file_path)?;
        }
        self.db.delete(id)?;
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
        self.db.set_status(id, Status::Downloading, None)?;
        let result = self.run_single(&d, &cancel, &on_progress).await;
        match &result {
            Ok(RunOutcome::Completed) => self.db.set_status(id, Status::Completed, None)?,
            Ok(RunOutcome::Paused) => self.db.set_status(id, Status::Paused, None)?,
            Err(e) => {
                tracing::warn!(id, error = %e, "download failed");
                self.db
                    .set_status(id, Status::Failed, Some(&e.to_string()))?;
            }
        }
        result
    }

    async fn run_single(
        &self,
        d: &Download,
        cancel: &CancellationToken,
        on_progress: &impl Fn(Progress),
    ) -> Result<RunOutcome> {
        let segment = self.db.segments(d.id)?[0];
        let mut offset = segment.downloaded;
        let mut total = d.total_size;

        if offset > 0 {
            let info = probe(&self.client, &d.url).await?;
            check_unchanged(d, &info)?;
            if !info.accepts_ranges {
                tracing::info!(id = d.id, "server does not support resume; restarting");
                self.db.reset_progress(d.id)?;
                offset = 0;
            }
        }
        if let Some(t) = total {
            let dir = d.file_path.parent().unwrap_or(Path::new("."));
            self.ensure_space(dir, t.saturating_sub(offset))?;
        }

        let storage = self.backend.open(&d.file_path)?;
        let mut req = self.client.get(&d.url);
        if offset > 0 {
            req = req.header(header::RANGE, format!("bytes={offset}-"));
        }
        let resp = req.send().await?;
        match resp.status() {
            StatusCode::PARTIAL_CONTENT => {}
            StatusCode::OK if offset > 0 => {
                tracing::info!(id = d.id, "server ignored Range; restarting from zero");
                self.db.reset_progress(d.id)?;
                offset = 0;
            }
            s if s.is_success() => {}
            s => return Err(Error::Status(s.as_u16())),
        }
        if total.is_none() && offset == 0 {
            total = resp.content_length();
        }

        let mut w = Writer {
            storage,
            db: &self.db,
            segment_id: segment.id,
            id: d.id,
            total,
            written: offset,
            buf: Vec::with_capacity(WRITE_BUFFER),
            last_persist: Instant::now(),
            last_persisted: offset,
        };
        let mut stream = resp.bytes_stream();
        loop {
            let next = tokio::select! {
                _ = cancel.cancelled() => {
                    w.persist(on_progress).await?;
                    return Ok(RunOutcome::Paused);
                }
                next = stream.next() => next,
            };
            match next {
                None => break,
                Some(Err(e)) => {
                    w.persist(on_progress).await?;
                    return Err(e.into());
                }
                Some(Ok(bytes)) => {
                    w.buf.extend_from_slice(&bytes);
                    if w.buf.len() >= WRITE_BUFFER {
                        w.write_buffer().await?;
                    }
                    if w.last_persist.elapsed() >= PERSIST_INTERVAL {
                        w.persist(on_progress).await?;
                        if self.db.status(d.id)? == Some(Status::Paused) {
                            return Ok(RunOutcome::Paused);
                        }
                    }
                }
            }
        }
        w.persist(on_progress).await?;
        let got = w.written;
        if let Some(expected) = total
            && got != expected
        {
            return Err(Error::SizeMismatch { expected, got });
        }
        // Trim leftovers from an older, longer attempt.
        let storage = w.storage.clone();
        tokio::task::spawn_blocking(move || {
            storage.set_len(got)?;
            storage.sync()
        })
        .await??;
        Ok(RunOutcome::Completed)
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

/// Buffers incoming bytes and persists progress in the crash-safe order:
/// write → fsync → database row.
struct Writer<'a> {
    storage: Arc<dyn Storage>,
    db: &'a Db,
    segment_id: i64,
    id: i64,
    total: Option<u64>,
    /// Bytes handed to the storage (written, maybe not yet synced) plus offset.
    written: u64,
    buf: Vec<u8>,
    last_persist: Instant,
    last_persisted: u64,
}

impl Writer<'_> {
    async fn write_buffer(&mut self) -> Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let data = std::mem::replace(&mut self.buf, Vec::with_capacity(WRITE_BUFFER));
        let len = data.len() as u64;
        let storage = self.storage.clone();
        let offset = self.written;
        tokio::task::spawn_blocking(move || storage.write_at(offset, &data)).await??;
        self.written += len;
        Ok(())
    }

    async fn persist(&mut self, on_progress: &impl Fn(Progress)) -> Result<()> {
        self.write_buffer().await?;
        let storage = self.storage.clone();
        tokio::task::spawn_blocking(move || storage.sync()).await??;
        self.db
            .set_segment_progress(self.segment_id, self.written)?;
        let elapsed = self.last_persist.elapsed().as_secs_f64().max(1e-3);
        on_progress(Progress {
            id: self.id,
            downloaded: self.written,
            total: self.total,
            speed: (self.written - self.last_persisted) as f64 / elapsed,
        });
        self.last_persisted = self.written;
        self.last_persist = Instant::now();
        Ok(())
    }
}

/// Safe resume: refuse to continue if the remote file is not the same one.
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

/// HTTP client. HTTP/1.1 only (plan.md §2a): later, one TCP connection per segment.
pub fn http_client() -> Result<Client> {
    Ok(Client::builder()
        .http1_only()
        .user_agent(concat!("Rafaga/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(Duration::from_secs(60))
        .build()?)
}
