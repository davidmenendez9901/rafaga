//! The engine as the Android app uses it: a [`Manager`] with its own Tokio
//! runtime and a synchronous API that the bridge calls from any thread.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use rafaga_core::db::{Db, Status};
use rafaga_core::storage::{FsBackend, StorageBackend};
use rafaga_core::{AddOptions, DownloadView, Engine, EngineConfig, Event, Manager};
use tokio::runtime::Runtime;
use tokio::sync::broadcast::error::RecvError;

/// What the app passes at start-up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobileConfig {
    /// App-private folder for the database and logs.
    pub data_dir: String,
    /// Where new downloads go.
    pub download_dir: String,
    /// Connections per download (1–16).
    pub connections: u32,
    /// Downloads running at once.
    pub max_concurrent: u32,
}

/// Same states as the core's `Status` (the bridge mirrors this enum in Dart).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadState {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
}

impl From<Status> for DownloadState {
    fn from(s: Status) -> Self {
        match s {
            Status::Queued => Self::Queued,
            Status::Downloading => Self::Downloading,
            Status::Paused => Self::Paused,
            Status::Completed => Self::Completed,
            Status::Failed => Self::Failed,
        }
    }
}

/// One row of the list (the Dart `Download`).
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadItem {
    pub id: i64,
    pub url: String,
    pub file_name: String,
    /// Where the file is (or will be) on disk.
    pub file_path: String,
    pub total_size: Option<u64>,
    pub downloaded: u64,
    pub state: DownloadState,
    pub error: Option<String>,
    /// Bytes per second while downloading; 0 otherwise.
    pub speed: u64,
    /// How full each connection's byte range is (0.0–1.0), in file order:
    /// the detail screen's segment map. Empty for a single unsized stream.
    pub segments: Vec<f32>,
}

impl DownloadItem {
    /// `wanted`: the download should be running but waits for the system
    /// (background job not started yet, Wi-Fi-only, charging-only), so a
    /// paused one shows as queued.
    fn from_view(v: DownloadView, speed: u64, wanted: bool) -> Self {
        let state = match DownloadState::from(v.status) {
            DownloadState::Paused if wanted => DownloadState::Queued,
            s => s,
        };
        let total = v.total_size;
        let segments = v
            .segments
            .iter()
            .filter_map(|seg| {
                // `end` is inclusive; an open range runs to the file's end.
                let end = seg.end.or(total.map(|t| t.saturating_sub(1)))?;
                let len = end.saturating_sub(seg.start) + 1;
                Some((seg.downloaded as f64 / len as f64).clamp(0.0, 1.0) as f32)
            })
            .collect();
        Self {
            segments,
            id: v.id,
            url: v.url,
            file_name: v.file_name,
            file_path: v.file_path.to_string_lossy().into_owned(),
            total_size: v.total_size,
            downloaded: v.downloaded,
            state,
            error: v.error,
            speed: if state == DownloadState::Downloading {
                speed
            } else {
                0
            },
        }
    }
}

/// Settings keys in the core's settings table.
const KEY_CONNECTIONS: &str = "mobile.connections";
const KEY_MAX_CONCURRENT: &str = "mobile.max_concurrent";
/// Prefix for the app's own preferences (theme, language), kept apart
/// from the engine's keys so the app can never overwrite them.
const UI_PREFIX: &str = "mobile.ui.";
/// Downloads the user wants running (comma-separated ids). A graceful stop
/// (the system ending the background job, the app closing) leaves them
/// `paused` in the database, so this marker is what tells "interrupted"
/// apart from "paused by the user" after a restart or a reboot.
const KEY_WANTED: &str = "mobile.wanted";

/// What the background job shows and decides on (Kotlin reads it as JSON).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Summary {
    /// Downloading or waiting in the queue.
    pub active: u32,
    pub downloaded: u64,
    /// Sum of known sizes of the active downloads; 0 when none is known.
    pub total: u64,
    pub speed: u64,
    /// Name of the first active download, for a one-line notification.
    pub first_name: Option<String>,
}

/// Coalesces bursts of events into at most this many list updates a second.
const UPDATES_PER_SECOND: u64 = 4;

