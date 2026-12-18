//! Torrents in the desktop app: magnet links and `.torrent` files reach the
//! add dialog (the user picks files), then the manager's queue. Built with
//! the `torrent` feature; without it the commands answer that torrents are
//! not included.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Tells the webview that torrents wait in [`take_pending`].
pub const ADD_TORRENT_EVENT: &str = "rafaga://add-torrent";

/// Torrents handed to the app (Open With, magnet links, the extension) and
/// not yet shown. Kept here rather than only emitted: when a magnet click
/// launches the app, the webview is not listening yet.
static PENDING: std::sync::Mutex<Vec<TorrentSource>> = std::sync::Mutex::new(Vec::new());

/// Queues a torrent for the add dialog and tells the webview.
pub fn offer(app: &tauri::AppHandle, source: TorrentSource) {
    use tauri::Emitter;
    PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(source);
    crate::tray::show_main(app);
    let _ = app.emit(ADD_TORRENT_EVENT, ());
}

/// Torrents waiting for the add dialog, oldest first.
pub fn take_pending() -> Vec<TorrentSource> {
    std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(any(feature = "torrent", test))]
/// Largest `.torrent` file read (real ones are well under 1 MiB).
const MAX_TORRENT_FILE: u64 = 16 * 1024 * 1024;

/// Longest magnet link accepted (they carry trackers, rarely over 2 KiB).
const MAX_MAGNET: usize = 16 * 1024;

/// Where a torrent comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TorrentSource {
    Magnet { uri: String },
    File { path: PathBuf },
}

impl TorrentSource {
    /// A magnet link or a path to a `.torrent` file, as dropped, opened or
    /// pasted.
    pub fn detect(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.len() > 8 && s.is_char_boundary(8) && s[..8].eq_ignore_ascii_case("magnet:?") {
            // Same limits as other links from outside (no spaces, no control
            // characters, bounded length).
            if s.len() > MAX_MAGNET || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return None;
            }
            return Some(Self::Magnet { uri: s.to_owned() });
        }
        let path = Path::new(s);
        is_torrent_file(path).then(|| Self::File {
            path: path.to_path_buf(),
        })
    }
}

pub fn is_torrent_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("torrent"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentFileView {
    pub path: String,
    pub size: u64,
}

/// What the add dialog shows before the user picks files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentPreview {
    pub info_hash: String,
    pub name: String,
    pub files: Vec<TorrentFileView>,
    pub total_size: u64,
}

