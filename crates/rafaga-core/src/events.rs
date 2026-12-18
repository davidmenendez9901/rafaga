//! Typed events (plan.md §6b). The core emits them; each UI turns them into
//! native notifications and an in-app notification center.

use std::path::PathBuf;

use serde::Serialize;

use crate::db::Status;
use crate::error::Error;

/// Something the user may want to know about.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    /// A download was registered.
    #[serde(rename_all = "camelCase")]
    Added { id: i64 },
    /// Periodic progress (about once per second while running).
    #[serde(rename_all = "camelCase")]
    Progress {
        id: i64,
        downloaded: u64,
        total: Option<u64>,
        speed: f64,
        connections: usize,
    },
    /// Status changed (queued, downloading, paused, completed, failed).
    #[serde(rename_all = "camelCase")]
    StatusChanged { id: i64, status: Status },
    /// §6b "Download completed".
    #[serde(rename_all = "camelCase")]
    Completed { id: i64, file_path: PathBuf },
    /// §6b failures; `kind` selects the notification and its actions.
    #[serde(rename_all = "camelCase")]
    Failed {
        id: i64,
        kind: FailureKind,
        message: String,
    },
    /// §6b "Waiting for network" (in-app only by default).
    #[serde(rename_all = "camelCase")]
    WaitingForNetwork { id: i64 },
    /// §6b "Network restored, downloads resumed" (in-app only by default).
    #[serde(rename_all = "camelCase")]
    NetworkRestored { id: i64 },
    /// §6b "Queue finished": the last running download ended (completed or
    /// failed) and nothing is waiting. Not sent when the user paused it.
    #[serde(rename_all = "camelCase")]
    QueueFinished { completed: u32, failed: u32 },
    /// Data saver: the daily or monthly cap was reached; downloads wait in
    /// the queue until the next day/month or a higher cap.
    DataCapReached,
    /// A completed torrent shares with other peers (about every 5 s), or
    /// stopped sharing (`active: false`).
    #[serde(rename_all = "camelCase")]
    Seeding {
        id: i64,
        /// Bytes sent while seeding, in total.
        uploaded: u64,
        /// Bytes per second, sent.
        speed: f64,
        peers: usize,
        active: bool,
    },
    /// A download was removed from the list.
    #[serde(rename_all = "camelCase")]
    Removed { id: i64 },
}

/// Which §6b failure row applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    /// "Download failed (retries exhausted)" → Retry, Details.
    Generic,
    /// "Link expired, needs a new URL" → Paste new link.
    LinkExpired,
    /// "File changed on server (resume blocked)" → Restart, Delete.
    FileChanged,
    /// "Checksum mismatch" → Retry, Details.
    ChecksumMismatch,
    /// "Low disk space (download paused)" → Show in folder.
    LowDiskSpace,
    /// Telegram: the owner does not allow saving the file (hard rule 1);
    /// nothing to retry.
    Protected,
}

impl FailureKind {
    pub fn of(e: &Error) -> Self {
        match e {
            Error::LinkExpired(_) => FailureKind::LinkExpired,
            Error::ResumeBlocked(_) => FailureKind::FileChanged,
            Error::ChecksumMismatch { .. } => FailureKind::ChecksumMismatch,
            Error::InsufficientSpace { .. } => FailureKind::LowDiskSpace,
            Error::Protected => FailureKind::Protected,
            Error::Io(io) if io.kind() == std::io::ErrorKind::StorageFull => {
                FailureKind::LowDiskSpace
            }
            _ => FailureKind::Generic,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_with_type_tag() {
        let e = Event::Failed {
            id: 3,
            kind: FailureKind::LinkExpired,
            message: "x".into(),
        };
        let v = serde_json::to_string(&e).unwrap();
        assert!(v.contains("\"type\":\"failed\""), "{v}");
        assert!(v.contains("\"kind\":\"linkExpired\""), "{v}");
    }

    #[test]
    fn classifies_failures() {
        assert_eq!(
            FailureKind::of(&Error::LinkExpired(403)),
            FailureKind::LinkExpired
        );
        assert_eq!(
            FailureKind::of(&Error::ResumeBlocked("etag".into())),
            FailureKind::FileChanged
        );
        assert_eq!(
            FailureKind::of(&Error::InsufficientSpace {
                needed: 2,
                available: 1
            }),
            FailureKind::LowDiskSpace
        );
        assert_eq!(FailureKind::of(&Error::Status(500)), FailureKind::Generic);
    }
}
