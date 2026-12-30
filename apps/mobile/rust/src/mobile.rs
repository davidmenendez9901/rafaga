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
    /// Handed to iOS's background transfers ([`Mobile::hand_off`]) and not
    /// taken back yet.
    pub background: bool,
}

impl DownloadItem {
    /// `wanted`: the download should be running but waits for the system
    /// (background job not started yet, Wi-Fi-only, charging-only), so a
    /// paused one shows as queued.
    fn from_view(v: DownloadView, speed: u64, wanted: bool, background: bool) -> Self {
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
            background,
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
/// Downloads handed to iOS's background transfers (comma-separated ids),
/// kept until [`Mobile::take_back`] so a kill in the background loses
/// nothing.
const KEY_BACKGROUND: &str = "mobile.background";

/// One byte range for a background transfer. It is a whole segment in the
/// database, so finishing it means the segment is complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandoffRange {
    pub segment_id: i64,
    pub start: u64,
    /// Inclusive.
    pub end: u64,
}

/// A download handed to iOS's background transfers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handoff {
    pub id: i64,
    pub url: String,
    pub file_name: String,
    pub file_path: String,
    pub total_size: u64,
    /// `If-Range` value: a strong ETag, else Last-Modified, so a changed
    /// file answers 200 instead of mixing two versions.
    pub if_range: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    pub cookies: Option<String>,
    pub ranges: Vec<HandoffRange>,
}

