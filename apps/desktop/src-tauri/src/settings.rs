//! User settings stored in the core database's `settings` table.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rafaga_core::Category;
use rafaga_core::db::Db;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub download_dir: PathBuf,
    pub connections: usize,
    /// Downloads running at the same time (the rest wait in the queue).
    pub max_concurrent: usize,
    /// Start/pause the queue at set times.
    pub schedules: Vec<rafaga_core::schedule::ScheduleEntry>,
    /// Global speed limit in KiB/s; 0 = none.
    pub speed_limit_kib: u64,
    pub data_saver: DataSaverPrefs,
    /// Check for app updates automatically.
    pub auto_update: bool,
    /// "system", "light" or "dark".
    pub theme: String,
    /// "es" or "en"; empty means follow the system language.
    pub language: String,
    /// Native notifications on/off (the in-app center always records).
    pub notifications: bool,
    /// Per-event switches, quiet hours and grouping (plan.md §6b).
    pub notify: NotifyPrefs,
    /// Offer to add a link found in the clipboard when the window is focused.
    pub watch_clipboard: bool,
    /// Sleep or shut down when the queue finishes (one-shot: resets after it runs).
    pub on_queue_finish: crate::power::PowerAction,
    /// Sort new downloads into folders by file type.
    pub sort_by_type: bool,
    /// Custom folder per type; missing ones use `<download dir>/<Type>`.
    pub category_dirs: BTreeMap<Category, PathBuf>,
    /// The Safari onboarding sheet was shown (it opens once by itself).
    pub safari_onboarded: bool,
    /// Sharing completed torrents with other peers.
    pub seeding: SeedingPrefs,
}

/// When a completed torrent stops sharing (plan Sprint 13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SeedingPrefs {
    pub enabled: bool,
    /// Stop at this share ratio, in percent (100 = sent as much as received);
    /// 0 = no ratio limit.
    pub ratio_percent: u32,
    /// Stop after this many minutes of seeding; 0 = no time limit.
    pub minutes: u32,
}

impl Default for SeedingPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            ratio_percent: 100,
            minutes: 120,
        }
    }
}

/// Upper bounds for the seeding limits (ratio 100, 30 days).
pub const MAX_RATIO_PERCENT: u32 = 10_000;
pub const MAX_SEED_MINUTES: u32 = 30 * 24 * 60;

/// Which §6b events show a native notification, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotifyPrefs {
    pub completed: bool,
    pub failed: bool,
    pub link_expired: bool,
    pub file_changed: bool,
    pub checksum_mismatch: bool,
    pub low_disk_space: bool,
    /// "Waiting for network" / "network restored": in-app only by default.
    pub network: bool,
    /// "Queue finished".
    pub queue_finished: bool,
    /// Data saver cap reached.
    pub data_cap: bool,
    /// "App update available".
    pub update: bool,
    /// Skip native notifications while the Ráfaga window is focused.
    pub only_in_background: bool,
    /// Several completions close together become one summary.
    pub group_completed: bool,
    pub quiet_hours: bool,
    /// "HH:MM", local time.
    pub quiet_start: String,
    pub quiet_end: String,
}

impl Default for NotifyPrefs {
    fn default() -> Self {
        Self {
            completed: true,
            failed: true,
            link_expired: true,
            file_changed: true,
            checksum_mismatch: true,
            low_disk_space: true,
            network: false,
            queue_finished: true,
            data_cap: true,
            update: true,
            only_in_background: false,
            group_completed: true,
            quiet_hours: false,
            quiet_start: "22:00".into(),
            quiet_end: "08:00".into(),
        }
    }
}

/// Minutes since midnight for "HH:MM".
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Upper bound for speed limits (10 GiB/s): anything above means "none".
pub const MAX_LIMIT_KIB: u64 = 10 * 1024 * 1024;

/// Data saver (plan Sprint 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DataSaverPrefs {
    pub enabled: bool,
    /// Daily cap in MiB; 0 = none.
    pub daily_mb: u64,
    /// Monthly cap in MiB; 0 = none.
    pub monthly_mb: u64,
    /// Ask before adding a download bigger than this (MiB; 0 = never).
    pub warn_above_mb: u64,
    /// One download at a time when the connection is very slow.
    pub single_on_slow: bool,
}

