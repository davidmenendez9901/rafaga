//! "When the queue finishes": sleep or shut down the computer (plan Sprint 8).
//!
//! The action waits [`COUNTDOWN`] so the user can cancel it from the window.
//! macOS: sleep uses `pmset sleepnow` (no permission needed). Shut down asks
//! System Events through AppleEvents, which needs the user's Automation
//! permission; when it is denied the user gets a clear message and a link to
//! the setting. Windows: see `rafaga_winsys::power`.

use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager as _};
use tokio_util::sync::CancellationToken;

use crate::{AppState, Settings};

/// Time the user has to cancel.
pub const COUNTDOWN: Duration = Duration::from_secs(60);

/// Webview events.
pub const POWER_EVENT: &str = "rafaga://power";
pub const POWER_ERROR_EVENT: &str = "rafaga://power-error";

/// System Settings → Privacy & Security → Automation.
pub const AUTOMATION_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PowerAction {
    #[default]
    Nothing,
    Sleep,
    Shutdown,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Countdown {
    action: PowerAction,
    seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerError {
    /// "notAllowed" (Automation permission denied) or "failed".
    pub kind: &'static str,
    pub message: String,
}

/// The pending countdown, if any.
#[derive(Default)]
pub struct Pending(Mutex<Option<CancellationToken>>);

/// Starts the countdown for the configured action (no-op for `Nothing`).
pub fn schedule(app: &AppHandle, action: PowerAction) {
    if action == PowerAction::Nothing {
        return;
    }
    let token = CancellationToken::new();
    if let Some(old) = app
        .state::<Pending>()
        .0
        .lock()
        .unwrap()
        .replace(token.clone())
    {
        old.cancel();
    }
    crate::tray::show_main(app);
    let _ = app.emit(
        POWER_EVENT,
        Countdown {
            action,
            seconds: COUNTDOWN.as_secs(),
        },
    );
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::select! {
            _ = token.cancelled() => return,
            _ = tokio::time::sleep(COUNTDOWN) => {}
        }
        app.state::<Pending>().0.lock().unwrap().take();
        // One-shot, like "shut down when done" in other download managers.
        let manager = app.state::<AppState>().manager.clone();
        let db = manager.engine().db();
        let mut s = Settings::load(db);
        s.on_queue_finish = PowerAction::Nothing;
        let _ = s.save(db);
        let result = tauri::async_runtime::spawn_blocking(move || perform(action))
            .await
            .unwrap_or_else(|e| {
                Err(PowerError {
                    kind: "failed",
                    message: e.to_string(),
                })
            });
        if let Err(e) = result {
            tracing::warn!(?action, error = %e.message, "power action failed");
            let _ = app.emit(POWER_ERROR_EVENT, e);
        }
    });
}

/// Cancels a running countdown. Returns whether there was one.
pub fn cancel(app: &AppHandle) -> bool {
    match app.state::<Pending>().0.lock().unwrap().take() {
        Some(t) => {
            t.cancel();
            true
        }
        None => false,
    }
}

#[cfg(windows)]
fn perform(action: PowerAction) -> Result<(), PowerError> {
    match action {
        PowerAction::Nothing => Ok(()),
        PowerAction::Sleep | PowerAction::Shutdown => {
            rafaga_winsys::power::run(action == PowerAction::Shutdown).map_err(|message| {
                PowerError {
                    kind: "failed",
                    message,
                }
            })
        }
    }
}

#[cfg(not(windows))]
fn perform(action: PowerAction) -> Result<(), PowerError> {
    use std::process::Command;
    let output = match action {
        PowerAction::Nothing => return Ok(()),
        PowerAction::Sleep => Command::new("/usr/bin/pmset").arg("sleepnow").output(),
        PowerAction::Shutdown => Command::new("/usr/bin/osascript")
            .args(["-e", "tell application \"System Events\" to shut down"])
            .output(),
    }
    .map_err(|e| PowerError {
        kind: "failed",
        message: e.to_string(),
    })?;
    if output.status.success() {
        return Ok(());
    }
    Err(classify(&String::from_utf8_lossy(&output.stderr)))
}

/// Maps osascript's error output to a user-facing error.
#[cfg_attr(windows, allow(dead_code))]
pub fn classify(stderr: &str) -> PowerError {
    // -1743: "Not authorized to send Apple events"; -1744: consent required.
    if stderr.contains("-1743") || stderr.contains("-1744") {
        PowerError {
            kind: "notAllowed",
            message: stderr.trim().to_owned(),
        }
    } else {
        PowerError {
            kind: "failed",
            message: stderr.trim().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denied_automation_is_recognized() {
        let e = classify(
            "36:72: execution error: Not authorized to send Apple events to System Events. (-1743)\n",
        );
        assert_eq!(e.kind, "notAllowed");
        assert_eq!(classify("something else (-128)").kind, "failed");
    }

    #[test]
    fn action_serializes_camel_case() {
        assert_eq!(
            serde_json::to_string(&PowerAction::Shutdown).unwrap(),
            "\"shutdown\""
        );
    }
}
