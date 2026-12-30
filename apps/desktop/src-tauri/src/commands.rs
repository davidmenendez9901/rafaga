//! Commands the webview calls with `invoke`.

use std::path::PathBuf;

use rafaga_core::{AddOptions, DownloadView, Manager};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::torrents::{TorrentFiles, TorrentPreview, TorrentSource};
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

/// Until Telegram support lands (plan Sprint 14).
pub const TELEGRAM_NOT_YET: &str = "Telegram links are not supported in this version yet";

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
    // Over HTTP it would save Telegram's web page, not the file.
    if rafaga_telegram::parse_link(url).is_some() {
        return Err(TELEGRAM_NOT_YET.into());
    }
    let settings = Settings::load(state.manager.engine().db());
    // A folder picked in the dialog wins over sorting by type.
    let (dir, category_dirs) = match dir {
        Some(d) if d != settings.download_dir => (d, Vec::new()),
        _ => (settings.download_dir.clone(), settings.category_dirs()),
    };
    let opts = AddOptions {
        dir,
        file_name: file_name.filter(|n| !n.trim().is_empty()),
        category_dirs,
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

/// Opens a download's file with its default app (only files we own).
pub(crate) fn open_download(app: &tauri::AppHandle, manager: &Manager, id: i64) -> CmdResult<()> {
    let d = manager.get(id).map_err(err)?;
    app.opener()
        .open_path(d.file_path.to_string_lossy(), None::<&str>)
        .map_err(err)
}

/// Shows a download's file (or its folder) in Finder.
pub(crate) fn reveal_download(app: &tauri::AppHandle, manager: &Manager, id: i64) -> CmdResult<()> {
    let d = manager.get(id).map_err(err)?;
    let target = if d.file_path.exists() {
        d.file_path
    } else {
        d.file_path.parent().map(PathBuf::from).unwrap_or_default()
    };
    app.opener().reveal_item_in_dir(target).map_err(err)
}

#[tauri::command]
pub fn open_file(app: tauri::AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    open_download(&app, &state.manager, id)
}

#[tauri::command]
pub fn show_in_folder(app: tauri::AppHandle, state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    reveal_download(&app, &state.manager, id)
}

#[tauri::command]
pub fn set_priority(
    state: State<'_, AppState>,
    id: i64,
    priority: rafaga_core::Priority,
) -> CmdResult<()> {
    state.manager.set_priority(id, priority).map_err(err)
}

/// Looks for a new version now (Settings → Check for updates).
#[tauri::command]
pub async fn check_update(app: tauri::AppHandle) -> CmdResult<Option<crate::updater::UpdateInfo>> {
    crate::updater::check(&app).await
}

/// Installs the update found by the last check and restarts.
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> CmdResult<()> {
    crate::updater::install(&app).await
}

/// Data used today and this month, and the caps.
#[tauri::command]
pub fn get_usage(state: State<'_, AppState>) -> rafaga_core::datasaver::UsageView {
    state.manager.engine().usage().view()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkInfo {
    pub size: Option<u64>,
    pub file_name: String,
}

/// Size and name of a link before adding it (data saver warning).
#[tauri::command]
pub async fn probe_link(state: State<'_, AppState>, url: String) -> CmdResult<LinkInfo> {
    let info = state
        .manager
        .engine()
        .probe(url.trim(), &Default::default())
        .await
        .map_err(err)?;
    Ok(LinkInfo {
        size: info.total_size,
        file_name: info.file_name,
    })
}

/// Cancels the "sleep / shut down when the queue finishes" countdown.
#[tauri::command]
pub fn cancel_power_action(app: tauri::AppHandle) -> bool {
    crate::power::cancel(&app)
}

/// Opens System Settings → Privacy & Security → Automation.
#[tauri::command]
pub fn open_automation_settings(app: tauri::AppHandle) -> CmdResult<()> {
    app.opener()
        .open_url(crate::power::AUTOMATION_SETTINGS_URL, None::<&str>)
        .map_err(err)
}

/// A download's own speed limit in KiB/s (0 = none); applies at once.
#[tauri::command]
pub fn set_download_limit(state: State<'_, AppState>, id: i64, kib: u64) -> CmdResult<()> {
    let kib = kib.min(crate::settings::MAX_LIMIT_KIB);
    state
        .manager
        .engine()
        .set_download_limit(id, kib * 1024)
        .map_err(err)
}

/// Drag-to-reorder: `ids` go first, in this order.
#[tauri::command]
pub fn reorder(state: State<'_, AppState>, ids: Vec<i64>) -> CmdResult<()> {
    state.manager.reorder(&ids).map_err(err)
}

/// Throws away the partial file and downloads the server's current file.
#[tauri::command]
pub async fn restart(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    state.manager.restart(id).await.map_err(err)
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
    state.manager.set_max_concurrent(s.max_concurrent);
    crate::datasaver::apply(&state.manager, &s.data_saver);
    #[cfg(feature = "torrent")]
    state.torrents.apply(&s.seeding);
    state
        .manager
        .engine()
        .set_global_limit(s.speed_limit_kib * 1024);
    let lang = crate::tray::language(&s);
    crate::tray::set_language(&app, lang);
    crate::notify::register_actions(&app, lang);
    Ok(s)
}

#[tauri::command]
pub fn default_download_dir() -> PathBuf {
    crate::settings::default_download_dir()
}

#[tauri::command]
pub fn get_login_item() -> crate::login_item::LoginItem {
    crate::login_item::get()
}

#[tauri::command]
pub fn set_login_item(enabled: bool) -> CmdResult<crate::login_item::LoginItem> {
    crate::login_item::set(enabled)
}

#[tauri::command]
pub fn safari_info(state: State<'_, AppState>) -> crate::safari::SafariInfo {
    crate::safari::SafariInfo {
        available: crate::safari::embedded(),
        onboarded: Settings::load(state.manager.engine().db()).safari_onboarded,
    }
}

/// Opens Ráfaga's page in Safari › Settings › Extensions and remembers that
/// the user saw the onboarding.
#[tauri::command]
pub fn open_safari_settings(state: State<'_, AppState>) -> CmdResult<()> {
    crate::safari::open_settings();
    set_safari_onboarded(state)
}

#[tauri::command]
pub fn set_safari_onboarded(state: State<'_, AppState>) -> CmdResult<()> {
    let db = state.manager.engine().db();
    let mut s = Settings::load(db);
    s.safari_onboarded = true;
    s.save(db).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_login_items_settings() {
    crate::login_item::open_settings();
}

/// The clipboard's text when it is exactly one http(s) link.
#[tauri::command]
pub fn clipboard_url(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard()
        .read_text()
        .ok()
        .and_then(|t| crate::links::extract_url(&t))
}

/// Links from dropped text (`text/uri-list` or plain text).
#[tauri::command]
pub fn parse_links(text: String) -> Vec<String> {
    let list = crate::links::from_uri_list(&text);
    if list.is_empty() {
        crate::links::extract_url(&text).into_iter().collect()
    } else {
        list
    }
}

/// Torrents opened with the app that the add dialog has not shown yet.
#[tauri::command]
pub fn take_pending_torrents() -> Vec<TorrentSource> {
    crate::torrents::take_pending()
}

/// Stops sharing a completed torrent; it will not seed again.
#[tauri::command]
pub fn stop_seeding(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    #[cfg(feature = "torrent")]
    return state.torrents.stop_seeding(&state.manager, id);
    #[cfg(not(feature = "torrent"))]
    {
        let _ = (state, id);
        Err(err(rafaga_core::Error::NoTorrentSupport))
    }
}

/// Whether this build includes torrents (magnets, .torrent files).
#[tauri::command]
pub fn torrent_support() -> bool {
    cfg!(feature = "torrent")
}

/// File list of a magnet (asks peers; can take a while) or a .torrent file.
#[tauri::command]
pub async fn inspect_torrent(
    state: State<'_, AppState>,
    source: TorrentSource,
) -> CmdResult<TorrentPreview> {
    #[cfg(feature = "torrent")]
    return state.torrents.inspect(&source).await;
    #[cfg(not(feature = "torrent"))]
    {
        let _ = (state, source);
        Err(err(rafaga_core::Error::NoTorrentSupport))
    }
}

/// Adds a torrent to the queue with the selected files (`None` = all).
#[tauri::command]
pub fn add_torrent(
    state: State<'_, AppState>,
    source: TorrentSource,
    dir: Option<PathBuf>,
    only_files: Option<Vec<usize>>,
    start: bool,
) -> CmdResult<i64> {
    #[cfg(feature = "torrent")]
    {
        let dir = dir.unwrap_or_else(|| Settings::load(state.manager.engine().db()).download_dir);
        let t = state.torrents.new_torrent(&source, &dir, only_files)?;
        state.manager.add_torrent(&t, start).map_err(err)
    }
    #[cfg(not(feature = "torrent"))]
    {
        let _ = (state, source, dir, only_files, start);
        Err(err(rafaga_core::Error::NoTorrentSupport))
    }
}

/// A torrent's files, their progress and whether each is downloaded.
#[tauri::command]
pub fn torrent_files(state: State<'_, AppState>, id: i64) -> CmdResult<TorrentFiles> {
    #[cfg(feature = "torrent")]
    return state.torrents.files(&state.manager, id);
    #[cfg(not(feature = "torrent"))]
    {
        let _ = (state, id);
        Err(err(rafaga_core::Error::NoTorrentSupport))
    }
}

/// Downloads only these files of a torrent from now on (skipped ones move
/// out of the download folder, keeping what was downloaded).
#[tauri::command]
pub async fn set_torrent_files(
    state: State<'_, AppState>,
    id: i64,
    only_files: Vec<usize>,
) -> CmdResult<()> {
    #[cfg(feature = "torrent")]
    return state.torrents.select(&state.manager, id, only_files).await;
    #[cfg(not(feature = "torrent"))]
    {
        let _ = (state, id, only_files);
        Err(err(rafaga_core::Error::NoTorrentSupport))
    }
}

/// Downloads a torrent's files one after another, or all at once.
#[tauri::command]
pub fn set_torrent_in_order(state: State<'_, AppState>, id: i64, on: bool) -> CmdResult<()> {
    #[cfg(feature = "torrent")]
    return state.torrents.set_in_order(&state.manager, id, on);
    #[cfg(not(feature = "torrent"))]
    {
        let _ = (state, id, on);
        Err(err(rafaga_core::Error::NoTorrentSupport))
    }
}

/// Opens one downloaded file of a torrent, or shows it in its folder.
#[tauri::command]
pub fn open_torrent_file(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: i64,
    index: usize,
    reveal: bool,
) -> CmdResult<()> {
    #[cfg(feature = "torrent")]
    {
        let path = state.torrents.file_path(&state.manager, id, index)?;
        if !path.exists() {
            return Err("the file is not there".into());
        }
        // The whole torrent is marked when it completes; this file can be
        // opened before that.
        #[cfg(windows)]
        if state
            .manager
            .get(id)
            .is_ok_and(|d| d.status != rafaga_core::db::Status::Completed)
            && !rafaga_winsys::motw::is_marked(&path)
        {
            crate::platform::mark_quarantined(&path);
        }
        if reveal {
            app.opener().reveal_item_in_dir(path).map_err(err)
        } else {
            app.opener()
                .open_path(path.to_string_lossy(), None::<&str>)
                .map_err(err)
        }
    }
    #[cfg(not(feature = "torrent"))]
    {
        let _ = (app, state, id, index, reveal);
        Err(err(rafaga_core::Error::NoTorrentSupport))
    }
}
