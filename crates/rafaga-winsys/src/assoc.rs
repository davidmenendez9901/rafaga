//! `magnet:` links and `.torrent` files on Windows, per user (`HKCU`), with
//! the same manners as the macOS Info.plist: Ráfaga is listed as a choice in
//! Settings › Default apps and in "Open with", but it never takes over a
//! handler the user already has. Only a `magnet:` link with no handler at
//! all is pointed at Ráfaga, so clicking one does something.

use std::path::Path;

/// Our ProgIDs (the registry's names for "how Ráfaga opens this").
pub const MAGNET_PROG_ID: &str = "Rafaga.magnet";
pub const TORRENT_PROG_ID: &str = "Rafaga.torrent";
/// Where Settings › Default apps finds us.
pub const CAPABILITIES: &str = r"Software\Rafaga\Capabilities";
pub const APP_NAME: &str = "Ráfaga";

/// One string value under `HKEY_CURRENT_USER`; an empty `name` is the key's
/// default value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub name: &'static str,
    pub value: String,
}

fn entry(key: impl Into<String>, name: &'static str, value: impl Into<String>) -> Entry {
    Entry {
        key: key.into(),
        name,
        value: value.into(),
    }
}

/// `"exe" "%1"`: Windows replaces `%1` with the link or file.
pub fn open_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// Everything that is always written: ProgIDs, capabilities, the
/// registration with Default apps and the "Open with" entry. None of it
/// changes what the user's current defaults are.
pub fn entries(exe: &Path) -> Vec<Entry> {
    let command = open_command(exe);
    let icon = format!("\"{}\",0", exe.display());
    let classes = r"Software\Classes";
    vec![
        entry(format!(r"{classes}\{MAGNET_PROG_ID}"), "", "Magnet link"),
        entry(format!(r"{classes}\{MAGNET_PROG_ID}"), "URL Protocol", ""),
        entry(
            format!(r"{classes}\{MAGNET_PROG_ID}\DefaultIcon"),
            "",
            icon.clone(),
        ),
        entry(
            format!(r"{classes}\{MAGNET_PROG_ID}\shell\open\command"),
            "",
            command.clone(),
        ),
        entry(format!(r"{classes}\{TORRENT_PROG_ID}"), "", "Torrent file"),
        entry(
            format!(r"{classes}\{TORRENT_PROG_ID}\DefaultIcon"),
            "",
            icon,
        ),
        entry(
            format!(r"{classes}\{TORRENT_PROG_ID}\shell\open\command"),
            "",
            command,
        ),
        // "Open with" lists us without becoming the default.
        entry(
            format!(r"{classes}\.torrent\OpenWithProgids"),
            TORRENT_PROG_ID,
            "",
        ),
        entry(CAPABILITIES, "ApplicationName", APP_NAME),
        entry(
            CAPABILITIES,
            "ApplicationDescription",
            "Download manager for links, torrents and more",
        ),
        entry(
            format!(r"{CAPABILITIES}\URLAssociations"),
            "magnet",
            MAGNET_PROG_ID,
        ),
        entry(
            format!(r"{CAPABILITIES}\FileAssociations"),
            ".torrent",
            TORRENT_PROG_ID,
        ),
        entry(r"Software\RegisteredApplications", "Rafaga", CAPABILITIES),
    ]
}

/// Written only when no program at all opens `magnet:` links: the bare
/// scheme pointed at Ráfaga.
pub fn magnet_fallback(exe: &Path) -> Vec<Entry> {
    vec![
        entry(r"Software\Classes\magnet", "", "URL:Magnet link"),
        entry(r"Software\Classes\magnet", "URL Protocol", ""),
        entry(
            r"Software\Classes\magnet\shell\open\command",
            "",
            open_command(exe),
        ),
    ]
}

/// Whether to point the bare `magnet` scheme at us, given its current
/// open command: yes when nothing handles it, or when the handler is a
/// Ráfaga (ours from an earlier install path, e.g. after the app moved).
pub fn should_claim_magnet(existing: Option<&str>) -> bool {
    match existing.map(str::trim) {
        None | Some("") => true,
        Some(cmd) => {
            let exe = cmd
                .trim_start_matches('"')
                .split('"')
                .next()
                .unwrap_or_default();
            let name = exe.rsplit(['\\', '/']).next().unwrap_or_default();
            name.eq_ignore_ascii_case("Ráfaga.exe")
                || name.eq_ignore_ascii_case("rafaga-desktop.exe")
        }
    }
}

