//! Single-connection download: fallback when the server has no `Range`
//! support or does not report a size.

use std::sync::Arc;
use std::time::Instant;

use futures_util::StreamExt;
use reqwest::StatusCode;
use reqwest::header;
use tokio_util::sync::CancellationToken;

use crate::db::{Db, Download, Status};
use crate::engine::RunCtx;
use crate::engine::{PERSIST_INTERVAL, RunOutcome, blocking, status_error};
use crate::error::{Error, Result};
use crate::events::Event;
use crate::probe::with_headers;
use crate::storage::Storage;

pub(crate) async fn run(
    ctx: &RunCtx<'_>,
    storage: Arc<dyn Storage>,
    d: &Download,
    cancel: &CancellationToken,
    emit: &impl Fn(Event),
) -> Result<RunOutcome> {
    let RunCtx {
        db,
        client,
        config,
        limits,
    } = *ctx;
    let segment = db.segments(d.id)?[0];
    let mut offset = segment.downloaded;
    let mut total = d.total_size;

    let stall_timeout = config.stall_timeout;
    let mut req = with_headers(client.get(&d.url), &d.request);
    if offset > 0 {
        req = req.header(header::RANGE, format!("bytes={offset}-"));
    }
    let resp = req.send().await?;
    match resp.status() {
        StatusCode::PARTIAL_CONTENT => {}
        StatusCode::OK if offset > 0 => {
            tracing::info!(id = d.id, "server ignored Range; restarting from zero");
            db.set_segment_progress(segment.id, 0)?;
            offset = 0;
        }
        s if s.is_success() => {}
        _ => return Err(status_error(&resp)),
    }
    if total.is_none() && offset == 0 {
        total = resp.content_length();
    }

    let mut w = Writer {
        storage,
        db,
        segment_id: segment.id,
        id: d.id,
        total,
        written: offset,
        block: config.block_size,
        buf: Vec::with_capacity(config.block_size),
        last_persist: Instant::now(),
        last_persisted: offset,
    };
    let mut stream = resp.bytes_stream().map(|r| r.map_err(Error::from));
    loop {
        let next = tokio::select! {
            // Cancellation first: a stopped reader takes no further chunk.
            biased;
            _ = cancel.cancelled() => {
                w.persist(emit).await?;
                return Ok(RunOutcome::Paused);
            }
            next = tokio::time::timeout(stall_timeout, stream.next()) => match next {
                Ok(n) => n,
                Err(_) => Some(Err(Error::Stalled(stall_timeout))),
            },
        };
        match next {
            None => break,
            Some(Err(e)) => {
                w.persist(emit).await?;
                return Err(e);
            }
            Some(Ok(bytes)) => {
                w.buf.extend_from_slice(&bytes);
                // Cancelled while throttled: the select above handles it next.
                limits.acquire(bytes.len() as u64, cancel).await;
                if w.buf.len() >= w.block {
                    w.write_buffer().await?;
                }
                if w.last_persist.elapsed() >= PERSIST_INTERVAL {
                    w.persist(emit).await?;
                    if db.status(d.id)? == Some(Status::Paused) {
                        return Ok(RunOutcome::Paused);
                    }
                }
            }
        }
    }
    w.persist(emit).await?;
    let got = w.written;
    if let Some(expected) = total
        && got != expected
    {
        if got < expected {
            return Err(Error::IncompleteSegment);
        }
        return Err(Error::SizeMismatch { expected, got });
    }
    // Trim leftovers from an older, longer attempt.
    let storage = w.storage.clone();
    blocking(move || {
        storage.set_len(got)?;
        storage.sync()
    })
    .await?;
    Ok(RunOutcome::Completed)
}

/// Buffers incoming bytes and persists progress in the crash-safe order:
/// write → fsync → database row.
struct Writer<'a> {
    storage: Arc<dyn Storage>,
    db: &'a Db,
    segment_id: i64,
    id: i64,
    total: Option<u64>,
    written: u64,
    block: usize,
    buf: Vec<u8>,
    last_persist: Instant,
    last_persisted: u64,
}

impl Writer<'_> {
    async fn write_buffer(&mut self) -> Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let data = std::mem::replace(&mut self.buf, Vec::with_capacity(self.block));
        let len = data.len() as u64;
        let storage = self.storage.clone();
        let offset = self.written;
        blocking(move || storage.write_at(offset, &data)).await?;
        self.written += len;
        Ok(())
    }

    async fn persist(&mut self, emit: &impl Fn(Event)) -> Result<()> {
        self.write_buffer().await?;
        let storage = self.storage.clone();
        blocking(move || storage.sync()).await?;
        self.db
            .set_segment_progress(self.segment_id, self.written)?;
        let elapsed = self.last_persist.elapsed().as_secs_f64().max(1e-3);
        emit(Event::Progress {
            id: self.id,
            downloaded: self.written,
            total: self.total,
            speed: (self.written - self.last_persisted) as f64 / elapsed,
            connections: 1,
        });
        self.last_persisted = self.written;
        self.last_persist = Instant::now();
        Ok(())
    }
}
