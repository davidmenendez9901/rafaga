//! The Safari extension embedded in the app bundle (apps/safari): whether it
//! is there, and opening its page in Safari's settings so the user can turn
//! it on (Safari never enables extensions by itself).

use serde::Serialize;

/// Bundle ID of the extension (`apps/safari`, release-mac.sh embeds it).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const EXTENSION_ID: &str = "app.rafaga.desktop.safari";
const APPEX: &str = "Rafaga Safari.appex";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafariInfo {
    /// The extension ships inside this copy of the app (release builds).
    pub available: bool,
    /// The onboarding sheet was already shown once.
    pub onboarded: bool,
}

/// `Ráfaga.app/Contents/PlugIns/Rafaga Safari.appex` next to the executable.
pub fn embedded() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.parent()?
                .parent()
                .map(|c| c.join("PlugIns").join(APPEX))
        })
        .is_some_and(|p| p.is_dir())
}

#[cfg(target_os = "macos")]
mod imp {
    // Generated objc2 bindings mark this call `unsafe`; it takes a valid
    // NSString and a null completion handler (allowed by the header), and
    // has no other preconditions (SafariServices, macOS 10.12+).
    #![allow(unsafe_code)]

    use objc2_foundation::NSString;
    use objc2_safari_services::SFSafariApplication;

    pub fn open_settings() {
        let id = NSString::from_str(super::EXTENSION_ID);
        // SAFETY: see the module comment.
        unsafe {
            SFSafariApplication::showPreferencesForExtensionWithIdentifier_completionHandler(
                &id, None,
            )
        };
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn open_settings() {}
}

pub use imp::open_settings;

#[cfg(test)]
mod tests {
    #[test]
    fn not_embedded_in_a_test_binary() {
        assert!(!super::embedded());
    }
}
