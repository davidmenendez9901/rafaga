//! The seam between the queue and the torrent engine. `rafaga-torrent`
//! implements [`TorrentRunner`] (librqbit); the app installs it with
//! [`crate::Manager::set_torrent_runner`] when built with the `torrent`
//! feature. The manager and engine treat a torrent like any download: same
//! queue, statuses, events, data saver and pause; the runner only moves bytes.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use crate::db::{Db, SeedState, TorrentRecord};
use crate::engine::RunOutcome;
use crate::error::Result;
use crate::ratelimit::Limits;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// Progress reported by a runner, about once per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TorrentProgress {
    /// Verified bytes of the selected files.
    pub downloaded: u64,
    /// Size of the selected files, once the metadata is known.
    pub total: Option<u64>,
    /// Bytes per second, received.
    pub speed: f64,
    pub peers: usize,
}

/// One run of a torrent, from start until complete, paused or failed.
/// Seeding of a completed torrent, reported by the runner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeedReport {
    pub id: i64,
    pub state: SeedState,
    /// Bytes per second, sent.
    pub speed: f64,
    pub peers: usize,
    /// False once seeding stopped (limit, user, data cap or removal).
    pub active: bool,
}

/// Stores a [`SeedReport`] and emits [`crate::Event::Seeding`].
pub type SeedReporter = Arc<dyn Fn(SeedReport) + Send + Sync>;

pub struct TorrentRun {
    pub id: i64,
    pub record: TorrentRecord,
    /// `<download folder>/<name>`: the torrent's root once known (see
    /// [`crate::db::NewTorrent::file_path`]). Its parent is the download folder.
    pub file_path: PathBuf,
    /// The global limit (shared with HTTP), this torrent's own limit and
    /// the data saver counter. The runner charges received and sent bytes
    /// to `usage` and follows both rates.
    pub limits: Limits,
    /// The user's pause, a schedule or the data cap. The runner stops
    /// downloading (it may keep the torrent in its session) and returns
    /// [`RunOutcome::Paused`].
    pub cancel: CancellationToken,
    /// For metadata that arrives later (magnet): [`Db::set_torrent_metainfo`].
    pub db: Arc<Db>,
    /// Stores progress and emits [`crate::Event::Progress`].
    pub progress: Arc<dyn Fn(TorrentProgress) + Send + Sync>,
    /// For seeding after completion, which outlives this run.
    pub seed: SeedReporter,
}

pub trait TorrentRunner: Send + Sync + 'static {
    /// Downloads until the selected files are complete and verified
    /// ([`RunOutcome::Completed`]; seeding may continue outside the queue),
    /// or until `run.cancel` fires ([`RunOutcome::Paused`]).
    fn run(&self, run: TorrentRun) -> BoxFuture<Result<RunOutcome>>;

    /// Stops the torrent and forgets it; deletes its files if asked (also
    /// after a restart, when the engine no longer knows the torrent).
    fn remove(
        &self,
        record: TorrentRecord,
        file_path: PathBuf,
        delete_files: bool,
    ) -> BoxFuture<Result<()>>;
}
