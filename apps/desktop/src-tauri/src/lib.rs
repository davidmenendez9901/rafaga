//! Ráfaga desktop app: a Tauri shell around `rafaga_core::Manager`.

mod about;
mod commands;
mod datasaver;
mod ipc;
mod limits;
mod links;
mod login_item;
mod native_host;
mod notify;
mod opened;
mod platform;
mod power;
mod safari;
mod scheduler;
mod settings;
mod torrents;
mod tray;
mod updater;

use std::sync::Arc;

use rafaga_core::db::Db;
use rafaga_core::storage::FsBackend;
use rafaga_core::{Engine, EngineConfig, Event, Manager};
use tauri::{Emitter, Manager as _, RunEvent, WindowEvent};

pub use settings::Settings;

/// Name of the webview event that carries every core [`Event`].
pub const EVENT: &str = "rafaga://event";

/// A browser extension handed over a download (payload: its id).
pub const CAPTURED_EVENT: &str = "rafaga://captured";

/// Links handed to the app by the system; the UI offers to add them.
pub const ADD_URLS_EVENT: &str = "rafaga://add-urls";

pub struct AppState {
    pub manager: Arc<Manager>,
    #[cfg(feature = "torrent")]
    pub torrents: Arc<torrents::Torrents>,
    _log_guard: Option<rafaga_core::logging::WorkerGuard>,
}

/// Removes what the app wrote to this user's registry (browser hosts, open
/// at login, magnet and .torrent). Downloads and settings are kept.
#[cfg(windows)]
pub fn unregister() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    rafaga_winsys::assoc::unregister(&exe);
    rafaga_winsys::login::unregister(&exe);
    if let Some(data) = dirs::data_dir() {
        rafaga_ipc::host_manifest::unregister_windows(
            &exe.with_file_name("rafaga-host.exe"),
            &data.join(rafaga_ipc::APP_ID).join("native-host"),
        );
    }
}