/// Writes the entries (only those that changed). Returns how many.
#[cfg(windows)]
pub fn register(exe: &Path) -> std::io::Result<usize> {
    use std::io::Error;
    use windows_registry::{CLASSES_ROOT, CURRENT_USER};
    let mut all = entries(exe);
    // CLASSES_ROOT merges this user's and the machine's handlers.
    let current = CLASSES_ROOT
        .open(r"magnet\shell\open\command")
        .and_then(|k| k.get_string(""))
        .ok();
    if should_claim_magnet(current.as_deref()) {
        all.extend(magnet_fallback(exe));
    }
    let mut written = 0;
    for e in all {
        let key = CURRENT_USER.create(&e.key).map_err(Error::other)?;
        if key.get_string(e.name).ok().as_deref() != Some(e.value.as_str()) {
            key.set_string(e.name, &e.value).map_err(Error::other)?;
            written += 1;
        }
    }
    Ok(written)
}

/// Undoes [`register`] when `exe` is uninstalled. Entries that belong to
/// another copy of Ráfaga, or to another program, stay.
#[cfg(windows)]
pub fn unregister(exe: &Path) {
    use windows_registry::CURRENT_USER;
    let ours = |class: &str| {
        CURRENT_USER
            .open(format!(r"Software\Classes\{class}\shell\open\command"))
            .and_then(|k| k.get_string(""))
            .is_ok_and(|cmd| cmd == open_command(exe))
    };
    if ours("magnet") {
        let _ = CURRENT_USER.remove_tree(r"Software\Classes\magnet");
    }
    if !ours(MAGNET_PROG_ID) {
        return;
    }
    for id in [MAGNET_PROG_ID, TORRENT_PROG_ID] {
        let _ = CURRENT_USER.remove_tree(format!(r"Software\Classes\{id}"));
    }
    let _ = CURRENT_USER.remove_tree(r"Software\Rafaga");
    for (key, value) in [
        (r"Software\RegisteredApplications", "Rafaga"),
        (
            r"Software\Classes\.torrent\OpenWithProgids",
            TORRENT_PROG_ID,
        ),
    ] {
        if let Ok(k) = CURRENT_USER.options().read().write().open(key) {
            let _ = k.remove_value(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> std::path::PathBuf {
        Path::new("Program Files").join("Ráfaga").join("Ráfaga.exe")
    }

    #[test]
    fn never_touches_the_users_current_defaults() {
        for e in entries(&exe()) {
            // The bare scheme and the .torrent default belong to the user.
            assert_ne!(e.key, r"Software\Classes\magnet", "{e:?}");
            assert!(
                !(e.key == r"Software\Classes\.torrent" && e.name.is_empty()),
                "{e:?}"
            );
        }
    }

    #[test]
    fn commands_pass_the_link_quoted() {
        let cmd = open_command(&exe());
        assert!(cmd.starts_with('"') && cmd.ends_with("\"%1\""), "{cmd}");
        let all = entries(&exe());
        let opens: Vec<_> = all
            .iter()
            .filter(|e| e.key.ends_with(r"shell\open\command"))
            .collect();
        assert_eq!(opens.len(), 2);
        assert!(opens.iter().all(|e| e.value == cmd));
        assert!(
            magnet_fallback(&exe())
                .iter()
                .any(|e| e.name == "URL Protocol")
        );
    }

    #[test]
    fn magnet_is_claimed_only_when_free_or_already_ours() {
        assert!(should_claim_magnet(None));
        assert!(should_claim_magnet(Some("  ")));
        assert!(should_claim_magnet(Some(
            r#""C:\Old Place\Ráfaga\Ráfaga.exe" "%1""#
        )));
        assert!(should_claim_magnet(Some(
            r#""D:\dev\rafaga-desktop.exe" "%1""#
        )));
        assert!(!should_claim_magnet(Some(
            r#""C:\Program Files\qBittorrent\qbittorrent.exe" "%1""#
        )));
        assert!(!should_claim_magnet(Some(r"C:\Tools\other.exe %1")));
    }

    #[test]
    fn default_apps_can_find_us() {
        let all = entries(&exe());
        let has = |k: &str, n: &str, v: &str| {
            all.iter()
                .any(|e| e.key == k && e.name == n && e.value == v)
        };
        assert!(has(
            r"Software\RegisteredApplications",
            "Rafaga",
            CAPABILITIES
        ));
        assert!(has(
            &format!(r"{CAPABILITIES}\URLAssociations"),
            "magnet",
            MAGNET_PROG_ID
        ));
        assert!(has(
            &format!(r"{CAPABILITIES}\FileAssociations"),
            ".torrent",
            TORRENT_PROG_ID
        ));
    }
}