pub struct Mobile {
    rt: Runtime,
    manager: Arc<Manager>,
    db: Arc<Db>,
    wanted: Arc<Mutex<BTreeSet<i64>>>,
    download_dir: PathBuf,
    /// Latest speed per running download (the stored rows carry none).
    speeds: Arc<Mutex<HashMap<i64, u64>>>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Mobile {
    pub fn new(config: &MobileConfig, backend: Arc<dyn StorageBackend>) -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("rafaga-engine")
            .enable_all()
            .build()
            .map_err(err)?;
        let data_dir = PathBuf::from(&config.data_dir);
        std::fs::create_dir_all(&data_dir).map_err(err)?;
        let db = Arc::new(Db::open(&data_dir.join("rafaga.db")).map_err(err)?);
        let setting = |key: &str, default: u32| -> u32 {
            db.get_setting(key)
                .ok()
                .flatten()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        let connections = setting(KEY_CONNECTIONS, config.connections).clamp(1, 16);
        let max_concurrent = setting(KEY_MAX_CONCURRENT, config.max_concurrent).max(1);
        // iOS moved the app's container (reinstall, update): follow it.
        crate::relocate::follow_moved_folder(&db, Path::new(&config.download_dir));
        // Read before `Manager::new` resets running rows to paused: rows
        // still `downloading`/`queued` mean the process died mid-download.
        let rows = db.list().map_err(err)?;
        let mut wanted: BTreeSet<i64> = db
            .get_setting(KEY_WANTED)
            .map_err(err)?
            .unwrap_or_default()
            .split(',')
            .filter_map(|x| x.parse().ok())
            .collect();
        wanted.extend(
            rows.iter()
                .filter(|d| matches!(d.status, Status::Downloading | Status::Queued))
                .map(|d| d.id),
        );
        wanted.retain(|id| {
            rows.iter()
                .any(|d| d.id == *id && !matches!(d.status, Status::Completed | Status::Failed))
        });
        let wanted = Arc::new(Mutex::new(wanted));
        save_wanted(&db, &wanted.lock().unwrap_or_else(|e| e.into_inner()));
        let engine = Engine::with_config(
            Arc::clone(&db),
            backend,
            EngineConfig {
                connections: connections as usize,
                // When Android sees no network it stops the background job
                // and the downloads are suspended; a connection that only
                // looks alive (captive portal, dead mobile cell) should not
                // use up a fixed number of retries during a long download.
                retry: rafaga_core::retry::RetryPolicy::infinite(),
                ..Default::default()
            },
        )
        .map_err(err)?;
        let manager = {
            let _rt = rt.enter();
            Manager::new(engine).map_err(err)?
        };
        manager.set_max_concurrent(max_concurrent as usize);
        let speeds = Arc::new(Mutex::new(HashMap::new()));
        rt.spawn(track(
            manager.subscribe(),
            Arc::clone(&speeds),
            Arc::clone(&wanted),
            Arc::clone(&db),
        ));
        Ok(Self {
            rt,
            manager,
            db,
            wanted,
            download_dir: PathBuf::from(&config.download_dir),
            speeds,
        })
    }

    pub fn list(&self) -> Result<Vec<DownloadItem>, String> {
        let speeds = self.speeds.lock().unwrap_or_else(|e| e.into_inner());
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Ok(self
            .manager
            .list()
            .map_err(err)?
            .into_iter()
            .map(|v| {
                let speed = speeds.get(&v.id).copied().unwrap_or(0);
                let w = wanted.contains(&v.id);
                DownloadItem::from_view(v, speed, w)
            })
            .collect())
    }

    /// Adds an http(s) link to the download folder and starts it.
    pub fn add(&self, url: &str) -> Result<i64, String> {
        let url = url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("only http(s) links are accepted".into());
        }
        let opts = AddOptions {
            dir: self.download_dir.clone(),
            ..Default::default()
        };
        let id = self
            .rt
            .block_on(self.manager.add(url, &opts, true))
            .map_err(err)?;
        self.want(id, true);
        Ok(id)
    }

    /// Pauses at the user's request: the download stays paused after a
    /// restart.
    pub fn pause(&self, id: i64) -> Result<(), String> {
        self.want(id, false);
        self.rt.block_on(self.manager.pause(id)).map_err(err)
    }

    pub fn resume(&self, id: i64) -> Result<(), String> {
        let _rt = self.rt.enter();
        self.manager.start(id).map_err(err)?;
        self.want(id, true);
        Ok(())
    }

    pub fn remove(&self, id: i64, delete_file: bool) -> Result<(), String> {
        self.want(id, false);
        self.rt
            .block_on(self.manager.remove(id, delete_file))
            .map_err(err)
    }