/// What [`Mobile::take_back`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TakeBack {
    /// Downloads that were in the background.
    pub ids: Vec<i64>,
    /// Bytes the background transfers wrote.
    pub bytes: u64,
}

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
    background: Arc<Mutex<BTreeSet<i64>>>,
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
        let background: BTreeSet<i64> = db
            .get_setting(KEY_BACKGROUND)
            .map_err(err)?
            .unwrap_or_default()
            .split(',')
            .filter_map(|x| x.parse().ok())
            .collect();
        let background = Arc::new(Mutex::new(background));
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
            background,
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
        let background = self
            .background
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
                let b = background.contains(&v.id);
                DownloadItem::from_view(v, speed, w, b)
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
        let background = Arc::clone(&self.background);
        let snapshot = move || -> Vec<DownloadItem> {
            let speeds = speeds.lock().unwrap_or_else(|e| e.into_inner());
            let wanted = wanted.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let background = background.lock().unwrap_or_else(|e| e.into_inner()).clone();
            manager
                .list()
                .unwrap_or_default()
                .into_iter()
                .map(|v| {
                    let speed = speeds.get(&v.id).copied().unwrap_or(0);
                    let w = wanted.contains(&v.id);
                    let b = background.contains(&v.id);
                    DownloadItem::from_view(v, speed, w, b)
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

    /// iOS is about to suspend the app: stops the running HTTP downloads
    /// that a background transfer can continue (byte ranges, known size;
    /// `https` only unless `allow_http`, as iOS refuses plain HTTP) and
    /// returns what is left of each, as ranges of at most `max_range`
    /// bytes. Each range becomes its own segment, so a finished transfer
    /// completes a segment and [`Self::take_back`] only has to credit it.
    /// The downloads stay wanted; the others are left alone.
    pub fn hand_off(&self, max_range: u64, allow_http: bool) -> Result<Vec<Handoff>, String> {
        let max_range = max_range.max(1);
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let db = self.manager.engine().db();
        let mut out = Vec::new();
        for d in db.list().map_err(err)? {
            let scheme_ok =
                d.url.starts_with("https://") || (allow_http && d.url.starts_with("http://"));
            let Some(total) = d.total_size else { continue };
            if !wanted.contains(&d.id)
                || !self.manager.is_running(d.id)
                || d.kind != rafaga_core::db::Kind::Http
                || !d.accepts_ranges
                || !scheme_ok
                || total == 0
            {
                continue;
            }
            // Waits until the progress is saved; `wanted` is untouched.
            self.rt.block_on(self.manager.pause(d.id)).map_err(err)?;
            // Background transfers write at offsets into the file the
            // engine preallocated; without it they have nowhere to go.
            let len = std::fs::metadata(&d.file_path).map(|m| m.len()).ok();
            if len != Some(total) {
                continue;
            }
            let mut ranges = Vec::new();
            for seg in db.segments(d.id).map_err(err)? {
                let end = seg.end.unwrap_or(total - 1);
                let from = seg.start + seg.downloaded;
                if from > end {
                    continue;
                }
                let mut id = seg.id;
                if seg.downloaded > 0 {
                    // The written prefix keeps the old row, now complete.
                    id = db.split_segment(d.id, seg.id, from - 1, end).map_err(err)?;
                }
                let mut start = from;
                while end - start + 1 > max_range {
                    let next = db
                        .split_segment(d.id, id, start + max_range - 1, end)
                        .map_err(err)?;
                    ranges.push(HandoffRange {
                        segment_id: id,
                        start,
                        end: start + max_range - 1,
                    });
                    start += max_range;
                    id = next;
                }
                ranges.push(HandoffRange {
                    segment_id: id,
                    start,
                    end,
                });
            }
            if ranges.is_empty() {
                continue;
            }
            let if_range = d
                .etag
                .clone()
                .filter(|e| !e.starts_with("W/"))
                .or_else(|| d.last_modified.clone());
            let file_name = d
                .file_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push(Handoff {
                id: d.id,
                url: d.url,
                file_name,
                file_path: d.file_path.to_string_lossy().into_owned(),
                total_size: total,
                if_range,
                referer: d.request.referer,
                // The engine's own when the browser gave none: iOS's
                // default ("… CFNetwork/… Darwin/…") is refused by some
                // servers, and the same client should ask throughout.
                user_agent: Some(
                    d.request
                        .user_agent
                        .unwrap_or_else(|| rafaga_core::engine::USER_AGENT.to_string()),
                ),
                cookies: d.request.cookies,
                ranges,
            });
        }
        {
            let mut b = self.background.lock().unwrap_or_else(|e| e.into_inner());
            b.extend(out.iter().map(|h| h.id));
            save_ids(&self.db, KEY_BACKGROUND, &b);
        }
        // The rows show "continues in the background".
        for h in &out {
            self.manager.engine().emit(Event::StatusChanged {
                id: h.id,
                status: Status::Paused,
            });
        }
        Ok(out)
    }

    /// The app is back: credits the segments whose background transfer
    /// finished (`done`: segment ids; their bytes are already in the
    /// file) and, with `resume`, continues the handed-off downloads with
    /// the engine. Segment ids of other downloads are ignored.
    pub fn take_back(&self, done: &[i64], resume: bool) -> Result<TakeBack, String> {
        let ids: Vec<i64> = {
            let mut b = self.background.lock().unwrap_or_else(|e| e.into_inner());
            let ids = b.iter().copied().collect();
            b.clear();
            save_ids(&self.db, KEY_BACKGROUND, &b);
            ids
        };
        let db = self.manager.engine().db();
        let mut out = TakeBack::default();
        for &id in &ids {
            let Some(d) = db.get(id).map_err(err)? else {
                continue;
            };
            let Some(total) = d.total_size else { continue };
            let mut credit = Vec::new();
            for seg in db.segments(id).map_err(err)? {
                if done.contains(&seg.id) {
                    let len = seg.end.unwrap_or(total - 1) - seg.start + 1;
                    out.bytes += len.saturating_sub(seg.downloaded);
                    credit.push((seg.id, len));
                }
            }
            db.persist_progress(&credit).map_err(err)?;
            out.ids.push(id);
        }
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let _rt = self.rt.enter();
        for &id in &out.ids {
            let status = db.get(id).map_err(err)?.map(|d| d.status);
            if resume && wanted.contains(&id) && status == Some(Status::Paused) {
                self.manager.start(id).map_err(err)?;
            } else if let Some(status) = status {
                self.manager
                    .engine()
                    .emit(Event::StatusChanged { id, status });
            }
        }
        Ok(out)
    }

    /// Saves progress and stops running downloads.
    pub fn shutdown(&self) {
        self.rt.block_on(self.manager.shutdown());
    }
}

fn save_wanted(db: &Db, ids: &BTreeSet<i64>) {
    save_ids(db, KEY_WANTED, ids);
}

fn save_ids(db: &Db, key: &str, ids: &BTreeSet<i64>) {
    let v: Vec<String> = ids.iter().map(i64::to_string).collect();
    if let Err(e) = db.set_setting(key, &v.join(",")) {
        tracing::warn!(error = %e, key, "could not save download ids");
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
