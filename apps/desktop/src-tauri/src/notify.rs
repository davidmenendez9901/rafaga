//! Native notifications (plan.md §6b): per-event switches, quiet hours,
//! grouping of completions and action buttons.

use std::sync::Arc;
use std::time::Duration;

use rafaga_core::{Event, FailureKind, Manager};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager as _};
use tauri_plugin_notification::{Action, ActionPerformed, ActionType, NotificationExt};

use crate::settings::{NotifyPrefs, parse_hhmm};
use crate::{AppState, Settings};

/// Completions closer together than this become one summary notification.
pub const GROUP_WINDOW: Duration = Duration::from_secs(4);

/// Webview event asking the UI to select a download (and maybe open a dialog).
pub const FOCUS_EVENT: &str = "rafaga://focus";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Completed,
    Failed(FailureKind),
    Network,
    QueueFinished,
    DataCap,
    #[cfg_attr(not(feature = "self-update"), allow(dead_code))]
    Update,
}

impl Kind {
    pub fn of(ev: &Event) -> Option<Self> {
        match ev {
            Event::Completed { .. } => Some(Kind::Completed),
            Event::Failed { kind, .. } => Some(Kind::Failed(*kind)),
            Event::WaitingForNetwork { .. } | Event::NetworkRestored { .. } => Some(Kind::Network),
            Event::QueueFinished { .. } => Some(Kind::QueueFinished),
            Event::DataCapReached => Some(Kind::DataCap),
            _ => None,
        }
    }

    fn enabled(self, p: &NotifyPrefs) -> bool {
        match self {
            Kind::Completed => p.completed,
            Kind::Network => p.network,
            Kind::QueueFinished => p.queue_finished,
            Kind::DataCap => p.data_cap,
            Kind::Update => p.update,
            Kind::Failed(FailureKind::Generic | FailureKind::Protected) => p.failed,
            Kind::Failed(FailureKind::LinkExpired) => p.link_expired,
            Kind::Failed(FailureKind::FileChanged) => p.file_changed,
            Kind::Failed(FailureKind::ChecksumMismatch) => p.checksum_mismatch,
            Kind::Failed(FailureKind::LowDiskSpace) => p.low_disk_space,
        }
    }

    fn action_type(self) -> Option<&'static str> {
        match self {
            Kind::Completed => Some("completed"),
            Kind::Failed(FailureKind::Generic | FailureKind::ChecksumMismatch) => Some("failed"),
            Kind::Failed(FailureKind::LinkExpired) => Some("linkExpired"),
            Kind::Failed(FailureKind::FileChanged) => Some("fileChanged"),
            Kind::Failed(FailureKind::LowDiskSpace) => Some("lowDisk"),
            Kind::Failed(FailureKind::Protected) => None,
            Kind::Network => None,
            Kind::QueueFinished => Some("queueFinished"),
            Kind::DataCap | Kind::Update => None,
        }
    }
}

/// True when `now` (minutes since midnight) is inside [start, end), which
/// may wrap past midnight.
pub fn in_quiet_hours(start: u32, end: u32, now: u32) -> bool {
    match start.cmp(&end) {
        std::cmp::Ordering::Less => (start..end).contains(&now),
        std::cmp::Ordering::Greater => now >= start || now < end,
        std::cmp::Ordering::Equal => false,
    }
}

/// Whether a native notification should be shown.
pub fn should_notify(s: &Settings, kind: Kind, now_minutes: u32, app_focused: bool) -> bool {
    let p = &s.notify;
    if !s.notifications || !kind.enabled(p) {
        return false;
    }
    if p.only_in_background && app_focused {
        return false;
    }
    if p.quiet_hours
        && let (Some(a), Some(b)) = (parse_hhmm(&p.quiet_start), parse_hhmm(&p.quiet_end))
        && in_quiet_hours(a, b, now_minutes)
    {
        return false;
    }
    true
}

#[cfg_attr(not(feature = "self-update"), allow(dead_code))]
struct Texts {
    completed: &'static str,
    completed_many: &'static str,
    failed: &'static str,
    link_expired: &'static str,
    file_changed: &'static str,
    checksum: &'static str,
    low_disk: &'static str,
    protected: &'static str,
    waiting: &'static str,
    restored: &'static str,
    queue_finished: &'static str,
    queue_summary: fn(u32, u32) -> String,
    open_folder: &'static str,
    data_cap: &'static str,
    update: &'static str,
    update_body: &'static str,
    data_cap_body: &'static str,
    open: &'static str,
    show: &'static str,
    retry: &'static str,
    details: &'static str,
    new_link: &'static str,
    restart: &'static str,
    delete: &'static str,
}

