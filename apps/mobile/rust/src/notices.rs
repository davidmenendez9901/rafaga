//! The in-app notification center's history (plan.md §6b). Kept in the
//! engine's database, written by the event tracker, because on Android a
//! download often finishes while only the background job is running and
//! Flutter is not.

use std::time::{SystemTime, UNIX_EPOCH};

use rafaga_core::Event;
use rafaga_core::db::Db;
use serde::{Deserialize, Serialize};

const KEY: &str = "mobile.notices";
/// Oldest notices drop off past this many.
pub const MAX: usize = 50;

/// One entry; `kind` uses the desktop's notice keys (`completed`, `failed`,
/// `linkExpired`, `fileChanged`, `checksumMismatch`, `lowDiskSpace`,
/// `waiting`, `restored`, `queueFinished`, `dataCap`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// The download, or 0 for queue-wide notices.
    pub id: i64,
    pub kind: String,
    /// File name, empty for queue-wide notices.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// `queueFinished` only.
    #[serde(default)]
    pub completed: u32,
    #[serde(default)]
    pub failed: u32,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The notice an event deserves, if any.
pub fn notice_for(event: &Event, db: &Db) -> Option<Notice> {
    let name = |id: i64| {
        db.get(id)
            .ok()
            .flatten()
            .and_then(|d| {
                d.file_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| format!("#{id}"))
    };
    let notice = |id: i64, kind: &str, detail: Option<String>| Notice {
        at: now_ms(),
        id,
        kind: kind.to_owned(),
        name: if id == 0 { String::new() } else { name(id) },
        detail,
        completed: 0,
        failed: 0,
    };
    match event {
        Event::Completed { id, .. } => Some(notice(*id, "completed", None)),
        Event::Failed { id, kind, message } => {
            let kind = match serde_json::to_value(kind).ok()?.as_str()? {
                "generic" => "failed".to_owned(),
                k => k.to_owned(),
            };
            Some(notice(*id, &kind, Some(message.clone())))
        }
        Event::WaitingForNetwork { id } => Some(notice(*id, "waiting", None)),
        Event::NetworkRestored { id } => Some(notice(*id, "restored", None)),
        Event::QueueFinished { completed, failed } => Some(Notice {
            completed: *completed,
            failed: *failed,
            ..notice(0, "queueFinished", None)
        }),
        Event::DataCapReached => Some(notice(0, "dataCap", None)),
        _ => None,
    }
}

/// Newest first.
pub fn load(db: &Db) -> Vec<Notice> {
    db.get_setting(KEY)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Adds a notice on top, skipping a repeat of the newest one (a connection
/// that keeps dropping says "waiting for network" once, not every retry).
pub fn record(db: &Db, n: Notice) {
    let mut all = load(db);
    if all
        .first()
        .is_some_and(|last| last.id == n.id && last.kind == n.kind && n.id != 0)
    {
        return;
    }
    all.insert(0, n);
    all.truncate(MAX);
    save(db, &all);
}

pub fn clear(db: &Db) {
    save(db, &[]);
}

fn save(db: &Db, all: &[Notice]) {
    match serde_json::to_string(all) {
        Ok(s) => {
            if let Err(e) = db.set_setting(KEY, &s) {
                tracing::warn!(error = %e, "could not save the notices");
            }
        }
        Err(e) => tracing::warn!(error = %e, "could not encode the notices"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rafaga_core::FailureKind;

    fn db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        (dir, db)
    }

    #[test]
    fn events_become_notices_with_desktop_keys() {
        let (_d, db) = db();
        let failed = Event::Failed {
            id: 7,
            kind: FailureKind::LinkExpired,
            message: "403".into(),
        };
        let n = notice_for(&failed, &db).unwrap();
        assert_eq!((n.kind.as_str(), n.name.as_str()), ("linkExpired", "#7"));
        assert_eq!(n.detail.as_deref(), Some("403"));
        let generic = Event::Failed {
            id: 7,
            kind: FailureKind::Generic,
            message: "x".into(),
        };
        assert_eq!(notice_for(&generic, &db).unwrap().kind, "failed");
        let q = notice_for(
            &Event::QueueFinished {
                completed: 3,
                failed: 1,
            },
            &db,
        )
        .unwrap();
        assert_eq!((q.id, q.completed, q.failed), (0, 3, 1));
        assert!(notice_for(&Event::Added { id: 1 }, &db).is_none());
    }

    #[test]
    fn history_is_newest_first_capped_and_skips_repeats() {
        let (_d, db) = db();
        let waiting = |id| notice_for(&Event::WaitingForNetwork { id }, &db).unwrap();
        record(&db, waiting(1));
        record(&db, waiting(1));
        assert_eq!(load(&db).len(), 1, "a repeat is skipped");
        for id in 2..=(MAX as i64 + 5) {
            record(&db, waiting(id));
        }
        let all = load(&db);
        assert_eq!(all.len(), MAX);
        assert_eq!(all[0].id, MAX as i64 + 5);
        clear(&db);
        assert!(load(&db).is_empty());
    }
}
