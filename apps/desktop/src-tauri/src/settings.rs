//! User settings stored in the core database's `settings` table.

use std::path::PathBuf;

use rafaga_core::db::Db;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub download_dir: PathBuf,
    pub connections: usize,
    /// "system", "light" or "dark".
    pub theme: String,
    /// "es" or "en"; empty means follow the system language.
    pub language: String,
    /// Native notifications on/off (the in-app center always records).
    pub notifications: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            connections: 8,
            theme: "system".into(),
            language: String::new(),
            notifications: true,
        }
    }
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
}

const KEY: &str = "desktop.settings";

impl Settings {
    pub fn load(db: &Db) -> Self {
        db.get_setting(KEY)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, db: &Db) -> rafaga_core::Result<()> {
        let json = serde_json::to_string(self).expect("settings serialize");
        Ok(db.set_setting(KEY, &json)?)
    }

    /// Clamps values coming from the UI.
    pub fn sanitized(mut self) -> Self {
        self.connections = self.connections.clamp(1, rafaga_core::MAX_CONNECTIONS);
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = "system".into();
        }
        if !matches!(self.language.as_str(), "" | "es" | "en") {
            self.language = String::new();
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_sanitize() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(Settings::load(&db), Settings::default());
        let s = Settings {
            connections: 99,
            theme: "neon".into(),
            language: "fr".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.connections, 16);
        assert_eq!(s.theme, "system");
        assert_eq!(s.language, "");
        s.save(&db).unwrap();
        assert_eq!(Settings::load(&db), s);
    }
}