pub fn run() {
    limits::raise_open_files();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            // Windows: a magnet or .torrent opened while we run starts a
            // second copy, which hands its command line to us and exits.
            opened::deliver(
                app,
                opened::Opened::from_args(args.get(1..).unwrap_or_default()),
            );
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    #[cfg(feature = "self-update")]
    let builder = builder.plugin(updater::plugin());
    let app = builder
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let log_guard = rafaga_core::logging::init(&data_dir.join("logs"), "info").ok();
            let db = Arc::new(Db::open(&data_dir.join("rafaga.db"))?);
            let settings = Settings::load(&db);
            let engine = Engine::with_config(
                db,
                Arc::new(FsBackend),
                EngineConfig {
                    connections: settings.connections,
                    ..Default::default()
                },
            )?;
            // Manager::new needs a Tokio context: use Tauri's runtime.
            let manager = tauri::async_runtime::block_on(async { Manager::new(engine) })?;
            manager.set_max_concurrent(settings.max_concurrent);
            manager
                .engine()
                .set_global_limit(settings.speed_limit_kib * 1024);
            datasaver::apply(&manager, &settings.data_saver);
            #[cfg(feature = "torrent")]
            let torrents = {
                let t = torrents::Torrents::install(&manager, &data_dir);
                t.apply(&settings.seeding);
                // Needs Tauri's runtime: started from within it.
                tauri::async_runtime::block_on(async { t.resume_seeding(&manager) });
                t
            };
            forward_events(app.handle().clone(), manager.clone());
            app.manage(power::Pending::default());
            app.manage(AppState {
                manager: manager.clone(),
                #[cfg(feature = "torrent")]
                torrents,
                _log_guard: log_guard,
            });
            scheduler::start(app.handle().clone());
            updater::start(app.handle().clone());
            let lang = tray::language(&settings);
            tray::create(app.handle(), lang)?;
            notify::register_actions(app.handle(), lang);
            {
                use tauri_plugin_notification::NotificationExt;
                let handle = app.handle().clone();
                app.notification()
                    .on_action(move |p| notify::on_action(&handle, p))?;
            }
            tray::set_errors(app.handle(), failed_count(&manager));
            start_ipc(app.handle().clone(), manager);
            // Windows: what we were started with (a magnet or .torrent
            // opened while the app was closed).
            #[cfg(windows)]
            {
                let args: Vec<String> = std::env::args().skip(1).collect();
                opened::deliver(app.handle(), opened::Opened::from_args(&args));
            }
            // Windows, installed builds: offer ourselves for magnet links and
            // .torrent files (never replacing the user's handler).
            #[cfg(windows)]
            if native_host::bundled_host().is_some() {
                match std::env::current_exe().and_then(|exe| rafaga_winsys::assoc::register(&exe)) {
                    Ok(n) if n > 0 => {
                        tracing::info!(values = n, "registered magnet/.torrent handler")
                    }
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!(error = %e, "could not register magnet/.torrent handler")
                    }
                }
            }
            #[cfg(windows)]
            if let Some(host) = native_host::bundled_host() {
                match rafaga_ipc::host_manifest::register_windows(
                    &host,
                    &data_dir.join("native-host"),
                ) {
                    Ok(keys) => {
                        for k in keys {
                            tracing::info!(key = %k, "registered native messaging host");
                        }
                    }
                    Err(e) => tracing::warn!(error = %e, "could not register native host"),
                }
            }
            match (native_host::bundled_host(), dirs::home_dir()) {
                (Some(host), Some(home)) => {
                    for f in native_host::register(&home, &host) {
                        tracing::info!(file = %f.display(), "registered native messaging host");
                    }
                }
                _ => {
                    tracing::info!("rafaga-host not bundled (dev build?): browsers not registered")
                }
            }
            Ok(())
        })
        // Closing the window keeps downloads running in the menu bar.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                #[cfg(not(target_os = "macos"))]
                notify::still_running(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list,
            commands::add,
            commands::start,
            commands::pause,
            commands::remove,
            commands::refresh_url,
            commands::pause_all,
            commands::resume_all,
            commands::set_priority,
            commands::get_usage,
            commands::check_update,
            commands::install_update,
            commands::probe_link,
            commands::set_download_limit,
            commands::cancel_power_action,
            commands::open_automation_settings,
            commands::reorder,
            commands::open_file,
            commands::restart,
            commands::show_in_folder,
            commands::get_settings,
            commands::set_settings,
            commands::default_download_dir,
            commands::get_login_item,
            commands::clipboard_url,
            commands::parse_links,
            commands::set_login_item,
            commands::open_login_items_settings,
            commands::safari_info,
            commands::open_safari_settings,
            commands::set_safari_onboarded,
            commands::torrent_support,
            commands::take_pending_torrents,
            commands::stop_seeding,
            commands::inspect_torrent,
            commands::add_torrent,
            commands::torrent_files,
            commands::set_torrent_files,
            commands::set_torrent_in_order,
            commands::open_torrent_file,
            about::open_about,
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Ráfaga app");

    app.run(|handle, event| match event {
        RunEvent::Exit => {
            // Save progress of running downloads before the process ends.
            let state = handle.state::<AppState>();
            let manager = state.manager.clone();
            tauri::async_runtime::block_on(manager.shutdown());
            #[cfg(feature = "torrent")]
            tauri::async_runtime::block_on(state.torrents.shutdown());
            #[cfg(unix)]
            for p in [rafaga_ipc::default_socket_path(), group_socket()]
                .into_iter()
                .flatten()
            {
                let _ = std::fs::remove_file(p);
            }
            // The host then knows the app is closed and starts it.
            #[cfg(windows)]
            if let Some(f) = rafaga_ipc::pipe_file() {
                let _ = std::fs::remove_file(f);
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => tray::show_main(handle),
        // Links dropped on the Dock icon or opened with Ráfaga (.webloc).
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => opened::deliver(handle, opened::Opened::from_urls(&urls)),
        _ => {}
    });
}

/// Listens for links from `rafaga-host` and the CLI, and (signed release
/// builds on macOS) from the Safari extension through the App Group socket.
fn start_ipc(app: tauri::AppHandle, manager: Arc<Manager>) {
    #[cfg(unix)]
    {
        let mut paths = Vec::new();
        match rafaga_ipc::default_socket_path() {
            Some(p) => paths.push(p),
            None => tracing::warn!("no data directory: IPC endpoint disabled"),
        }
        if let Some(p) = group_socket() {
            paths.push(p);
        }
        for path in paths {
            if !rafaga_ipc::socket_path_fits(&path) {
                tracing::warn!(path = %path.display(), "IPC socket path too long; endpoint disabled");
                continue;
            }
            let app = app.clone();
            let manager = manager.clone();
            tauri::async_runtime::spawn(async move {
                let listener = match ipc::bind(&path) {
                    Ok(l) => l,
                    Err(e) => {
                        tracing::warn!(error = %e, path = %path.display(), "IPC endpoint disabled");
                        return;
                    }
                };
                tracing::info!(path = %path.display(), "IPC endpoint listening");
                ipc::serve(listener, move |cmd| {
                    handle_ipc(app.clone(), manager.clone(), cmd)
                })
                .await;
            });
        }
    }
    #[cfg(windows)]
    {
        let Some(file) = rafaga_ipc::pipe_file() else {
            tracing::warn!("no data directory: IPC endpoint disabled");
            return;
        };
        // A fresh random name each launch, published in the profile only
        // once the pipe exists (see rafaga_ipc::PIPE_FILE). Created inside
        // the runtime: Tokio pipes register with its reactor.
        tauri::async_runtime::spawn(async move {
            let endpoint = rafaga_ipc::new_pipe_endpoint();
            let name = endpoint.path.to_string_lossy().into_owned();
            let Some(key) = endpoint.key else { return };
            let first = match ipc::bind_pipe(&name) {
                Ok(p) => p,
                Err(e) => {
                    tracing::warn!(error = %e, "IPC endpoint disabled");
                    return;
                }
            };
            if let Err(e) = rafaga_ipc::write_pipe_file(&file, &endpoint) {
                tracing::warn!(error = %e, "could not publish the IPC pipe; endpoint disabled");
                return;
            }
            tracing::info!("IPC endpoint listening");
            if let Err(e) = ipc::serve_pipe(&name, key, first, move |cmd| {
                handle_ipc(app.clone(), manager.clone(), cmd)
            })
            .await
            {
                tracing::warn!(error = %e, "IPC endpoint stopped");
            }
        });
    }
}

/// The Safari extension's socket. Only signed release builds carry the App
/// Group entitlement; an unsigned dev build touching another group
/// container would make macOS ask the user, so it is skipped there unless
/// `RAFAGA_IPC_GROUP_SOCKET` is set.
#[cfg(unix)]
fn group_socket() -> Option<std::path::PathBuf> {
    let forced = std::env::var_os("RAFAGA_IPC_GROUP_SOCKET").is_some();
    if cfg!(all(target_os = "macos", not(debug_assertions))) || forced {
        rafaga_ipc::group_socket_path()
    } else {
        None
    }
}

#[cfg(any(unix, windows))]
async fn handle_ipc(
    app: tauri::AppHandle,
    manager: Arc<Manager>,
    cmd: rafaga_ipc::Command,
) -> rafaga_ipc::Response {
    use rafaga_ipc::{Command, Response};
    match cmd {
        Command::Ping => Response {
            version: Some(rafaga_core::VERSION.to_owned()),
            ..Response::ok()
        },
        Command::Show => {
            tray::show_main(&app);
            Response::ok()
        }
        Command::Add {
            url,
            file_name,
            referer,
            user_agent,
            cookies,
        } => {
            // A magnet from the browser: the user picks files in the app.
            if let Some(t @ torrents::TorrentSource::Magnet { .. }) =
                torrents::TorrentSource::detect(&url)
            {
                torrents::offer(&app, t);
                return Response::ok();
            }
            if rafaga_telegram::parse_link(&url).is_some() {
                return Response::error(commands::TELEGRAM_NOT_YET);
            }
            let url = match ipc::validate_add(&url) {
                Ok(u) => u,
                Err(e) => return Response::error(e),
            };
            let settings = Settings::load(manager.engine().db());
            let opts = rafaga_core::AddOptions {
                category_dirs: settings.category_dirs(),
                dir: settings.download_dir,
                file_name: file_name.and_then(|n| crate::links::clean_name(&n)),
                request: rafaga_core::db::RequestOptions {
                    referer,
                    user_agent,
                    cookies,
                },
                ..Default::default()
            };
            match manager.add(&url, &opts, true).await {
                Ok(id) => {
                    // §6b "Extension captured a download" (in-app only).
                    let _ = app.emit(CAPTURED_EVENT, id);
                    Response {
                        id: Some(id),
                        ..Response::ok()
                    }
                }
                Err(e) => Response::error(e.to_string()),
            }
        }
    }
}

fn failed_count(manager: &Manager) -> usize {
    manager
        .engine()
        .db()
        .list()
        .map(|l| {
            l.iter()
                .filter(|d| d.status == rafaga_core::db::Status::Failed)
                .count()
        })
        .unwrap_or(0)
}

/// Sends core events to the webview and reacts to the ones the platform
/// cares about (notifications, sleep prevention, quarantine).
fn forward_events(app: tauri::AppHandle, manager: Arc<Manager>) {
    let mut rx = manager.subscribe();
    tauri::async_runtime::spawn(async move {
        let mut awake = platform::SleepGuard::default();
        let mut notifier = notify::Notifier::new(app.clone(), manager.clone());
        let mut slow = datasaver::SlowDetector::default();
        loop {
            let deadline = notifier.deadline();
            let received = tokio::select! {
                r = rx.recv() => r,
                _ = async {
                    match deadline {
                        Some(d) => tokio::time::sleep_until(d).await,
                        None => std::future::pending().await,
                    }
                } => {
                    notifier.flush();
                    continue;
                }
            };
            let ev = match received {
                Ok(ev) => ev,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::debug!(n, "UI event receiver lagged");
                    continue;
                }
                Err(_) => break,
            };
            let _ = app.emit(EVENT, &ev);
            match &ev {
                Event::Progress { id, speed, .. } => slow.progress(*id, *speed),
                Event::StatusChanged { id, status }
                    if *status != rafaga_core::db::Status::Downloading =>
                {
                    slow.stopped(*id)
                }
                _ => {}
            }
            if matches!(ev, Event::Progress { .. }) {
                let prefs = Settings::load(manager.engine().db()).data_saver;
                if prefs.enabled
                    && prefs.single_on_slow
                    && let Some(low) = slow.evaluate(std::time::Instant::now())
                {
                    manager.set_low_bandwidth(low);
                }
            }
            match &ev {
                Event::StatusChanged { .. } => {
                    let active = manager
                        .engine()
                        .db()
                        .list()
                        .map(|l| {
                            l.iter()
                                .any(|d| d.status == rafaga_core::db::Status::Downloading)
                        })
                        .unwrap_or(false);
                    awake.set(active);
                    tray::set_errors(&app, failed_count(&manager));
                }
                Event::Removed { .. } => tray::set_errors(&app, failed_count(&manager)),
                Event::Completed { file_path, .. } => {
                    platform::mark_quarantined(file_path);
                }
                Event::QueueFinished { .. } => {
                    let action = Settings::load(manager.engine().db()).on_queue_finish;
                    power::schedule(&app, action);
                }
                _ => {}
            }
            notifier.handle(&ev);
        }
    });
}
