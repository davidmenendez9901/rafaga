//! Multi-connection download with IDM-style dynamic splitting.
//!
//! Each worker owns one segment and one HTTP/1.1 connection. When a worker
//! finishes, the coordinator splits the largest remaining segment in half and
//! gives the second half to a new worker. Overlapping writes after a split are
//! harmless: the same remote file (validated before resuming) yields the same
//! bytes at the same offsets.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use futures_util::StreamExt;
use reqwest::header;
use reqwest::{Client, StatusCode};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use crate::db::RequestOptions;
use crate::db::{Db, Download, Status};
use crate::engine::RunCtx;
use crate::engine::{EngineConfig, PERSIST_INTERVAL, RunOutcome, blocking, status_error};
use crate::error::{Error, Result};
use crate::events::Event;
use crate::probe::with_headers;
use crate::ratelimit::Limits;
use crate::retry::{RetryPolicy, is_retryable, retry_after, sleep_or_cancel};
use crate::storage::Storage;

/// In-memory state of one segment, shared with its worker.
struct Seg {
    id: i64,
    start: u64,
    /// Inclusive end; lowered by splits.
    end: AtomicU64,
    /// Bytes from `start` handed to the storage (written, not yet synced).
    written: AtomicU64,
    /// Bytes from `start` received from the network (≥ `written`).
    received: AtomicU64,
}

impl Seg {
    fn len(&self) -> u64 {
        self.end.load(Ordering::Acquire) + 1 - self.start
    }

    /// Durable-candidate progress, capped at the (possibly shrunk) length.
    fn written_capped(&self) -> u64 {
        self.written.load(Ordering::Acquire).min(self.len())
    }

    fn remaining(&self) -> u64 {
        self.len()
            .saturating_sub(self.received.load(Ordering::Acquire))
    }
}

type Workers = JoinSet<(Arc<Seg>, Result<()>)>;

/// Answers that mean "too many connections", not "this file is broken".
fn is_throttle(e: &Error) -> bool {
    matches!(e, Error::Throttled { .. })
}

/// What every worker needs, cheap to clone.
#[derive(Clone)]
struct WorkerCtx {
    client: Client,
    url: String,
    storage: Arc<dyn Storage>,
    retry: RetryPolicy,
    stall_timeout: std::time::Duration,
    block_size: usize,
    request: RequestOptions,
    /// Shared counter of failed attempts, read by the adaptive logic.
    errors: Arc<AtomicU64>,
    limits: Limits,
}

struct Coordinator<'a> {
    db: &'a Db,
    client: &'a Client,
    storage: Arc<dyn Storage>,
    download: &'a Download,
    config: &'a EngineConfig,
    segs: Mutex<Vec<Arc<Seg>>>,
    errors: Arc<AtomicU64>,
    /// Per-worker cancel tokens, keyed by segment id (to shed connections).
    tokens: Arc<Mutex<HashMap<i64, CancellationToken>>>,
    limits: Limits,
}

/// Seconds without errors before trying one more connection.
const QUIET_TICKS_TO_GROW: u32 = 10;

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
    let total = d.total_size.ok_or(Error::SizeMismatch {
        expected: 0,
        got: 0,
    })?;
    // Preallocate so positional writes never extend the file piecemeal.
    let s = storage.clone();
    blocking(move || {
        if s.len()? != total {
            s.set_len(total)?;
        }
        Ok::<_, std::io::Error>(())
    })
    .await?;

    let segs = db
        .segments(d.id)?
        .into_iter()
        .map(|s| {
            Arc::new(Seg {
                id: s.id,
                start: s.start,
                end: AtomicU64::new(s.end.unwrap_or(total - 1)),
                written: AtomicU64::new(s.downloaded),
                received: AtomicU64::new(s.downloaded),
            })
        })
        .collect::<Vec<_>>();
    let co = Coordinator {
        db,
        client,
        storage,
        download: d,
        config,
        segs: Mutex::new(segs),
        errors: Arc::new(AtomicU64::new(0)),
        tokens: Arc::new(Mutex::new(HashMap::new())),
        limits: limits.clone(),
    };
    co.drive(total, cancel, emit).await
}

