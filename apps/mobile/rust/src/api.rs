//! What the Flutter app calls. flutter_rust_bridge reads this module and
//! generates the Dart side (`lib/src/rust/`) and `frb_generated.rs`; run
//! `flutter_rust_bridge_codegen generate` in `apps/mobile` after changing it.
//!
//! The types here are plain data for Dart: sizes are `i64` so they arrive as
//! Dart `int` (a `u64` would become `BigInt`).

use flutter_rust_bridge::frb;

use crate::frb_generated::StreamSink;
use crate::mobile::{self, DownloadItem, DownloadState, MobileConfig};

/// Same states as the core's `Status` (the Dart `DownloadStatus`).
pub enum EngineState {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
}

impl From<DownloadState> for EngineState {
    fn from(s: DownloadState) -> Self {
        match s {
            DownloadState::Queued => Self::Queued,
            DownloadState::Downloading => Self::Downloading,
            DownloadState::Paused => Self::Paused,
            DownloadState::Completed => Self::Completed,
            DownloadState::Failed => Self::Failed,
        }
    }
}

/// One row of the list (the Dart `Download`).
pub struct EngineDownload {
    pub id: i64,
    pub url: String,
    pub file_name: String,
    pub total_size: Option<i64>,
    pub downloaded: i64,
    pub state: EngineState,
    pub error: Option<String>,
    /// Bytes per second while downloading; 0 otherwise.
    pub speed: i64,
}

fn to_i64(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl From<DownloadItem> for EngineDownload {
    fn from(d: DownloadItem) -> Self {
        Self {
            id: d.id,
            url: d.url,
            file_name: d.file_name,
            total_size: d.total_size.map(to_i64),
            downloaded: to_i64(d.downloaded),
            state: d.state.into(),
            error: d.error,
            speed: to_i64(d.speed),
        }
    }
}

#[frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// Starts the process-wide engine; later calls are no-ops.
pub fn start_engine(
    data_dir: String,
    download_dir: String,
    connections: u32,
    max_concurrent: u32,
) -> Result<(), String> {
    mobile::init(MobileConfig {
        data_dir,
        download_dir,
        connections,
        max_concurrent,
    })
}

/// Starts again what was running when the app last stopped; returns how
/// many. The app then makes sure the background job runs.
pub fn resume_interrupted() -> Result<u32, String> {
    mobile::global()?
        .resume_interrupted()
        .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
}

/// Saved connections per download and downloads at once.
pub fn engine_settings() -> Result<Vec<u32>, String> {
    let m = mobile::global()?;
    Ok(vec![m.connections(), m.max_concurrent()])
}

/// Sends the whole list now and after every change (at most 4 times a
/// second) until Dart cancels the stream.
pub fn watch_downloads(sink: StreamSink<Vec<EngineDownload>>) -> Result<(), String> {
    mobile::global()?.watch(move |items| {
        sink.add(items.into_iter().map(EngineDownload::from).collect())
            .is_ok()
    });
    Ok(())
}

/// Adds an http(s) link and starts it; returns its id.
pub fn add_download(url: String) -> Result<i64, String> {
    mobile::global()?.add(&url)
}

pub fn pause_download(id: i64) -> Result<(), String> {
    mobile::global()?.pause(id)
}

pub fn resume_download(id: i64) -> Result<(), String> {
    mobile::global()?.resume(id)
}

pub fn remove_download(id: i64, delete_file: bool) -> Result<(), String> {
    mobile::global()?.remove(id, delete_file)
}

pub fn set_connections(n: u32) -> Result<(), String> {
    mobile::global()?.set_connections(n);
    Ok(())
}

pub fn set_max_concurrent(n: u32) -> Result<(), String> {
    mobile::global()?.set_max_concurrent(n);
    Ok(())
}
