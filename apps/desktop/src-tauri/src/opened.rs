//! Links and files handed to the app from outside: dropped on the Dock icon
//! or opened with Ráfaga on macOS (`RunEvent::Opened`), and on Windows the
//! command line, either at launch or forwarded by the single-instance
//! plugin when a second copy starts (that is how `magnet:` and `.torrent`
//! associations reach us there).

use std::path::PathBuf;

use tauri::{AppHandle, Emitter};

use crate::torrents::{self, TorrentSource};
use crate::{ADD_URLS_EVENT, links};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Opened {
    /// Magnets and `.torrent` files, for the torrent dialog.
    pub torrents: Vec<TorrentSource>,
    /// Single http(s) links, for the add dialog.
    pub urls: Vec<String>,
}

impl Opened {
    /// From URLs the system hands over (macOS).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn from_urls(urls: &[tauri::Url]) -> Self {
        let mut out = Self::default();
        for u in urls {
            match u.scheme() {
                "magnet" => out.torrents.extend(TorrentSource::detect(u.as_str())),
                "file" => {
                    let Ok(path) = u.to_file_path() else { continue };
                    if torrents::is_torrent_file(&path) {
                        out.torrents.push(TorrentSource::File { path });
                    } else {
                        out.urls.extend(links::from_webloc(&path));
                    }
                }
                "http" | "https" => out.urls.extend(links::extract_url(u.as_str())),
                _ => {}
            }
        }
        out
    }

    /// From command-line arguments (without the program name). Anything
    /// that is not a magnet, a web link or an existing `.torrent` file is
    /// ignored, including options and macOS's `-psn_…`.
    pub fn from_args(args: &[String]) -> Self {
        let mut out = Self::default();
        for a in args {
            let a = a.trim();
            if a.starts_with('-') {
                continue;
            }
            if let Some(t @ TorrentSource::Magnet { .. }) = TorrentSource::detect(a) {
                out.torrents.push(t);
            } else if a.starts_with("http://") || a.starts_with("https://") {
                out.urls.extend(links::extract_url(a));
            } else {
                let path = PathBuf::from(a);
                if torrents::is_torrent_file(&path) && path.is_file() {
                    out.torrents.push(TorrentSource::File { path });
                }
            }
        }
        out
    }
}

/// Hands everything to the webview. Torrents queue until it asks for them
/// (it may not be listening yet at launch); links are sent as an event.
pub fn deliver(app: &AppHandle, opened: Opened) {
    for t in opened.torrents {
        torrents::offer(app, t);
    }
    if !opened.urls.is_empty() {
        crate::tray::show_main(app);
        let _ = app.emit(ADD_URLS_EVENT, opened.urls);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn command_line_magnets_links_and_torrent_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.torrent");
        std::fs::write(&file, b"d4:infod4:name1:aee").unwrap();
        let missing = dir.path().join("gone.torrent");
        let o = Opened::from_args(&args(&[
            "-psn_0_12345",
            "--flag",
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
            "https://example.com/f.zip",
            file.to_str().unwrap(),
            missing.to_str().unwrap(),
            "notes.txt",
            "javascript:alert(1)",
        ]));
        assert_eq!(o.torrents.len(), 2);
        assert!(matches!(o.torrents[0], TorrentSource::Magnet { .. }));
        assert_eq!(o.torrents[1], TorrentSource::File { path: file });
        assert_eq!(o.urls, vec!["https://example.com/f.zip".to_owned()]);
    }

    #[test]
    fn nothing_useful_is_empty() {
        assert_eq!(
            Opened::from_args(&args(&["", "-x", "readme.md"])),
            Opened::default()
        );
    }
}