fn texts(lang: &str) -> Texts {
    if lang == "es" {
        Texts {
            completed: "Descarga completada",
            completed_many: "descargas completadas",
            failed: "La descarga falló",
            link_expired: "El enlace caducó: pega uno nuevo",
            file_changed: "El archivo cambió en el servidor",
            checksum: "La suma de verificación no coincide",
            low_disk: "Poco espacio en disco",
            protected: "Archivo protegido: no se puede guardar",
            waiting: "Esperando a la red…",
            restored: "Red restablecida",
            queue_finished: "Cola terminada",
            queue_summary: |c, f| match f {
                0 => format!("{c} completadas"),
                f => format!("{c} completadas, {f} con error"),
            },
            open_folder: "Abrir carpeta",
            data_cap: "Tope de datos alcanzado",
            update: "Actualización de Ráfaga disponible",
            update_body: "Versión {v}. Ábrela desde la ventana de Ráfaga.",
            data_cap_body: "Las descargas esperan en la cola hasta mañana (o el mes próximo).",
            open: "Abrir",
            show: "Mostrar en carpeta",
            retry: "Reintentar",
            details: "Detalles",
            new_link: "Pegar enlace nuevo",
            restart: "Empezar de nuevo",
            delete: "Borrar",
        }
    } else {
        Texts {
            completed: "Download completed",
            completed_many: "downloads completed",
            failed: "Download failed",
            link_expired: "Link expired: paste a new link",
            file_changed: "File changed on the server",
            checksum: "Checksum mismatch",
            low_disk: "Low disk space",
            protected: "Protected file: it cannot be saved",
            waiting: "Waiting for network…",
            restored: "Network restored",
            queue_finished: "Queue finished",
            queue_summary: |c, f| match f {
                0 => format!("{c} completed"),
                f => format!("{c} completed, {f} failed"),
            },
            open_folder: "Open folder",
            data_cap: "Data cap reached",
            update: "Ráfaga update available",
            update_body: "Version {v}. Install it from the Ráfaga window.",
            data_cap_body: "Downloads wait in the queue until tomorrow (or next month).",
            open: "Open",
            show: "Show in folder",
            retry: "Retry",
            details: "Details",
            new_link: "Paste new link",
            restart: "Start over",
            delete: "Delete",
        }
    }
}

/// §6b "App update available" (respects the switches and quiet hours).
#[cfg(feature = "self-update")]
pub fn update_available(app: &AppHandle, version: &str) {
    let manager = app.state::<AppState>().manager.clone();
    let settings = Settings::load(manager.engine().db());
    let now = jiff::ZonedDateTime::now();
    let minutes = u32::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
    if !should_notify(&settings, Kind::Update, minutes, false) {
        return;
    }
    let t = texts(crate::tray::language(&settings));
    if let Err(e) = app
        .notification()
        .builder()
        .title(t.update)
        .body(t.update_body.replace("{v}", version))
        .show()
    {
        tracing::debug!(error = %e, "notification not shown");
    }
}

/// Set once the "still running" notice was shown. Its own key, not part of
/// [`Settings`]: the UI saves those whole and could write back an old copy.
#[cfg(not(target_os = "macos"))]
const STILL_RUNNING_KEY: &str = "desktop.still_running_shown";

/// Whether closing the window should explain that the app stays open.
#[cfg(not(target_os = "macos"))]
fn still_running_due(db: &rafaga_core::db::Db, s: &Settings) -> bool {
    s.notifications && matches!(db.get_setting(STILL_RUNNING_KEY), Ok(None))
}

/// The first time the window is closed: says that the app keeps running in
/// the notification area and how to quit. Not on macOS, where an app staying
/// open without windows is the norm. Quiet hours do not apply: it answers
/// something the user has just done.
#[cfg(not(target_os = "macos"))]
pub fn still_running(app: &AppHandle) {
    let state = app.state::<AppState>();
    let db = state.manager.engine().db();
    let settings = Settings::load(db);
    if !still_running_due(db, &settings) {
        return;
    }
    let (title, body) = still_running_texts(crate::tray::language(&settings));
    match app.notification().builder().title(title).body(body).show() {
        Ok(()) => {
            if let Err(e) = db.set_setting(STILL_RUNNING_KEY, "1") {
                tracing::warn!(error = %e, "could not remember the still-running notice");
            }
        }
        Err(e) => tracing::debug!(error = %e, "notification not shown"),
    }
}

/// The quit entry is named as in the tray menu (`tray::labels`).
#[cfg(not(target_os = "macos"))]
fn still_running_texts(lang: &str) -> (&'static str, &'static str) {
    if lang == "es" {
        (
            "Ráfaga sigue abierta",
            "Las descargas continúan. Para cerrarla del todo, haz clic en su icono junto al reloj y elige «Salir de Ráfaga».",
        )
    } else {
        (
            "Ráfaga is still running",
            "Downloads continue. To close it completely, click its icon next to the clock and choose “Quit Ráfaga”.",
        )
    }
}

