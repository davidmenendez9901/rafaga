//! In-app updates (plan Sprint 10): signed updates from GitHub Releases.
//!
//! Checks shortly after launch and then daily. When an update is found the
//! UI gets [`UPDATE_EVENT`] and a §6b "App update available" notification is
//! shown; installing pauses the downloads (progress is saved) and restarts.

use serde::Serialize;

/// Webview event: an update is available.
#[cfg(feature = "self-update")]
pub const UPDATE_EVENT: &str = "rafaga://update";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
}

#[cfg(feature = "self-update")]
mod imp {
    use std::sync::Mutex;
    use std::time::Duration;

    use tauri::{AppHandle, Emitter, Manager as _};
    use tauri_plugin_updater::{Update, UpdaterExt};

    use super::{UPDATE_EVENT, UpdateInfo};
    use crate::{AppState, Settings};

    const FIRST_CHECK: Duration = Duration::from_secs(20);
    const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

    /// The update found by the last check.
    #[derive(Default)]
    pub struct Pending(Mutex<Option<Update>>);

    pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry, tauri_plugin_updater::Config> {
        tauri_plugin_updater::Builder::new().build()
    }

    /// Whether this build has a public key and endpoint to check against.
    fn configured(app: &AppHandle) -> bool {
        app.config()
            .plugins
            .0
            .get("updater")
            .and_then(|u| u.get("pubkey"))
            .and_then(|k| k.as_str())
            .is_some_and(|k| !k.trim().is_empty())
    }

    pub fn start(app: AppHandle) {
        app.manage(Pending::default());
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(FIRST_CHECK).await;
            loop {
                let auto = {
                    let manager = app.state::<AppState>().manager.clone();
                    Settings::load(manager.engine().db()).auto_update
                };
                if auto && let Err(e) = check(&app).await {
                    tracing::info!(error = %e, "update check failed");
                }
                tokio::time::sleep(EVERY).await;
            }
        });
    }

    /// Checks now. Emits [`UPDATE_EVENT`] and notifies when there is one.
    pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
        if !configured(app) {
            return Err("updates are not configured in this build".into());
        }
        let update = app
            .updater()
            .map_err(|e| e.to_string())?
            .check()
            .await
            .map_err(|e| e.to_string())?;
        let Some(update) = update else {
            return Ok(None);
        };
        let info = UpdateInfo {
            version: update.version.clone(),
            current: update.current_version.clone(),
            notes: update.body.clone(),
        };
        tracing::info!(version = %info.version, "update available");
        *app.state::<Pending>().0.lock().unwrap() = Some(update);
        let _ = app.emit(UPDATE_EVENT, &info);
        crate::notify::update_available(app, &info.version);
        Ok(Some(info))
    }

    /// Downloads, verifies (signature) and installs the pending update, then
    /// restarts. Downloads are paused first so their progress is saved.
    pub async fn install(app: &AppHandle) -> Result<(), String> {
        let update = app
            .state::<Pending>()
            .0
            .lock()
            .unwrap()
            .take()
            .ok_or("no update to install")?;
        let manager = app.state::<AppState>().manager.clone();
        manager.shutdown().await;
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(|e| e.to_string())?;
        app.restart();
    }
}

#[cfg(feature = "self-update")]
pub use imp::{check, install, plugin, start};

#[cfg(not(feature = "self-update"))]
pub fn start(_app: tauri::AppHandle) {}

#[cfg(not(feature = "self-update"))]
pub async fn check(_app: &tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    Err("this build is updated by its store or package manager".into())
}

#[cfg(not(feature = "self-update"))]
pub async fn install(_app: &tauri::AppHandle) -> Result<(), String> {
    Err("this build is updated by its store or package manager".into())
}
