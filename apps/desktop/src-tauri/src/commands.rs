//! Commands the webview calls with `invoke`.

use std::path::PathBuf;

use rafaga_core::{AddOptions, DownloadView};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, Settings};

/// Errors cross the IPC boundary as plain messages.
type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
pub fn list(state: State<'_, AppState>) -> CmdResult<Vec<DownloadView>> {
    state.manager.list().map_err(err)
}

#[tauri::command]
pub async fn add(
    state: State<'_, AppState>,
    url: String,
    dir: Option<PathBuf>,
    file_name: Option<String>,
    start: bool,
) -> CmdResult<i64> {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http and https links are supported".into());
    }
    let dir = match dir {
        Some(d) => d,
        None => Settings::load(state.manager.engine().db()).download_dir,
    };
    let opts = AddOptions {
        dir,
        file_name: file_name.filter(|n| !n.trim().is_empty()),
        ..Default::default()
    };
    state.manager.add(url, &opts, start).await.map_err(err)
}

#[tauri::command]
pub fn start(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    state.manager.start(id).map_err(err)
}

#[tauri::command]
pub async fn pause(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    state.manager.pause(id).await.map_err(err)
}

#[tauri::command]
pub async fn remove(state: State<'_, AppState>, id: i64, delete_file: bool) -> CmdResult<()> {
    state.manager.remove(id, delete_file).await.map_err(err)
}

#[tauri::command]
pub async fn refresh_url(state: State<'_, AppState>, id: i64, url: String) -> CmdResult<()> {
    state
        .manager
        .refresh_url(id, url.trim())
        .await
        .map_err(err)?;
    state.manager.start(id).map_err(err)
}

#[tauri::command]
pub async fn pause_all(state: State<'_, AppState>) -> CmdResult<()> {
    state.manager.pause_all().await.map_err(err)
}

#[tauri::command]
pub fn resume_all(state: State<'_, AppState>) -> CmdResult<()> {
    state.manager.resume_all().map_err(err)
}

/// Opens a completed download with its default app (only files we own).
#[tauri::command]
pub fn open_file(app: tauri::AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    let d = state.manager.get(id).map_err(err)?;
    app.opener()
        .open_path(d.file_path.to_string_lossy(), None::<&str>)
        .map_err(err)
}

#[tauri::command]
pub fn show_in_folder(app: tauri::AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    let d = state.manager.get(id).map_err(err)?;
    let target = if d.file_path.exists() {
        d.file_path
    } else {
        d.file_path.parent().map(PathBuf::from).unwrap_or_default()
    };
    app.opener().reveal_item_in_dir(target).map_err(err)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    Settings::load(state.manager.engine().db())
}

#[tauri::command]
pub fn set_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> CmdResult<Settings> {
    let s = settings.sanitized();
    s.save(state.manager.engine().db()).map_err(err)?;
    state.manager.engine().set_connections(s.connections);
    crate::tray::set_language(&app, crate::tray::language(&s));
    Ok(s)
}

#[tauri::command]
pub fn default_download_dir() -> PathBuf {
    crate::settings::default_download_dir()
}