impl Coordinator<'_> {
    async fn drive(
        &self,
        total: u64,
        cancel: &CancellationToken,
        emit: &impl Fn(Event),
    ) -> Result<RunOutcome> {
        let workers_cancel = cancel.child_token();
        let mut set: Workers = JoinSet::new();
        let mut pending: Vec<Arc<Seg>> = self
            .segs
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.remaining() > 0)
            .cloned()
            .collect();
        pending.reverse(); // pop() takes the lowest offset first

        // Lowered when the server refuses extra connections (429/503).
        let mut max = self.config.connections;
        let mut throttled = 0;
        let (mut seen_errors, mut quiet_ticks) = (0u64, 0u32);
        let (mut waiting, mut waiting_errors) = (false, 0u64);
        self.fill(&mut set, &mut pending, max, &workers_cancel)?;

        let mut ticker = tokio::time::interval(PERSIST_INTERVAL);
        ticker.tick().await;
        let mut last = (Instant::now(), self.persist_snapshot());
        let outcome = loop {
            // A cancelled worker also returns Ok: check cancellation first so it
            // is never mistaken for a finished segment.
            if cancel.is_cancelled() {
                break Ok(RunOutcome::Paused);
            }
            if set.is_empty() {
                self.fill(&mut set, &mut pending, max, &workers_cancel)?;
                if set.is_empty() {
                    break Ok(RunOutcome::Completed);
                }
            }
            tokio::select! {
                biased;
                _ = cancel.cancelled() => break Ok(RunOutcome::Paused),
                _ = ticker.tick() => {
                    if self.config.adaptive {
                        // AIMD-style: one connection fewer per second with
                        // errors, one more after a quiet period.
                        let errors = self.errors.load(Ordering::Relaxed);
                        if errors > seen_errors {
                            quiet_ticks = 0;
                            if max > 1 {
                                max -= 1;
                                tracing::info!(download = self.download.id, connections = max, "errors: fewer connections");
                                self.shed(set.len(), max);
                            }
                        } else {
                            quiet_ticks += 1;
                            if quiet_ticks >= QUIET_TICKS_TO_GROW && max < self.config.connections {
                                quiet_ticks = 0;
                                max += 1;
                                tracing::info!(download = self.download.id, connections = max, "stable: more connections");
                                self.fill(&mut set, &mut pending, max, &workers_cancel)?;
                            }
                        }
                        seen_errors = errors;
                    }
                    let done = self.persist().await?;
                    // No bytes and failing connections: tell the user we are waiting.
                    let errors_now = self.errors.load(Ordering::Relaxed);
                    if done == last.1 && errors_now > waiting_errors && !waiting {
                        waiting = true;
                        emit(Event::WaitingForNetwork { id: self.download.id });
                    } else if waiting && done > last.1 {
                        waiting = false;
                        emit(Event::NetworkRestored { id: self.download.id });
                    }
                    waiting_errors = errors_now;
                    self.report(&mut last, done, total, set.len(), emit);
                    if self.db.status(self.download.id)? == Some(Status::Paused) {
                        break Ok(RunOutcome::Paused);
                    }
                }
                res = set.join_next() => match res {
                    Some(Ok(_)) if cancel.is_cancelled() => break Ok(RunOutcome::Paused),
                    Some(Ok((seg, Ok(())))) => {
                        throttled = 0;
                        // A shed worker leaves bytes behind: queue them again.
                        if seg.written_capped() < seg.len() {
                            pending.push(seg);
                        }
                        self.fill(&mut set, &mut pending, max, &workers_cancel)?;
                    }
                    Some(Ok((seg, Err(e)))) if is_throttle(&e) && !set.is_empty() => {
                        // The server limits connections: run with fewer and
                        // give this segment to the next free worker.
                        max = set.len();
                        tracing::info!(
                            download = self.download.id,
                            connections = max,
                            error = %e,
                            "server refused a connection; reducing connections"
                        );
                        pending.push(seg);
                    }
                    Some(Ok((seg, Err(e)))) if is_throttle(&e) => {
                        // Even the last connection is refused: wait and retry with one.
                        throttled += 1;
                        if !self.config.retry.allows(throttled) {
                            break Err(e);
                        }
                        let delay = self.config.retry.delay(throttled, retry_after(&e));
                        tracing::warn!(error = %e, ?delay, "server refuses all connections; waiting");
                        let _ = self.persist().await?;
                        if !sleep_or_cancel(delay, cancel).await {
                            break Ok(RunOutcome::Paused);
                        }
                        max = 1;
                        pending.push(seg);
                    }
                    Some(Ok((_, Err(e)))) => break Err(e),
                    Some(Err(e)) => break Err(e.into()),
                    None => {}
                },
            }
        };

        // Stop the remaining workers and let them flush their buffers.
        workers_cancel.cancel();
        while let Some(res) = set.join_next().await {
            if let Ok((_, Err(e))) = res {
                tracing::debug!(error = %e, "worker error during shutdown");
            }
        }
        let done = self.persist().await?;
        if waiting && done > last.1 {
            emit(Event::NetworkRestored {
                id: self.download.id,
            });
        }
        self.report(&mut last, done, total, 0, emit);

        if matches!(outcome, Ok(RunOutcome::Completed)) && done != total {
            return Err(Error::SizeMismatch {
                expected: total,
                got: done,
            });
        }
        outcome
    }

    /// Starts workers up to `max`: pending segments first, then new splits.
    fn fill(
        &self,
        set: &mut Workers,
        pending: &mut Vec<Arc<Seg>>,
        max: usize,
        cancel: &CancellationToken,
    ) -> Result<()> {
        while set.len() < max {
            let next = match pending.pop() {
                Some(s) => Some(s),
                None => self.split_largest()?,
            };
            let Some(seg) = next else { break };
            self.spawn(set, seg, cancel);
        }
        Ok(())
    }

    /// Stops workers until at most `max` run (the one with most bytes left first).
    fn shed(&self, running: usize, max: usize) {
        let tokens = self.tokens.lock().unwrap();
        let segs = self.segs.lock().unwrap();
        let mut victims: Vec<&Arc<Seg>> = segs
            .iter()
            .filter(|s| tokens.get(&s.id).is_some_and(|t| !t.is_cancelled()))
            .collect();
        victims.sort_by_key(|s| std::cmp::Reverse(s.remaining()));
        for seg in victims.into_iter().take(running.saturating_sub(max)) {
            tokens[&seg.id].cancel();
        }
    }

    fn spawn(&self, set: &mut Workers, seg: Arc<Seg>, cancel: &CancellationToken) {
        let ctx = WorkerCtx {
            client: self.client.clone(),
            url: self.download.url.clone(),
            storage: self.storage.clone(),
            retry: self.config.retry.clone(),
            stall_timeout: self.config.stall_timeout,
            block_size: self.config.block_size,
            request: self.download.request.clone(),
            errors: self.errors.clone(),
            limits: self.limits.clone(),
        };
        let cancel = cancel.child_token();
        self.tokens.lock().unwrap().insert(seg.id, cancel.clone());
        let tokens = self.tokens.clone();
        set.spawn(async move {
            let res = worker(&ctx, &seg, &cancel).await;
            tokens.lock().unwrap().remove(&seg.id);
            (seg, res)
        });
    }

    /// Splits the segment with the most bytes left; returns the new second half.
    fn split_largest(&self) -> Result<Option<Arc<Seg>>> {
        let mut segs = self.segs.lock().unwrap();
        let Some(victim) = segs.iter().max_by_key(|s| s.remaining()).cloned() else {
            return Ok(None);
        };
        let remaining = victim.remaining();
        if remaining < 2 * self.config.min_split {
            return Ok(None);
        }
        let old_end = victim.end.load(Ordering::Acquire);
        let pos = victim.start + victim.received.load(Ordering::Acquire);
        let mid = pos + remaining / 2;
        let id = self
            .db
            .split_segment(self.download.id, victim.id, mid - 1, old_end)?;
        victim.end.store(mid - 1, Ordering::Release);
        let new = Arc::new(Seg {
            id,
            start: mid,
            end: AtomicU64::new(old_end),
            written: AtomicU64::new(0),
            received: AtomicU64::new(0),
        });
        segs.push(new.clone());
        tracing::debug!(download = self.download.id, at = mid, "split segment");
        Ok(Some(new))
    }

    fn persist_snapshot(&self) -> u64 {
        self.segs
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.written_capped())
            .sum()
    }

    /// Crash-safe persist: snapshot written counters, fsync, then store them.
    async fn persist(&self) -> Result<u64> {
        let snapshot: Vec<(i64, u64)> = self
            .segs
            .lock()
            .unwrap()
            .iter()
            .map(|s| (s.id, s.written_capped()))
            .collect();
        let storage = self.storage.clone();
        blocking(move || storage.sync()).await?;
        self.db.persist_progress(&snapshot)?;
        Ok(snapshot.iter().map(|(_, n)| n).sum())
    }

    fn report(
        &self,
        last: &mut (Instant, u64),
        done: u64,
        total: u64,
        connections: usize,
        emit: &impl Fn(Event),
    ) {
        let elapsed = last.0.elapsed().as_secs_f64().max(1e-3);
        emit(Event::Progress {
            id: self.download.id,
            downloaded: done,
            total: Some(total),
            speed: done.saturating_sub(last.1) as f64 / elapsed,
            connections,
        });
        *last = (Instant::now(), done);
    }
}

