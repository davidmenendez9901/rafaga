//! Registers `rafaga-host` with Chromium browsers: writes the Native
//! Messaging host manifest on every launch, repairing it when it is missing
//! or points elsewhere (e.g. the app was moved to /Applications).

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Serialize, PartialEq, Eq)]
struct Manifest<'a> {
    name: &'a str,
    description: &'a str,
    path: &'a Path,
    #[serde(rename = "type")]
    kind: &'a str,
    /// Chromium.
    #[serde(skip_serializing_if = "Option::is_none")]
    allowed_origins: Option<&'a [&'a str]>,
    /// Firefox.
    #[serde(skip_serializing_if = "Option::is_none")]
    allowed_extensions: Option<&'a [&'a str]>,
}

/// Which manifest format a browser reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Chromium,
    Firefox,
}

/// Where Firefox (macOS) looks for host manifests, and the folder whose
/// presence says Firefox is installed.
#[cfg(target_os = "macos")]
const FIREFOX: Option<(&str, &str)> = Some((
    "Library/Application Support/Mozilla",
    "Library/Application Support/Firefox",
));
#[cfg(not(target_os = "macos"))]
const FIREFOX: Option<(&str, &str)> = None;

/// Browser profile roots (relative to the home folder) on macOS. We only
/// register with browsers that are installed (their folder exists).
#[cfg(target_os = "macos")]
const BROWSERS: &[&str] = &[
    "Library/Application Support/Google/Chrome",
    "Library/Application Support/Google/Chrome Beta",
    "Library/Application Support/Google/Chrome Canary",
    "Library/Application Support/Chromium",
    "Library/Application Support/Microsoft Edge",
    "Library/Application Support/BraveSoftware/Brave-Browser",
];
#[cfg(not(target_os = "macos"))]
const BROWSERS: &[&str] = &[]; // Windows uses the registry (Sprint 17).

pub fn manifest_json(host: &Path, family: Family) -> String {
    let m = Manifest {
        name: rafaga_ipc::NATIVE_HOST_NAME,
        description: "Ráfaga download manager",
        path: host,
        kind: "stdio",
        allowed_origins: (family == Family::Chromium)
            .then_some(rafaga_ipc::ALLOWED_EXTENSION_ORIGINS),
        allowed_extensions: (family == Family::Firefox).then_some(rafaga_ipc::ALLOWED_FIREFOX_IDS),
    };
    serde_json::to_string_pretty(&m).expect("manifest serializes") + "\n"
}

/// Writes or repairs the manifest for every installed browser under `home`.
/// Returns the manifests that were (re)written.
pub fn register(home: &Path, host: &Path) -> Vec<PathBuf> {
    let mut targets: Vec<(PathBuf, Family)> = BROWSERS
        .iter()
        .map(|b| home.join(b))
        .filter(|root| root.is_dir())
        .map(|root| (root, Family::Chromium))
        .collect();
    if let Some((dir, installed)) = FIREFOX
        && home.join(installed).is_dir()
    {
        targets.push((home.join(dir), Family::Firefox));
    }
    let mut written = Vec::new();
    for (root, family) in targets {
        let json = manifest_json(host, family);
        let file = root
            .join("NativeMessagingHosts")
            .join(format!("{}.json", rafaga_ipc::NATIVE_HOST_NAME));
        if std::fs::read_to_string(&file).is_ok_and(|cur| cur == json) {
            continue;
        }
        let result = std::fs::create_dir_all(file.parent().expect("has parent"))
            .and_then(|()| std::fs::write(&file, &json));
        match result {
            Ok(()) => written.push(file),
            Err(e) => {
                tracing::warn!(error = %e, file = %file.display(), "could not register native host")
            }
        }
    }
    written
}

/// The sidecar sits next to the app's executable (Contents/MacOS).
pub fn bundled_host() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "rafaga-host.exe"
    } else {
        "rafaga-host"
    };
    let host = exe.parent()?.join(name);
    // An empty file is the build placeholder, not a real host.
    std::fs::metadata(&host)
        .is_ok_and(|m| m.len() > 0)
        .then_some(host)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn writes_only_for_installed_browsers_and_repairs() {
        let home = tempfile::tempdir().unwrap();
        let chrome = home
            .path()
            .join("Library/Application Support/Google/Chrome");
        std::fs::create_dir_all(&chrome).unwrap();
        let host = Path::new("/Applications/Ráfaga.app/Contents/MacOS/rafaga-host");

        let written = register(home.path(), host);
        assert_eq!(written.len(), 1, "only Chrome is installed");
        let file = chrome.join("NativeMessagingHosts/app.rafaga.host.json");
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(v["name"], "app.rafaga.host");
        assert_eq!(v["type"], "stdio");
        assert_eq!(v["path"], host.to_str().unwrap());
        assert_eq!(
            v["allowed_origins"][0],
            "chrome-extension://ainagiklncgpdkflibpglikofiggiean/"
        );

        // Unchanged → nothing rewritten; moved app → repaired.
        assert!(register(home.path(), host).is_empty());
        let moved = Path::new("/Users/x/Downloads/Ráfaga.app/Contents/MacOS/rafaga-host");
        assert_eq!(register(home.path(), moved).len(), 1);
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("Downloads")
        );
    }

    #[test]
    fn firefox_gets_its_own_manifest_format_and_folder() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("Library/Application Support/Firefox")).unwrap();
        let host = Path::new("/Applications/Ráfaga.app/Contents/MacOS/rafaga-host");
        let written = register(home.path(), host);
        let file = home
            .path()
            .join("Library/Application Support/Mozilla/NativeMessagingHosts/app.rafaga.host.json");
        assert_eq!(written, vec![file.clone()]);
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(v["allowed_extensions"][0], "rafaga@davidmenendez.dev");
        assert!(v.get("allowed_origins").is_none());
        assert_eq!(v["path"], host.to_str().unwrap());
    }
}
