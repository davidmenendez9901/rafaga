//! The engine as the Android app uses it: a [`Manager`] with its own Tokio
//! runtime and a synchronous API that the bridge calls from any thread.

use std::collections::HashMap;
use std::path::PathBuf;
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
    pub total_size: Option<u64>,
    pub downloaded: u64,
    pub state: DownloadState,
    pub error: Option<String>,
    /// Bytes per second while downloading; 0 otherwise.
    pub speed: u64,
}

impl DownloadItem {
    fn from_view(v: DownloadView, speed: u64) -> Self {
        let state = DownloadState::from(v.status);
        Self {
            id: v.id,
            url: v.url,
            file_name: v.file_name,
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

/// Coalesces bursts of events into at most this many list updates a second.
const UPDATES_PER_SECOND: u64 = 4;

pub struct Mobile {
    rt: Runtime,
    manager: Arc<Manager>,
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
        let engine = Engine::with_config(
            db,
            backend,
            EngineConfig {
                connections: config.connections.max(1) as usize,
                ..Default::default()
            },
        )
        .map_err(err)?;
        let manager = {
            let _rt = rt.enter();
            Manager::new(engine).map_err(err)?
        };
        manager.set_max_concurrent(config.max_concurrent.max(1) as usize);
        let speeds = Arc::new(Mutex::new(HashMap::new()));
        rt.spawn(track_speeds(manager.subscribe(), Arc::clone(&speeds)));
        Ok(Self {
            rt,
            manager,
            download_dir: PathBuf::from(&config.download_dir),
            speeds,
        })
    }

    pub fn list(&self) -> Result<Vec<DownloadItem>, String> {
        let speeds = self.speeds.lock().unwrap_or_else(|e| e.into_inner());
        Ok(self
            .manager
            .list()
            .map_err(err)?
            .into_iter()
            .map(|v| {
                let speed = speeds.get(&v.id).copied().unwrap_or(0);
                DownloadItem::from_view(v, speed)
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
        self.rt
            .block_on(self.manager.add(url, &opts, true))
            .map_err(err)
    }

    pub fn pause(&self, id: i64) -> Result<(), String> {
        self.rt.block_on(self.manager.pause(id)).map_err(err)
    }

    pub fn resume(&self, id: i64) -> Result<(), String> {
        let _rt = self.rt.enter();
        self.manager.start(id).map_err(err)
    }

    pub fn remove(&self, id: i64, delete_file: bool) -> Result<(), String> {
        self.rt
            .block_on(self.manager.remove(id, delete_file))
            .map_err(err)
    }

    pub fn set_connections(&self, n: u32) {
        self.manager.engine().set_connections(n.max(1) as usize);
    }

    pub fn set_max_concurrent(&self, n: u32) {
        let _rt = self.rt.enter();
        self.manager.set_max_concurrent(n.max(1) as usize);
    }

    /// Calls `sink` with the whole list now and after every change (at most
    /// [`UPDATES_PER_SECOND`] times a second) until it returns false. The
    /// bridge passes a Dart stream here.
    pub fn watch(&self, mut sink: impl FnMut(Vec<DownloadItem>) -> bool + Send + 'static) {
        let mut events = self.manager.subscribe();
        let manager = Arc::clone(&self.manager);
        let speeds = Arc::clone(&self.speeds);
        let snapshot = move || -> Vec<DownloadItem> {
            let speeds = speeds.lock().unwrap_or_else(|e| e.into_inner());
            manager
                .list()
                .unwrap_or_default()
                .into_iter()
                .map(|v| {
                    let speed = speeds.get(&v.id).copied().unwrap_or(0);
                    DownloadItem::from_view(v, speed)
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

    /// Saves progress and stops running downloads.
    pub fn shutdown(&self) {
        self.rt.block_on(self.manager.shutdown());
    }
}

async fn track_speeds(
    mut events: tokio::sync::broadcast::Receiver<Event>,
    speeds: Arc<Mutex<HashMap<i64, u64>>>,
) {
    loop {
        let event = match events.recv().await {
            Ok(e) => e,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => return,
        };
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
    let _once = INIT.lock().unwrap_or_else(|e| e.into_inner());
    if GLOBAL.get().is_none() {
        let mobile = Mobile::new(&config, Arc::new(FsBackend))?;
        let _ = GLOBAL.set(mobile);
    }
    Ok(())
}

/// The engine started by [`init`].
pub fn global() -> Result<&'static Mobile, String> {
    GLOBAL.get().ok_or_else(|| "engine not started".to_owned())
}