/// Registers the notification buttons in the app language.
pub fn register_actions(app: &AppHandle, lang: &str) {
    let t = texts(lang);
    let a = |id: &str, title: &str| Action::builder(id, title).build();
    let types = vec![
        ActionType::builder("completed")
            .actions(vec![a("open", t.open), a("show", t.show)])
            .build(),
        ActionType::builder("failed")
            .actions(vec![a("retry", t.retry), a("details", t.details)])
            .build(),
        ActionType::builder("linkExpired")
            .actions(vec![a("newLink", t.new_link)])
            .build(),
        ActionType::builder("fileChanged")
            .actions(vec![a("restart", t.restart), a("delete", t.delete)])
            .build(),
        ActionType::builder("queueFinished")
            .actions(vec![a("openFolder", t.open_folder)])
            .build(),
        ActionType::builder("lowDisk")
            .actions(vec![a("show", t.show)])
            .build(),
    ];
    if let Err(e) = app.notification().register_action_types(types) {
        tracing::warn!(error = %e, "could not register notification actions");
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Focus {
    id: i64,
    action: String,
}

/// Handles a click on a notification or one of its buttons.
pub fn on_action(app: &AppHandle, performed: &ActionPerformed) {
    let id = performed
        .notification()
        .map(|n| i64::from(n.id()))
        .unwrap_or(0);
    let manager = app.state::<AppState>().manager.clone();
    match performed.action_id() {
        "open" if id > 0 => {
            let _ = crate::commands::open_download(app, &manager, id);
        }
        "show" if id > 0 => {
            let _ = crate::commands::reveal_download(app, &manager, id);
        }
        "retry" if id > 0 => {
            let _ = manager.start(id);
        }
        "restart" if id > 0 => {
            tauri::async_runtime::spawn(async move {
                if let Err(e) = manager.restart(id).await {
                    tracing::warn!(id, error = %e, "restart from notification failed");
                }
            });
        }
        "openFolder" => {
            use tauri_plugin_opener::OpenerExt;
            let dir = Settings::load(manager.engine().db()).download_dir;
            let _ = app.opener().open_path(dir.to_string_lossy(), None::<&str>);
        }
        "delete" if id > 0 => {
            tauri::async_runtime::spawn(async move {
                let _ = manager.remove(id, true).await;
            });
        }
        action => {
            // tap, details, newLink: bring the window up on that download.
            crate::tray::show_main(app);
            if id > 0 {
                let _ = app.emit(
                    FOCUS_EVENT,
                    Focus {
                        id,
                        action: action.to_owned(),
                    },
                );
            }
        }
    }
}

/// Decides and sends native notifications; groups completions.
pub struct Notifier {
    app: AppHandle,
    manager: Arc<Manager>,
    pending: Vec<(i64, String)>,
    deadline: Option<tokio::time::Instant>,
}

impl Notifier {
    pub fn new(app: AppHandle, manager: Arc<Manager>) -> Self {
        Self {
            app,
            manager,
            pending: Vec::new(),
            deadline: None,
        }
    }

    /// When the pending group must be sent, if any.
    pub fn deadline(&self) -> Option<tokio::time::Instant> {
        self.deadline
    }

    pub fn handle(&mut self, ev: &Event) {
        let Some(kind) = Kind::of(ev) else { return };
        let settings = Settings::load(self.manager.engine().db());
        let now = jiff::ZonedDateTime::now();
        let minutes =
            u32::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
        if !should_notify(&settings, kind, minutes, self.app_focused()) {
            return;
        }
        let t = texts(crate::tray::language(&settings));
        let name = |id: i64| {
            self.manager
                .get(id)
                .map(|d| d.file_name)
                .unwrap_or_default()
        };
        match ev {
            Event::Completed { id, .. } if settings.notify.group_completed => {
                self.pending.push((*id, name(*id)));
                self.deadline
                    .get_or_insert_with(|| tokio::time::Instant::now() + GROUP_WINDOW);
            }
            Event::Completed { id, .. } => self.send(*id, kind, t.completed, &name(*id)),
            Event::Failed {
                id,
                kind: f,
                message,
            } => {
                let title = match f {
                    FailureKind::Generic => t.failed,
                    FailureKind::LinkExpired => t.link_expired,
                    FailureKind::FileChanged => t.file_changed,
                    FailureKind::ChecksumMismatch => t.checksum,
                    FailureKind::LowDiskSpace => t.low_disk,
                    FailureKind::Protected => t.protected,
                };
                self.send(*id, kind, title, &format!("{}\n{message}", name(*id)));
            }
            Event::WaitingForNetwork { id } => self.send(*id, kind, t.waiting, &name(*id)),
            Event::NetworkRestored { id } => self.send(*id, kind, t.restored, &name(*id)),
            Event::DataCapReached => self.send(0, kind, t.data_cap, t.data_cap_body),
            Event::QueueFinished { completed, failed } => {
                self.send(
                    0,
                    kind,
                    t.queue_finished,
                    &(t.queue_summary)(*completed, *failed),
                );
            }
            _ => {}
        }
    }

    /// Sends the grouped completions.
    pub fn flush(&mut self) {
        self.deadline = None;
        let pending = std::mem::take(&mut self.pending);
        let lang = crate::tray::language(&Settings::load(self.manager.engine().db()));
        let t = texts(lang);
        match pending.as_slice() {
            [] => {}
            [(id, name)] => self.send(*id, Kind::Completed, t.completed, name),
            many => {
                let names: Vec<&str> = many.iter().take(3).map(|(_, n)| n.as_str()).collect();
                let more = if many.len() > 3 { ", …" } else { "" };
                let title = format!("{} {}", many.len(), t.completed_many);
                // id 0: a click opens the window without selecting a download.
                self.send(
                    0,
                    Kind::Network,
                    &title,
                    &format!("{}{more}", names.join(", ")),
                );
            }
        }
    }

    fn app_focused(&self) -> bool {
        self.app
            .get_webview_window("main")
            .is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
    }

    fn send(&self, id: i64, kind: Kind, title: &str, body: &str) {
        let mut b = self
            .app
            .notification()
            .builder()
            .id(i32::try_from(id).unwrap_or(0))
            .title(title)
            .body(body);
        if (id > 0 || kind == Kind::QueueFinished)
            && let Some(t) = kind.action_type()
        {
            b = b.action_type_id(t);
        }
        if let Err(e) = b.show() {
            tracing::debug!(error = %e, "notification not shown");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn still_running_notice_shows_once_and_respects_the_switch() {
        let dir = tempfile::tempdir().unwrap();
        let db = rafaga_core::db::Db::open(&dir.path().join("t.db")).unwrap();
        let mut s = Settings::default();
        assert!(still_running_due(&db, &s));
        s.notifications = false;
        assert!(!still_running_due(&db, &s));
        s.notifications = true;
        db.set_setting(STILL_RUNNING_KEY, "1").unwrap();
        assert!(!still_running_due(&db, &s));
    }

    #[test]
    fn quiet_hours_wrap_midnight() {
        let (s, e) = (22 * 60, 8 * 60);
        assert!(in_quiet_hours(s, e, 23 * 60));
        assert!(in_quiet_hours(s, e, 7 * 60 + 59));
        assert!(!in_quiet_hours(s, e, 8 * 60));
        assert!(!in_quiet_hours(s, e, 12 * 60));
        assert!(in_quiet_hours(13 * 60, 14 * 60, 13 * 60 + 30));
        assert!(!in_quiet_hours(60, 60, 60));
    }

    #[test]
    fn per_event_switches_and_background() {
        let mut s = Settings::default();
        let noon = 12 * 60;
        assert!(should_notify(&s, Kind::Completed, noon, false));
        assert!(
            !should_notify(&s, Kind::Network, noon, false),
            "network is in-app only by default"
        );
        s.notify.link_expired = false;
        assert!(!should_notify(
            &s,
            Kind::Failed(FailureKind::LinkExpired),
            noon,
            false
        ));
        assert!(should_notify(
            &s,
            Kind::Failed(FailureKind::Generic),
            noon,
            false
        ));
        s.notify.only_in_background = true;
        assert!(!should_notify(&s, Kind::Completed, noon, true));
        assert!(should_notify(&s, Kind::Completed, noon, false));
        s.notifications = false;
        assert!(!should_notify(&s, Kind::Completed, noon, false));
    }

    #[test]
    fn quiet_hours_block() {
        let mut s = Settings::default();
        s.notify.quiet_hours = true;
        assert!(!should_notify(&s, Kind::Completed, 23 * 60, false));
        assert!(should_notify(&s, Kind::Completed, 12 * 60, false));
    }

    #[test]
    fn action_types_cover_failures() {
        for f in [
            FailureKind::Generic,
            FailureKind::LinkExpired,
            FailureKind::FileChanged,
            FailureKind::ChecksumMismatch,
            FailureKind::LowDiskSpace,
        ] {
            assert!(Kind::Failed(f).action_type().is_some());
        }
    }
}