/// Downloads one segment over its own connection until it reaches the
/// segment end (which may shrink while running) or is cancelled.
async fn worker(ctx: &WorkerCtx, seg: &Arc<Seg>, cancel: &CancellationToken) -> Result<()> {
    let mut failures = 0;
    loop {
        let before = seg.written.load(Ordering::Acquire);
        match attempt(ctx, seg, cancel).await {
            Ok(()) => return Ok(()),
            // The coordinator decides how to react to throttling.
            Err(e) if is_throttle(&e) => return Err(e),
            Err(e) if is_retryable(&e) => {
                ctx.errors.fetch_add(1, Ordering::Relaxed);
                if seg.written.load(Ordering::Acquire) > before {
                    failures = 0;
                }
                failures += 1;
                if !ctx.retry.allows(failures) {
                    return Err(e);
                }
                let delay = ctx.retry.delay(failures, retry_after(&e));
                tracing::info!(segment = seg.id, error = %e, failures, ?delay, "reconnecting segment");
                if !sleep_or_cancel(delay, cancel).await {
                    return Ok(());
                }
            }
            Err(e) => return Err(e),
        }
    }
}

/// One request for the rest of the segment.
async fn attempt(ctx: &WorkerCtx, seg: &Arc<Seg>, cancel: &CancellationToken) -> Result<()> {
    let storage = &ctx.storage;
    let written = seg.written.load(Ordering::Acquire);
    // Bytes received but not written by a failed attempt are fetched again.
    seg.received.store(written, Ordering::Release);
    let from = seg.start + written;
    let end = seg.end.load(Ordering::Acquire);
    if from > end {
        return Ok(());
    }
    let resp = tokio::select! {
        _ = cancel.cancelled() => return Ok(()),
        r = with_headers(ctx.client.get(&ctx.url), &ctx.request)
            .header(header::RANGE, format!("bytes={from}-{end}"))
            .send() => r?,
    };
    match resp.status() {
        StatusCode::PARTIAL_CONTENT => {}
        s if s.is_success() => return Err(Error::RangeNotHonored),
        _ => return Err(status_error(&resp)),
    }

    let mut buf: Vec<u8> = Vec::with_capacity(ctx.block_size);
    let mut buf_start = from;
    let mut last_flush = Instant::now();
    let mut stream = resp.bytes_stream();
    let flush = |buf: Vec<u8>, at: u64| {
        let storage = storage.clone();
        let seg = seg.clone();
        async move {
            let len = buf.len() as u64;
            if len > 0 {
                blocking(move || storage.write_at(at, &buf)).await?;
                seg.written
                    .fetch_max(at + len - seg.start, Ordering::AcqRel);
            }
            Ok::<_, Error>(())
        }
    };

    loop {
        let next = tokio::select! {
            // Cancellation first: a stopped reader takes no further chunk.
            biased;
            _ = cancel.cancelled() => None,
            next = tokio::time::timeout(ctx.stall_timeout, stream.next()) => Some(match next {
                Ok(n) => n.map(|r| r.map_err(Error::from)),
                Err(_) => Some(Err(Error::Stalled(ctx.stall_timeout))),
            }),
        };
        let chunk = match next {
            None => break, // cancelled
            Some(None) => break,
            Some(Some(Err(e))) => {
                flush(std::mem::take(&mut buf), buf_start).await?;
                return Err(e);
            }
            Some(Some(Ok(c))) => c,
        };
        let pos = buf_start + buf.len() as u64;
        let end = seg.end.load(Ordering::Acquire);
        let allowed = (end + 1).saturating_sub(pos) as usize;
        let take = chunk.len().min(allowed);
        buf.extend_from_slice(&chunk[..take]);
        seg.received
            .fetch_max(pos + take as u64 - seg.start, Ordering::AcqRel);
        let reached_end = pos + take as u64 > end;
        // Flush at least twice per persist interval so a crash loses little.
        if reached_end
            || buf.len() >= ctx.block_size
            || last_flush.elapsed() >= PERSIST_INTERVAL / 2
        {
            let data = std::mem::replace(&mut buf, Vec::with_capacity(ctx.block_size));
            let at = buf_start;
            buf_start += data.len() as u64;
            flush(data, at).await?;
            last_flush = Instant::now();
        }
        // Every received byte pays, the last chunk included.
        ctx.limits.acquire(take as u64, cancel).await;
        if reached_end {
            return Ok(());
        }
    }
    flush(buf, buf_start).await?;
    if cancel.is_cancelled() || seg.written_capped() >= seg.len() {
        Ok(())
    } else {
        Err(Error::IncompleteSegment)
    }
}