impl Default for DataSaverPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            daily_mb: 0,
            monthly_mb: 0,
            warn_above_mb: 500,
            single_on_slow: true,
        }
    }
}

/// Schedule entries kept.
pub const MAX_SCHEDULES: usize = 20;

/// Upper bound for the "downloads at once" setting.
pub const MAX_CONCURRENT: usize = 10;

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            connections: rafaga_core::DEFAULT_CONNECTIONS,
            max_concurrent: rafaga_core::manager::DEFAULT_MAX_CONCURRENT,
            speed_limit_kib: 0,
            data_saver: DataSaverPrefs::default(),
            auto_update: true,
            schedules: Vec::new(),
            theme: "system".into(),
            language: String::new(),
            notifications: true,
            notify: NotifyPrefs::default(),
            watch_clipboard: true,
            sort_by_type: true,
            on_queue_finish: crate::power::PowerAction::Nothing,
            category_dirs: BTreeMap::new(),
            safari_onboarded: false,
            seeding: SeedingPrefs::default(),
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

    /// Target folder for each file type (empty when sorting is off).
    pub fn category_dirs(&self) -> Vec<(Category, PathBuf)> {
        if !self.sort_by_type {
            return Vec::new();
        }
        Category::ALL
            .into_iter()
            .map(|c| {
                let dir = self
                    .category_dirs
                    .get(&c)
                    .filter(|d| d.is_absolute())
                    .cloned()
                    .unwrap_or_else(|| self.download_dir.join(c.folder_name()));
                (c, dir)
            })
            .collect()
    }

    /// Clamps values coming from the UI.
    pub fn sanitized(mut self) -> Self {
        self.connections = self.connections.clamp(1, rafaga_core::MAX_CONNECTIONS);
        self.max_concurrent = self.max_concurrent.clamp(1, MAX_CONCURRENT);
        self.speed_limit_kib = self.speed_limit_kib.min(MAX_LIMIT_KIB);
        self.seeding.ratio_percent = self.seeding.ratio_percent.min(MAX_RATIO_PERCENT);
        self.seeding.minutes = self.seeding.minutes.min(MAX_SEED_MINUTES);
        self.schedules.truncate(MAX_SCHEDULES);
        for e in &mut self.schedules {
            e.minute = e.minute.min(rafaga_core::schedule::MINUTES_PER_DAY - 1);
        }
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = "system".into();
        }
        if !matches!(self.language.as_str(), "" | "es" | "en") {
            self.language = String::new();
        }
        let d = NotifyPrefs::default();
        if parse_hhmm(&self.notify.quiet_start).is_none() {
            self.notify.quiet_start = d.quiet_start;
        }
        if parse_hhmm(&self.notify.quiet_end).is_none() {
            self.notify.quiet_end = d.quiet_end;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_dirs_default_to_subfolders_and_honor_overrides() {
        // "/movies" is not absolute on Windows: it has no drive.
        let movies = PathBuf::from(if cfg!(windows) {
            r"C:\movies"
        } else {
            "/movies"
        });
        let mut s = Settings {
            download_dir: PathBuf::from("/d"),
            ..Default::default()
        };
        s.category_dirs.insert(Category::Video, movies.clone());
        s.category_dirs
            .insert(Category::Music, PathBuf::from("relative"));
        let dirs = s.category_dirs();
        let get = |c| dirs.iter().find(|(k, _)| *k == c).unwrap().1.clone();
        assert_eq!(get(Category::Video), movies);
        assert_eq!(get(Category::Music), PathBuf::from("/d/Music"));
        assert_eq!(get(Category::Archives), PathBuf::from("/d/Archives"));
        s.sort_by_type = false;
        assert!(s.category_dirs().is_empty());
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(json.contains("\"sortByType\":true"));
    }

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

    #[test]
    fn old_settings_json_still_loads() {
        let db = Db::open_in_memory().unwrap();
        db.set_setting(
            KEY,
            r#"{"downloadDir":"/tmp","connections":4,"theme":"dark","language":"es","notifications":true}"#,
        )
        .unwrap();
        let s = Settings::load(&db);
        assert_eq!(s.connections, 4);
        assert_eq!(s.notify, NotifyPrefs::default());
    }

    #[test]
    fn hhmm() {
        assert_eq!(parse_hhmm("22:30"), Some(22 * 60 + 30));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("x"), None);
    }
}
