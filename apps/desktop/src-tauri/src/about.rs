//! What Settings → About opens: the license and the library notices that ship
//! with the app, its source code and its privacy policy.

use serde::Deserialize;
use tauri::Manager as _;
use tauri_plugin_opener::OpenerExt;

const SOURCE: &str = "https://github.com/davidmenendez9901/rafaga";
const PRIVACY: &str = "https://davidmenendez9901.github.io/rafaga/privacy/";
/// Heading anchor of the Spanish half of the page.
const PRIVACY_ES: &str = "#pol%C3%ADtica-de-privacidad--r%C3%A1faga";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Page {
    GplText,
    Libraries,
    Source,
    Privacy,
}

impl Page {
    /// The file the bundle ships for it (`tauri.bundle.conf.json`).
    fn file(self) -> Option<&'static str> {
        match self {
            Self::GplText => Some("LICENSE.txt"),
            Self::Libraries => Some("THIRD-PARTY.txt"),
            Self::Source | Self::Privacy => None,
        }
    }

    fn url(self, lang: &str) -> Option<String> {
        match self {
            // Builds without the bundle's files (plain `cargo run`).
            Self::GplText => Some(format!("{SOURCE}/blob/main/LICENSE")),
            Self::Libraries => None,
            Self::Source => Some(SOURCE.into()),
            Self::Privacy if lang.starts_with("es") => Some(format!("{PRIVACY}{PRIVACY_ES}")),
            Self::Privacy => Some(PRIVACY.into()),
        }
    }
}

#[tauri::command]
pub fn open_about(app: tauri::AppHandle, page: Page, lang: String) -> Result<(), String> {
    if let Some(name) = page.file() {
        let path = app
            .path()
            .resource_dir()
            .map_err(|e| e.to_string())?
            .join(name);
        if path.is_file() {
            return app
                .opener()
                .open_path(path.to_string_lossy(), None::<&str>)
                .map_err(|e| e.to_string());
        }
    }
    let url = page
        .url(&lang)
        .ok_or("this build does not include the file")?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_ships_every_file_it_opens() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.bundle.conf.json")).unwrap();
        let shipped: Vec<_> = conf["bundle"]["resources"]
            .as_object()
            .unwrap()
            .values()
            .collect();
        for page in [Page::GplText, Page::Libraries] {
            assert!(shipped.iter().any(|f| f.as_str() == page.file()));
        }
    }

    #[test]
    fn the_privacy_page_opens_in_the_language_of_the_app() {
        // The anchor is generated from the heading: it must still be there.
        let html = include_str!("../../../../site/privacy/index.html");
        assert!(html.contains(r#"id="política-de-privacidad--ráfaga""#));
        assert!(Page::Privacy.url("es").unwrap().ends_with(PRIVACY_ES));
        assert_eq!(Page::Privacy.url("en").unwrap(), PRIVACY);
    }
}
