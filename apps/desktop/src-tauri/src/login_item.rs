//! "Open at login" through `SMAppService` (macOS 13+). The system is the
//! source of truth; nothing is stored in our settings.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginItem {
    /// False on platforms without support (Linux).
    pub supported: bool,
    pub enabled: bool,
    /// The user must allow it in System Settings › General › Login Items.
    pub requires_approval: bool,
}

#[cfg(target_os = "macos")]
mod imp {
    // The objc2 bindings mark every ServiceManagement call `unsafe` because
    // they are generated; these four calls take no pointers and have no
    // preconditions beyond running on macOS 13+ (our minimum), so they are
    // sound. The other `unsafe` is in safari.rs (same kind of call).
    #![allow(unsafe_code)]

    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    use super::LoginItem;

    pub fn get() -> LoginItem {
        // SAFETY: class method with no arguments; returns a retained object.
        let service = unsafe { SMAppService::mainAppService() };
        // SAFETY: plain getter on a valid object.
        let status = unsafe { service.status() };
        LoginItem {
            supported: true,
            enabled: status == SMAppServiceStatus::Enabled,
            requires_approval: status == SMAppServiceStatus::RequiresApproval,
        }
    }

    pub fn set(enabled: bool) -> Result<LoginItem, String> {
        // SAFETY: see `get`.
        let service = unsafe { SMAppService::mainAppService() };
        // SAFETY: synchronous calls on a valid object; errors come back as NSError.
        let result = unsafe {
            if enabled {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        match result {
            Ok(()) => Ok(get()),
            // Unregistering something that is not registered is fine.
            Err(_) if !enabled && !get().enabled => Ok(get()),
            Err(e) => Err(e.localizedDescription().to_string()),
        }
    }

    pub fn open_settings() {
        // SAFETY: class method with no arguments.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}

#[cfg(windows)]
mod imp {
    use rafaga_winsys::login;

    use super::LoginItem;

    pub fn get() -> LoginItem {
        LoginItem {
            supported: true,
            enabled: login::enabled(),
            requires_approval: false,
        }
    }

    pub fn set(enabled: bool) -> Result<LoginItem, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        login::set(&exe, enabled).map_err(|e| e.to_string())?;
        Ok(get())
    }

    pub fn open_settings() {
        login::open_settings();
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    use super::LoginItem;

    pub fn get() -> LoginItem {
        LoginItem {
            supported: false,
            enabled: false,
            requires_approval: false,
        }
    }

    pub fn set(_enabled: bool) -> Result<LoginItem, String> {
        Err("open at login is not supported on this platform yet".into())
    }

    pub fn open_settings() {}
}

pub use imp::{get, open_settings, set};

#[cfg(test)]
mod tests {
    use super::*;

    /// Reading the status must work even from an unbundled test binary.
    #[test]
    fn status_reads() {
        let item = get();
        assert_eq!(item.supported, cfg!(any(target_os = "macos", windows)));
    }
}