    /// Starts again the downloads that were running when the process
    /// stopped (killed, rebooted, or the background job ended). Returns
    /// how many were started.
    pub fn resume_interrupted(&self) -> Result<usize, String> {
        let ids: Vec<i64> = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied()
            .collect();
        let _rt = self.rt.enter();
        let mut started = 0;
        for d in self.manager.list().map_err(err)? {
            if ids.contains(&d.id) && d.status == Status::Paused {
                self.manager.start(d.id).map_err(err)?;
                started += 1;
            }
        }
        Ok(started)
    }

    /// How many downloads [`Self::resume_interrupted`] would start.
    pub fn interrupted_count(&self) -> Result<usize, String> {
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Ok(self
            .manager
            .list()
            .map_err(err)?
            .iter()
            .filter(|d| wanted.contains(&d.id) && d.status == Status::Paused)
            .count())
    }

    /// Totals for the background job's notification.
    pub fn summary(&self) -> Result<Summary, String> {
        let mut s = Summary::default();
        for d in self.list()? {
            if matches!(d.state, DownloadState::Downloading | DownloadState::Queued) {
                s.active += 1;
                s.downloaded += d.downloaded;
                s.total += d.total_size.unwrap_or(0);
                s.speed += d.speed;
                if s.first_name.is_none() {
                    s.first_name = Some(d.file_name);
                }
            }
        }
        Ok(s)
    }

    /// [`Self::summary`] plus each download's id, name, state and error,
    /// as JSON for the Android background job.
    pub fn status_json(&self) -> Result<String, String> {
        #[derive(serde::Serialize)]
        struct Item {
            id: i64,
            name: String,
            path: String,
            state: &'static str,
            error: Option<String>,
        }
        #[derive(serde::Serialize)]
        struct Status {
            #[serde(flatten)]
            summary: Summary,
            items: Vec<Item>,
        }
        let items = self
            .list()?
            .into_iter()
            .map(|d| Item {
                id: d.id,
                name: d.file_name,
                path: d.file_path,
                state: match d.state {
                    DownloadState::Queued => "queued",
                    DownloadState::Downloading => "downloading",
                    DownloadState::Paused => "paused",
                    DownloadState::Completed => "completed",
                    DownloadState::Failed => "failed",
                },
                error: d.error,
            })
            .collect();
        serde_json::to_string(&Status {
            summary: self.summary()?,
            items,
        })
        .map_err(err)
    }

    pub fn connections(&self) -> u32 {
        self.manager.engine().connections() as u32
    }

    pub fn max_concurrent(&self) -> u32 {
        self.manager.max_concurrent() as u32
    }

    pub fn set_connections(&self, n: u32) {
        let n = n.clamp(1, 16);
        self.manager.engine().set_connections(n as usize);
        let _ = self.db.set_setting(KEY_CONNECTIONS, &n.to_string());
    }

    pub fn set_max_concurrent(&self, n: u32) {
        let n = n.max(1);
        let _rt = self.rt.enter();
        self.manager.set_max_concurrent(n as usize);
        let _ = self.db.set_setting(KEY_MAX_CONCURRENT, &n.to_string());
    }

    /// An app preference (theme, language) saved with [`Self::set_ui_setting`].
    pub fn ui_setting(&self, key: &str) -> Option<String> {
        self.db
            .get_setting(&format!("{UI_PREFIX}{key}"))
            .ok()
            .flatten()
    }

    /// Saves an app preference; an empty value clears it.
    pub fn set_ui_setting(&self, key: &str, value: &str) {
        let _ = self.db.set_setting(&format!("{UI_PREFIX}{key}"), value);
    }

    /// The notification center's history, newest first.
    pub fn notices(&self) -> Vec<crate::notices::Notice> {
        crate::notices::load(&self.db)
    }

    pub fn clear_notices(&self) {
        crate::notices::clear(&self.db);
    }

    fn want(&self, id: i64, on: bool) {
        let mut w = self.wanted.lock().unwrap_or_else(|e| e.into_inner());
        let changed = if on { w.insert(id) } else { w.remove(&id) };
        if changed {
            save_wanted(&self.db, &w);
        }
    }

