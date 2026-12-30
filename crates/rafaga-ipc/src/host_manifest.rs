//! Native Messaging host manifests: the JSON every browser reads to find
//! `rafaga-host`, and (Windows) the registry keys that point to it. macOS
//! uses folders instead, see `apps/desktop/src-tauri/src/native_host.rs`.

use std::path::Path;

use serde::Serialize;

use crate::{ALLOWED_EXTENSION_ORIGINS, ALLOWED_FIREFOX_IDS, NATIVE_HOST_NAME};

/// Which manifest format a browser reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Chrome, Edge, Brave, Chromium: `allowed_origins`.
    Chromium,
    /// Firefox: `allowed_extensions`.
    Firefox,
}

#[derive(Serialize)]
struct Manifest<'a> {
    name: &'a str,
    description: &'a str,
    path: &'a Path,
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    allowed_origins: Option<&'a [&'a str]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    allowed_extensions: Option<&'a [&'a str]>,
}

pub fn manifest_json(host: &Path, family: Family) -> String {
    let m = Manifest {
        name: NATIVE_HOST_NAME,
        description: "Ráfaga download manager",
        path: host,
        kind: "stdio",
        allowed_origins: (family == Family::Chromium).then_some(ALLOWED_EXTENSION_ORIGINS),
        allowed_extensions: (family == Family::Firefox).then_some(ALLOWED_FIREFOX_IDS),
    };
    serde_json::to_string_pretty(&m).expect("manifest serializes") + "\n"
}

/// Windows: one manifest file per family (in the app's data folder) and
/// these `HKEY_CURRENT_USER` keys, whose default value is the file's path.
/// Per user, so no administrator rights are needed.
pub const WINDOWS_KEYS: &[(&str, Family)] = &[
    (
        r"Software\Google\Chrome\NativeMessagingHosts",
        Family::Chromium,
    ),
    (
        r"Software\Microsoft\Edge\NativeMessagingHosts",
        Family::Chromium,
    ),
    (r"Software\Chromium\NativeMessagingHosts", Family::Chromium),
    (
        r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
        Family::Chromium,
    ),
    (r"Software\Mozilla\NativeMessagingHosts", Family::Firefox),
];

pub fn manifest_file_name(family: Family) -> String {
    match family {
        Family::Chromium => format!("{NATIVE_HOST_NAME}.chromium.json"),
        Family::Firefox => format!("{NATIVE_HOST_NAME}.firefox.json"),
    }
}

/// Writes both manifests into `dir` and points every browser's key at
/// them (repairing them if the app moved). Returns the keys written.
#[cfg(windows)]
pub fn register_windows(host: &Path, dir: &Path) -> std::io::Result<Vec<String>> {
    use std::io::Error;
    std::fs::create_dir_all(dir)?;
    for family in [Family::Chromium, Family::Firefox] {
        let file = dir.join(manifest_file_name(family));
        let json = manifest_json(host, family);
        if std::fs::read_to_string(&file).ok().as_deref() != Some(json.as_str()) {
            std::fs::write(&file, json)?;
        }
    }
    let mut written = Vec::new();
    for (base, family) in WINDOWS_KEYS {
        let path = format!(r"{base}\{NATIVE_HOST_NAME}");
        let file = dir.join(manifest_file_name(*family));
        let value = file.to_string_lossy();
        let key = windows_registry::CURRENT_USER
            .create(&path)
            .map_err(Error::other)?;
        if key.get_string("").ok().as_deref() != Some(value.as_ref()) {
            key.set_string("", value.as_ref()).map_err(Error::other)?;
            written.push(path);
        }
    }
    Ok(written)
}

/// Undoes [`register_windows`] when the app with `host` is uninstalled.
/// Does nothing if the manifests in `dir` name another copy's host.
#[cfg(windows)]
pub fn unregister_windows(host: &Path, dir: &Path) {
    use windows_registry::CURRENT_USER;
    let ours = |family| {
        std::fs::read_to_string(dir.join(manifest_file_name(family)))
            .is_ok_and(|s| s == manifest_json(host, family))
    };
    for (base, family) in WINDOWS_KEYS {
        let path = format!(r"{base}\{NATIVE_HOST_NAME}");
        let file = dir.join(manifest_file_name(*family));
        let points_here = CURRENT_USER
            .open(&path)
            .and_then(|k| k.get_string(""))
            .is_ok_and(|v| v == file.to_string_lossy());
        if points_here && ours(*family) {
            let _ = CURRENT_USER.remove_tree(&path);
        }
    }
    for family in [Family::Chromium, Family::Firefox] {
        if ours(family) {
            let _ = std::fs::remove_file(dir.join(manifest_file_name(family)));
        }
    }
    // Only goes if it is empty.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_family_gets_its_own_allow_list() {
        let host = Path::new(r"C:\Program Files\Ráfaga\rafaga-host.exe");
        let c: serde_json::Value =
            serde_json::from_str(&manifest_json(host, Family::Chromium)).unwrap();
        assert_eq!(c["name"], NATIVE_HOST_NAME);
        assert_eq!(c["type"], "stdio");
        assert_eq!(c["path"], host.to_str().unwrap());
        assert_eq!(c["allowed_origins"][0], ALLOWED_EXTENSION_ORIGINS[0]);
        assert!(c.get("allowed_extensions").is_none());
        let f: serde_json::Value =
            serde_json::from_str(&manifest_json(host, Family::Firefox)).unwrap();
        assert_eq!(f["allowed_extensions"][0], ALLOWED_FIREFOX_IDS[0]);
        assert!(f.get("allowed_origins").is_none());
    }

    #[test]
    fn windows_keys_cover_chrome_edge_and_firefox() {
        let has = |k: &str| WINDOWS_KEYS.iter().any(|(p, _)| p.contains(k));
        assert!(has(r"Google\Chrome") && has(r"Microsoft\Edge") && has("Mozilla"));
        assert_ne!(
            manifest_file_name(Family::Chromium),
            manifest_file_name(Family::Firefox)
        );
    }
}
