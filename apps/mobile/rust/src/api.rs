//! What the Flutter app calls. flutter_rust_bridge reads this module and
//! generates the Dart side (`lib/src/rust/`) and `frb_generated.rs`; run
//! `flutter_rust_bridge_codegen generate` in `apps/mobile` after changing it.
//!
//! The types here are plain data for Dart: sizes are `i64` so they arrive as
//! Dart `int` (a `u64` would become `BigInt`).

use flutter_rust_bridge::frb;

use crate::frb_generated::StreamSink;
use crate::mobile::{self, DownloadItem, DownloadState};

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
    /// Where the file is (or will be) on disk: Files and the share sheet
    /// on iOS.
    pub file_path: String,
    pub total_size: Option<i64>,
    pub downloaded: i64,
    pub state: EngineState,
    pub error: Option<String>,
    /// Bytes per second while downloading; 0 otherwise.
    pub speed: i64,
    /// Fill of each connection's range, 0.0–1.0, in file order.
    pub segments: Vec<f32>,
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
            file_path: d.file_path,
            total_size: d.total_size.map(to_i64),
            downloaded: to_i64(d.downloaded),
            state: d.state.into(),
            error: d.error,
            speed: to_i64(d.speed),
            segments: d.segments,
        }
    }
}

#[frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// How many downloads were cut off (kill, reboot, Wi-Fi-only waiting).
/// The app then schedules the background job, which resumes them when its
/// conditions (network, charging) allow.
pub fn interrupted_count() -> Result<u32, String> {
    mobile::global()?
        .interrupted_count()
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

/// An app preference (theme, language); null when never set.
pub fn ui_setting(key: String) -> Result<Option<String>, String> {
    Ok(mobile::global()?.ui_setting(&key).filter(|v| !v.is_empty()))
}

/// Saves an app preference; an empty value clears it.
pub fn set_ui_setting(key: String, value: String) -> Result<(), String> {
    mobile::global()?.set_ui_setting(&key, &value);
    Ok(())
}

/// One entry of the notification center (§6b).
pub struct EngineNotice {
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// The download, or 0 for queue-wide notices.
    pub id: i64,
    /// The desktop's notice key: completed, failed, linkExpired, ...
    pub kind: String,
    pub name: String,
    pub detail: Option<String>,
    pub completed: u32,
    pub failed: u32,
}

/// The notification center's history, newest first.
pub fn notices() -> Result<Vec<EngineNotice>, String> {
    Ok(mobile::global()?
        .notices()
        .into_iter()
        .map(|n| EngineNotice {
            at: n.at,
            id: n.id,
            kind: n.kind,
            name: n.name,
            detail: n.detail,
            completed: n.completed,
            failed: n.failed,
        })
        .collect())
}

pub fn clear_notices() -> Result<(), String> {
    mobile::global()?.clear_notices();
    Ok(())
}

/// Starts the engine where no native code did it first (iOS; on Android
/// `MainActivity` already has, and this is a no-op).
pub fn start_engine(data_dir: String, download_dir: String) -> Result<(), String> {
    mobile::init(mobile::MobileConfig {
        data_dir,
        download_dir,
        connections: 16,
        max_concurrent: 3,
    })
}

/// Starts again the downloads a kill or a reboot cut off. Android leaves
/// this to its background job; iOS calls it when the app opens.
pub fn resume_interrupted() -> Result<u32, String> {
    mobile::global()?
        .resume_interrupted()
        .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
}