    /// Calls `sink` with the whole list now and after every change (at most
    /// [`UPDATES_PER_SECOND`] times a second) until it returns false. The
    /// bridge passes a Dart stream here.
    pub fn watch(&self, mut sink: impl FnMut(Vec<DownloadItem>) -> bool + Send + 'static) {
        let mut events = self.manager.subscribe();
        let manager = Arc::clone(&self.manager);
        let speeds = Arc::clone(&self.speeds);
        let wanted = Arc::clone(&self.wanted);
        let snapshot = move || -> Vec<DownloadItem> {
            let speeds = speeds.lock().unwrap_or_else(|e| e.into_inner());
            let wanted = wanted.lock().unwrap_or_else(|e| e.into_inner()).clone();
            manager
                .list()
                .unwrap_or_default()
                .into_iter()
                .map(|v| {
                    let speed = speeds.get(&v.id).copied().unwrap_or(0);
                    let w = wanted.contains(&v.id);
                    DownloadItem::from_view(v, speed, w)
                })
                .collect()
        };
        self.rt.spawn(async move {
            if !sink(snapshot()) {
                return;
            }
            let pause = Duration::from_millis(1000 / UPDATES_PER_SECOND);
            loop {
                match events.recv().await {
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return,
                }
                // Let the burst finish, then drop what queued up meanwhile.
                tokio::time::sleep(pause).await;
                while let Ok(_) | Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) =
                    events.try_recv()
                {}
                if !sink(snapshot()) {
                    return;
                }
            }
        });
    }

    /// Stops running downloads but keeps them wanted, so
    /// [`Self::resume_interrupted`] continues them: the system ended the
    /// background job (network lost, quota), and retrying meanwhile would
    /// only use up the retries.
    pub fn suspend(&self) {
        let _rt = self.rt.enter();
        if let Err(e) = self.rt.block_on(self.manager.pause_all()) {
            tracing::warn!(error = %e, "could not suspend downloads");
        }
    }

    /// Saves progress and stops running downloads.
    pub fn shutdown(&self) {
        self.rt.block_on(self.manager.shutdown());
    }
}

fn save_wanted(db: &Db, ids: &BTreeSet<i64>) {
    let v: Vec<String> = ids.iter().map(i64::to_string).collect();
    if let Err(e) = db.set_setting(KEY_WANTED, &v.join(",")) {
        tracing::warn!(error = %e, "could not save the running downloads");
    }
}

/// Keeps speeds current and drops finished downloads from the wanted set.
async fn track(
    mut events: tokio::sync::broadcast::Receiver<Event>,
    speeds: Arc<Mutex<HashMap<i64, u64>>>,
    wanted: Arc<Mutex<BTreeSet<i64>>>,
    db: Arc<Db>,
) {
    loop {
        let event = match events.recv().await {
            Ok(e) => e,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => return,
        };
        let finished = match &event {
            Event::StatusChanged { id, status } => {
                matches!(status, Status::Completed | Status::Failed).then_some(*id)
            }
            Event::Completed { id, .. } | Event::Failed { id, .. } => Some(*id),
            _ => None,
        };
        if let Some(n) = crate::notices::notice_for(&event, &db) {
            crate::notices::record(&db, n);
        }
        if let Some(id) = finished {
            let mut w = wanted.lock().unwrap_or_else(|e| e.into_inner());
            if w.remove(&id) {
                save_wanted(&db, &w);
            }
        }
        let mut map = speeds.lock().unwrap_or_else(|e| e.into_inner());
        match event {
            Event::Progress { id, speed, .. } => {
                map.insert(id, speed.max(0.0) as u64);
            }
            Event::StatusChanged { id, status, .. } if status != Status::Downloading => {
                map.remove(&id);
            }
            Event::Removed { id } => {
                map.remove(&id);
            }
            _ => {}
        }
    }
}

static GLOBAL: OnceLock<Mobile> = OnceLock::new();
static INIT: Mutex<()> = Mutex::new(());

/// Starts the process-wide engine; later calls are no-ops. Downloads go to
/// `download_dir` through the regular file system until the descriptor
/// backend ([`crate::fd`]) is wired to Kotlin.
pub fn init(config: MobileConfig) -> Result<(), String> {
    init_with(config, Arc::new(FsBackend))
}

/// [`init`] with the platform's storage (Android: files opened by Kotlin,
/// see `android.rs`).
pub fn init_with(config: MobileConfig, backend: Arc<dyn StorageBackend>) -> Result<(), String> {
    let _once = INIT.lock().unwrap_or_else(|e| e.into_inner());
    if GLOBAL.get().is_none() {
        let mobile = Mobile::new(&config, backend)?;
        let _ = GLOBAL.set(mobile);
    }
    Ok(())
}

/// The engine started by [`init`].
pub fn global() -> Result<&'static Mobile, String> {
    GLOBAL.get().ok_or_else(|| "engine not started".to_owned())
}
