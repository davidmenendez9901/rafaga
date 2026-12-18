//! Platform integration: sleep prevention, quarantine flag, notifications.

use std::path::Path;

use rafaga_core::{Event, FailureKind, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::Settings;

/// Holds a "prevent idle sleep" assertion while downloads are active
/// (`IOPMAssertion` on macOS, `SetThreadExecutionState` on Windows).
#[derive(Default)]
pub struct SleepGuard(Option<keepawake::KeepAwake>);

impl SleepGuard {
    pub fn set(&mut self, active: bool) {
        match (active, self.0.is_some()) {
            (true, false) => {
                match keepawake::Builder::default()
                    .idle(true)
                    .reason("Downloading files")
                    .app_name("Ráfaga")
                    .app_reverse_domain("app.rafaga.desktop")
                    .create()
                {
                    Ok(k) => {
                        tracing::info!("preventing idle sleep while downloading");
                        self.0 = Some(k);
                    }
                    Err(e) => tracing::warn!(error = %e, "could not prevent sleep"),
                }
            }
            (false, true) => {
                tracing::info!("downloads idle: allowing sleep");
                self.0 = None;
            }
            _ => {}
        }
    }

    #[cfg(test)]
    pub fn is_held(&self) -> bool {
        self.0.is_some()
    }
}

/// Marks a downloaded file as coming from the internet, as browsers do, so
/// Gatekeeper checks it on first open.
pub fn mark_quarantined(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        let value = quarantine_value(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        );
        if let Err(e) = xattr::set(path, "com.apple.quarantine", value.as_bytes()) {
            tracing::warn!(error = %e, path = %path.display(), "could not set quarantine flag");
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = path;
}

/// `flags;hex-timestamp;agent;uuid` (0x0081: downloaded, user approval needed).
pub fn quarantine_value(unix_secs: u64) -> String {
    format!("0081;{unix_secs:08x};Ráfaga;")
}

/// Native notification for the §6b rows marked "On".
pub fn notify(app: &tauri::AppHandle, manager: &Manager, ev: &Event) {
    let (title, body) = match ev {
        Event::Completed { file_path, .. } => (
            "Download completed",
            file_name(file_path).unwrap_or_default(),
        ),
        Event::Failed { id, kind, message } => {
            let name = manager.get(*id).map(|d| d.file_name).unwrap_or_default();
            let title = match kind {
                FailureKind::Generic => "Download failed",
                FailureKind::LinkExpired => "Link expired: paste a new link",
                FailureKind::FileChanged => "File changed on the server",
                FailureKind::ChecksumMismatch => "Checksum mismatch",
                FailureKind::LowDiskSpace => "Not enough disk space",
            };
            (title, format!("{name}\n{message}"))
        }
        _ => return,
    };
    if !Settings::load(manager.engine().db()).notifications {
        return;
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        tracing::debug!(error = %e, "notification not shown");
    }
}

fn file_name(p: &Path) -> Option<String> {
    p.file_name().map(|n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarantine_format() {
        assert_eq!(quarantine_value(0x6000_0000), "0081;60000000;Ráfaga;");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn sets_quarantine_xattr() {
        let dir = std::env::temp_dir().join(format!("rafaga-q-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.bin");
        std::fs::write(&f, b"x").unwrap();
        mark_quarantined(&f);
        let v = xattr::get(&f, "com.apple.quarantine").unwrap().unwrap();
        assert!(String::from_utf8(v).unwrap().starts_with("0081;"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Sprint 5 AC: macOS lists our assertion while downloads are active.
    #[cfg(target_os = "macos")]
    #[test]
    fn sleep_assertion_visible_in_pmset() {
        let pmset = || {
            let out = std::process::Command::new("pmset")
                .args(["-g", "assertions"])
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        let mut g = SleepGuard::default();
        g.set(true);
        assert!(g.is_held());
        let held = pmset();
        assert!(held.contains("Downloading files"), "{held}");
        g.set(false);
        assert!(!pmset().contains("Downloading files"));
    }

    #[test]
    fn sleep_guard_toggles() {
        let mut g = SleepGuard::default();
        g.set(true);
        // Creating the assertion can fail in sandboxes; only check release.
        g.set(false);
        assert!(!g.is_held());
    }
}