#[cfg(any(feature = "torrent", test))]
fn read_torrent_file(path: &Path) -> Result<Vec<u8>, String> {
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_TORRENT_FILE {
        return Err("this file is too large to be a .torrent".into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

#[cfg(feature = "torrent")]
pub use enabled::*;

#[cfg(feature = "torrent")]
mod enabled {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use rafaga_core::Manager;
    use rafaga_core::db::NewTorrent;
    use rafaga_torrent::{
        Config, LibrqbitRunner, SeedPolicy, SeedStart, TorrentInfo, parse_magnet, parse_torrent,
    };

    use crate::settings::SeedingPrefs;

    use super::*;

    /// Waiting for a magnet's metadata in the add dialog; after that the
    /// user can still add it and pick files later.
    const INSPECT_TIMEOUT: Duration = Duration::from_secs(90);

    fn policy(p: &SeedingPrefs) -> SeedPolicy {
        SeedPolicy {
            enabled: p.enabled,
            ratio: f64::from(p.ratio_percent) / 100.0,
            time: Duration::from_secs(u64::from(p.minutes) * 60),
        }
    }

    pub struct Torrents {
        runner: LibrqbitRunner,
        /// Metadata fetched for the add dialog, by info hash, so adding the
        /// magnet does not ask the peers again.
        resolved: Mutex<HashMap<String, Vec<u8>>>,
    }

    impl Torrents {
        /// Installs the runner in the engine. Nothing touches the network
        /// until the first torrent starts.
        pub fn install(manager: &Manager, data_dir: &Path) -> Arc<Self> {
            let runner = LibrqbitRunner::new(Config::new(data_dir.join("torrent")));
            manager
                .engine()
                .set_torrent_runner(Arc::new(runner.clone()));
            Arc::new(Self {
                runner,
                resolved: Mutex::default(),
            })
        }

        pub async fn shutdown(&self) {
            self.runner.shutdown().await;
        }

        pub fn apply(&self, prefs: &SeedingPrefs) {
            self.runner.set_seed_policy(policy(prefs));
        }

        /// Seeds again the completed torrents whose limits are not reached
        /// (app launch). Runs in the background: files are re-checked first.
        pub fn resume_seeding(self: &Arc<Self>, manager: &Arc<Manager>) {
            let engine = manager.engine();
            let db = engine.db();
            let ids = match db.torrents_to_seed() {
                Ok(ids) => ids,
                Err(e) => {
                    tracing::warn!(error = %e, "torrents to seed not read");
                    return;
                }
            };
            for id in ids {
                let (Ok(Some(record)), Ok(Some(d))) = (db.torrent(id), db.get(id)) else {
                    continue;
                };
                let start = SeedStart {
                    id,
                    record,
                    file_path: d.file_path,
                    usage: Some(engine.usage_arc()),
                    report: engine.seed_reporter(),
                };
                let me = self.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = me.runner.resume_seeding(start).await {
                        tracing::warn!(id, error = %e, "seeding not resumed");
                    }
                });
            }
        }

        /// The user stopped sharing a completed torrent.
        pub fn stop_seeding(&self, manager: &Manager, id: i64) -> Result<(), String> {
            let db = manager.engine().db();
            let record = db
                .torrent(id)
                .map_err(|e| e.to_string())?
                .ok_or("not a torrent")?;
            if !self.runner.stop_seeding(&record.info_hash) {
                // Not running (e.g. waiting for the data cap): just record it.
                let seed = rafaga_core::db::SeedState {
                    done: true,
                    ..record.seed
                };
                manager.engine().seed_reporter()(rafaga_core::torrent::SeedReport {
                    id,
                    state: seed,
                    speed: 0.0,
                    peers: 0,
                    active: false,
                });
            }
            Ok(())
        }

        async fn info(&self, source: &TorrentSource) -> Result<TorrentInfo, String> {
            match source {
                TorrentSource::File { path } => {
                    parse_torrent(&read_torrent_file(path)?).map_err(|e| e.to_string())
                }
                TorrentSource::Magnet { uri } => {
                    let (hash, _) = parse_magnet(uri).map_err(|e| e.to_string())?;
                    if let Some(bytes) = self.resolved.lock().unwrap().get(&hash) {
                        return parse_torrent(bytes).map_err(|e| e.to_string());
                    }
                    let info =
                        tokio::time::timeout(INSPECT_TIMEOUT, self.runner.inspect_magnet(uri))
                            .await
                            .map_err(|_| "no peer sent the file list yet".to_string())?
                            .map_err(|e| e.to_string())?;
                    self.resolved
                        .lock()
                        .unwrap()
                        .insert(hash, info.metainfo.clone());
                    Ok(info)
                }
            }
        }

        pub async fn inspect(&self, source: &TorrentSource) -> Result<TorrentPreview, String> {
            let info = self.info(source).await?;
            Ok(TorrentPreview {
                total_size: info.selected_size(None),
                info_hash: info.info_hash,
                name: info.name,
                files: info
                    .files
                    .into_iter()
                    .map(|(p, size)| TorrentFileView {
                        path: p.to_string_lossy().into_owned(),
                        size,
                    })
                    .collect(),
            })
        }

        /// What to store for a new torrent. A magnet whose metadata is not
        /// known yet is fetched when it starts.
        pub fn new_torrent(
            &self,
            source: &TorrentSource,
            dir: &Path,
            only_files: Option<Vec<usize>>,
        ) -> Result<NewTorrent, String> {
            let only_files = only_files.filter(|f| !f.is_empty());
            match source {
                TorrentSource::File { path } => {
                    let bytes = read_torrent_file(path)?;
                    let info = parse_torrent(&bytes).map_err(|e| e.to_string())?;
                    Ok(from_info(
                        path.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        None,
                        &info,
                        dir,
                        only_files,
                    ))
                }
                TorrentSource::Magnet { uri } => {
                    let (hash, name) = parse_magnet(uri).map_err(|e| e.to_string())?;
                    let known = self.resolved.lock().unwrap().get(&hash).cloned();
                    if let Some(bytes) = known {
                        let info = parse_torrent(&bytes).map_err(|e| e.to_string())?;
                        return Ok(from_info(
                            uri.clone(),
                            Some(uri.clone()),
                            &info,
                            dir,
                            only_files,
                        ));
                    }
                    let shown = name
                        .map(|n| rafaga_core::probe::sanitize_file_name(&n))
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| hash.clone());
                    Ok(NewTorrent {
                        url: uri.clone(),
                        file_path: dir.join(shown),
                        info_hash: hash,
                        metainfo: None,
                        magnet: Some(uri.clone()),
                        total_size: None,
                        only_files,
                    })
                }
            }
        }
    }

    fn from_info(
        url: String,
        magnet: Option<String>,
        info: &TorrentInfo,
        dir: &Path,
        only_files: Option<Vec<usize>>,
    ) -> NewTorrent {
        NewTorrent {
            url,
            file_path: info.root_in(dir),
            info_hash: info.info_hash.clone(),
            metainfo: Some(info.metainfo.clone()),
            magnet,
            total_size: Some(info.selected_size(only_files.as_deref())),
            only_files,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_magnets_and_torrent_files() {
        assert_eq!(
            TorrentSource::detect(" magnet:?xt=urn:btih:abc "),
            Some(TorrentSource::Magnet {
                uri: "magnet:?xt=urn:btih:abc".into()
            })
        );
        assert_eq!(
            TorrentSource::detect("MAGNET:?xt=urn:btih:abc"),
            Some(TorrentSource::Magnet {
                uri: "MAGNET:?xt=urn:btih:abc".into()
            })
        );
        assert_eq!(
            TorrentSource::detect("/Users/x/Downloads/ubuntu.iso.torrent"),
            Some(TorrentSource::File {
                path: "/Users/x/Downloads/ubuntu.iso.torrent".into()
            })
        );
        assert_eq!(TorrentSource::detect("https://example.com/a.iso"), None);
        assert_eq!(TorrentSource::detect("magnet:"), None);
        assert_eq!(TorrentSource::detect("magnet:?xt=a b"), None);
        assert_eq!(TorrentSource::detect("magnet:?xt=a\u{7}"), None);
        let long = format!("magnet:?xt={}", "a".repeat(MAX_MAGNET));
        assert_eq!(TorrentSource::detect(&long), None);
    }

    #[test]
    fn refuses_huge_files_as_torrents() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("big.torrent");
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(MAX_TORRENT_FILE + 1).unwrap();
        assert!(read_torrent_file(&p).is_err());
    }
}
