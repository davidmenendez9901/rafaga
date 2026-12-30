//! SQLite state: downloads, segments, settings. Forward-only migrations keyed
//! on `PRAGMA user_version`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

/// Ordered migrations. Never edit a released entry; append a new one.
const MIGRATIONS: &[&str] = &[
    // 1 — initial schema
    "CREATE TABLE downloads (
        id              INTEGER PRIMARY KEY,
        url             TEXT    NOT NULL,
        file_path       TEXT    NOT NULL,
        total_size      INTEGER,
        accepts_ranges  INTEGER NOT NULL,
        etag            TEXT,
        last_modified   TEXT,
        status          TEXT    NOT NULL,
        error           TEXT,
        created_at      INTEGER NOT NULL,
        updated_at      INTEGER NOT NULL
    );
    CREATE TABLE segments (
        id           INTEGER PRIMARY KEY,
        download_id  INTEGER NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
        start        INTEGER NOT NULL,
        end          INTEGER,
        downloaded   INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX segments_download ON segments(download_id);
    CREATE TABLE settings (
        key    TEXT PRIMARY KEY,
        value  TEXT NOT NULL
    );",
    // 2 — optional checksum verification
    "ALTER TABLE downloads ADD COLUMN checksum_algo TEXT;
     ALTER TABLE downloads ADD COLUMN checksum_hex TEXT;",
    // 3 — per-download request headers (cleared when the download completes)
    "ALTER TABLE downloads ADD COLUMN referer TEXT;
     ALTER TABLE downloads ADD COLUMN user_agent TEXT;
     ALTER TABLE downloads ADD COLUMN cookies TEXT;",
    // 4 — queue: priority (-1 low, 0 normal, 1 high) and user order
    "ALTER TABLE downloads ADD COLUMN priority INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE downloads ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
     UPDATE downloads SET position = id;",
    // 5 — per-download speed limit in bytes per second (0 = none)
    "ALTER TABLE downloads ADD COLUMN speed_limit INTEGER NOT NULL DEFAULT 0;",
    // 6 — data saver: bytes received per local day ("YYYY-MM-DD")
    "CREATE TABLE usage (
        day    TEXT PRIMARY KEY,
        bytes  INTEGER NOT NULL
    );",
    // 7 — torrents: a download of kind 'torrent' plus what is needed to
    // resume it (the .torrent bytes, or the magnet until metadata arrives).
    // Progress uses the download's single segment.
    "ALTER TABLE downloads ADD COLUMN kind TEXT NOT NULL DEFAULT 'http';
     CREATE TABLE torrents (
        download_id  INTEGER PRIMARY KEY REFERENCES downloads(id) ON DELETE CASCADE,
        info_hash    TEXT NOT NULL,
        metainfo     BLOB,
        magnet       TEXT,
        only_files   TEXT
     );",
    // 8 — seeding after completion: bytes sent so far, time spent seeding,
    // and whether seeding is over (limit reached or stopped by the user).
    "ALTER TABLE torrents ADD COLUMN uploaded INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE torrents ADD COLUMN seeded_secs INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE torrents ADD COLUMN seed_done INTEGER NOT NULL DEFAULT 0;",
    // 9 — per-file view: download the selected files one after another, and
    // the verified bytes of each file (comma-separated, torrent order) as of
    // the last run, shown while the torrent is not running.
    "ALTER TABLE torrents ADD COLUMN sequential INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE torrents ADD COLUMN file_progress TEXT;",
];

/// What protocol a download uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Http,
    Torrent,
    Telegram,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Http => "http",
            Kind::Torrent => "torrent",
            Kind::Telegram => "telegram",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "torrent" => Kind::Torrent,
            "telegram" => Kind::Telegram,
            _ => Kind::Http,
        }
    }
}

/// A new torrent: the download row is created from these.
#[derive(Debug, Clone)]
pub struct NewTorrent {
    /// Magnet link, or a description of the .torrent source (shown as the URL).
    pub url: String,
    /// Download folder joined with the torrent's name (magnet `dn`, .torrent
    /// name, or the info hash). Becomes the real root (the file, or the
    /// folder of a multi-file torrent) once the metadata is known.
    pub file_path: PathBuf,
    pub info_hash: String,
    /// `.torrent` contents; `None` for a magnet whose metadata is not known yet.
    pub metainfo: Option<Vec<u8>>,
    pub magnet: Option<String>,
    /// Total size of the selected files, when known.
    pub total_size: Option<u64>,
    /// Selected file indices; `None` = all.
    pub only_files: Option<Vec<usize>>,
}

/// Seeding state of a completed torrent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeedState {
    /// Bytes sent to other peers while seeding (also across restarts).
    pub uploaded: u64,
    pub seeded_secs: u64,
    /// Seeding is over: a limit was reached or the user stopped it.
    pub done: bool,
}

/// What `rafaga-torrent` needs to resume a torrent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentRecord {
    pub download_id: i64,
    pub info_hash: String,
    pub metainfo: Option<Vec<u8>>,
    pub magnet: Option<String>,
    pub only_files: Option<Vec<usize>>,
    pub seed: SeedState,
    /// Download the selected files one after another, in name order.
    pub sequential: bool,
    /// Verified bytes of each file (torrent order) as of the last run.
    pub file_progress: Option<Vec<u64>>,
}

/// Queue priority. Higher runs first; ties keep the user's order.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

impl Priority {
    fn to_i64(self) -> i64 {
        match self {
            Priority::Low => -1,
            Priority::Normal => 0,
            Priority::High => 1,
        }
    }

    fn from_i64(v: i64) -> Self {
        match v {
            i64::MIN..=-1 => Priority::Low,
            0 => Priority::Normal,
            _ => Priority::High,
        }
    }
}

/// Lifecycle state of a download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Downloading => "downloading",
            Status::Paused => "paused",
            Status::Completed => "completed",
            Status::Failed => "failed",
        }
    }

    fn parse(s: &str) -> rusqlite::Result<Self> {
        Ok(match s {
            "queued" => Status::Queued,
            "downloading" => Status::Downloading,
            "paused" => Status::Paused,
            "completed" => Status::Completed,
            "failed" => Status::Failed,
            other => {
                return Err(rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    format!("unknown status {other}").into(),
                ));
            }
        })
    }
}

/// A download row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub id: i64,
    pub url: String,
    pub file_path: PathBuf,
    pub total_size: Option<u64>,
    pub accepts_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub status: Status,
    pub error: Option<String>,
    /// Expected checksum, verified after completion.
    pub checksum: Option<Checksum>,
    /// Extra request headers (from the browser extension or the user).
    pub request: RequestOptions,
    pub priority: Priority,
    /// Place in the user's order (smaller first).
    pub position: i64,
    /// Own speed limit in bytes per second; 0 = none.
    pub speed_limit: u64,
    pub kind: Kind,
}

/// Per-download request headers. Cookies may hold a login session: they stay
/// on this device and are erased when the download completes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestOptions {
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    /// `Cookie` header value (`a=1; b=2`).
    pub cookies: Option<String>,
}

/// Supported checksum algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumAlgo {
    Sha256,
    Md5,
}

impl ChecksumAlgo {
    pub fn as_str(self) -> &'static str {
        match self {
            ChecksumAlgo::Sha256 => "sha256",
            ChecksumAlgo::Md5 => "md5",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "sha256" => Some(ChecksumAlgo::Sha256),
            "md5" => Some(ChecksumAlgo::Md5),
            _ => None,
        }
    }
}

/// An expected checksum (lowercase hex).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checksum {
    pub algo: ChecksumAlgo,
    pub hex: String,
}

/// Fields needed to create a download.
#[derive(Debug, Clone)]
pub struct NewDownload {
    pub url: String,
    pub file_path: PathBuf,
    pub total_size: Option<u64>,
    pub accepts_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub checksum: Option<Checksum>,
    pub request: RequestOptions,
}

/// A byte range of a download. `end` is inclusive; `None` when the size is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub id: i64,
    pub start: u64,
    pub end: Option<u64>,
    /// Bytes from `start` that are durably on disk.
    pub downloaded: u64,
}

/// Thread-safe handle to the state database.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Opens (or creates) the database at `path` and runs pending migrations.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        Self::init(Connection::open(path)?)
    }

    /// In-memory database (tests).
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> rusqlite::Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        // FULL: a progress row is never durable before the data it describes.
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Current schema version.
    pub fn schema_version(&self) -> rusqlite::Result<u32> {
        self.conn()
            .pragma_query_value(None, "user_version", |r| r.get(0))
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Inserts a download with a single segment covering the whole file.
    /// Inserts a download of another protocol that still uses segments
    /// (Telegram): same as [`Db::insert_download`] plus its kind.
    pub fn insert_download_of(&self, kind: Kind, d: &NewDownload) -> rusqlite::Result<i64> {
        let id = self.insert_download(d)?;
        self.conn().execute(
            "UPDATE downloads SET kind = ?2 WHERE id = ?1",
            params![id, kind.as_str()],
        )?;
        Ok(id)
    }

    pub fn insert_download(&self, d: &NewDownload) -> rusqlite::Result<i64> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let now = now();
        tx.execute(
            "INSERT INTO downloads (url, file_path, total_size, accepts_ranges, etag,
                 last_modified, status, created_at, updated_at, checksum_algo, checksum_hex,
                 referer, user_agent, cookies, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, ?10, ?11, ?12, ?13,
                 (SELECT COALESCE(MAX(position), 0) + 1 FROM downloads))",
            params![
                d.url,
                d.file_path.to_string_lossy(),
                d.total_size.map(to_i64),
                d.accepts_ranges,
                d.etag,
                d.last_modified,
                Status::Queued.as_str(),
                now,
                d.checksum.as_ref().map(|c| c.algo.as_str()),
                d.checksum.as_ref().map(|c| c.hex.to_ascii_lowercase()),
                d.request.referer,
                d.request.user_agent,
                d.request.cookies,
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO segments (download_id, start, end, downloaded) VALUES (?1, 0, ?2, 0)",
            params![id, d.total_size.and_then(|s| s.checked_sub(1)).map(to_i64)],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Inserts a torrent (download row, one progress segment, torrent row).
    pub fn insert_torrent(&self, t: &NewTorrent) -> rusqlite::Result<i64> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let now = now();
        tx.execute(
            "INSERT INTO downloads (url, file_path, total_size, accepts_ranges, status,
                 created_at, updated_at, kind, position)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?5, 'torrent',
                 (SELECT COALESCE(MAX(position), 0) + 1 FROM downloads))",
            params![
                t.url,
                t.file_path.to_string_lossy(),
                t.total_size.map(to_i64),
                Status::Queued.as_str(),
                now,
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO segments (download_id, start, end, downloaded) VALUES (?1, 0, ?2, 0)",
            params![id, t.total_size.and_then(|s| s.checked_sub(1)).map(to_i64)],
        )?;
        tx.execute(
            "INSERT INTO torrents (download_id, info_hash, metainfo, magnet, only_files)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                t.info_hash.to_ascii_lowercase(),
                t.metainfo,
                t.magnet,
                t.only_files.as_ref().map(|f| join_ids(f)),
            ],
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn torrent(&self, download_id: i64) -> rusqlite::Result<Option<TorrentRecord>> {
        self.conn()
            .query_row(
                "SELECT download_id, info_hash, metainfo, magnet, only_files,
                        uploaded, seeded_secs, seed_done, sequential, file_progress
                 FROM torrents WHERE download_id = ?1",
                [download_id],
                |r| {
                    Ok(TorrentRecord {
                        download_id: r.get(0)?,
                        info_hash: r.get(1)?,
                        metainfo: r.get(2)?,
                        magnet: r.get(3)?,
                        only_files: r.get::<_, Option<String>>(4)?.map(|s| split_ids(&s)),
                        seed: SeedState {
                            uploaded: from_i64(r.get(5)?),
                            seeded_secs: from_i64(r.get(6)?),
                            done: r.get(7)?,
                        },
                        sequential: r.get(8)?,
                        file_progress: r
                            .get::<_, Option<String>>(9)?
                            .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect()),
                    })
                },
            )
            .optional()
    }

    /// The download already in the list for this info hash, if any.
    pub fn torrent_by_hash(&self, info_hash: &str) -> rusqlite::Result<Option<i64>> {
        self.conn()
            .query_row(
                "SELECT download_id FROM torrents WHERE info_hash = ?1",
                [info_hash.to_ascii_lowercase()],
                |r| r.get(0),
            )
            .optional()
    }

    /// Metadata arrived (magnet) or the selection changed: stores the
    /// metainfo, the torrent's root path and the selected size.
    pub fn set_torrent_metainfo(
        &self,
        download_id: i64,
        metainfo: &[u8],
        file_path: &Path,
        total_size: u64,
    ) -> rusqlite::Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE torrents SET metainfo = ?2 WHERE download_id = ?1",
            params![download_id, metainfo],
        )?;
        tx.execute(
            "UPDATE downloads SET total_size = ?2, file_path = ?3, updated_at = ?4 WHERE id = ?1",
            params![
                download_id,
                to_i64(total_size),
                file_path.to_string_lossy(),
                now()
            ],
        )?;
        tx.execute(
            "UPDATE segments SET end = ?2 WHERE download_id = ?1",
            params![download_id, total_size.checked_sub(1).map(to_i64)],
        )?;
        tx.commit()
    }

    /// The user changed which files to download: stores the selection
    /// (`None` = all), the selected size and the verified bytes of it.
    pub fn set_torrent_selection(
        &self,
        download_id: i64,
        only_files: Option<&[usize]>,
        total_size: u64,
        downloaded: u64,
    ) -> rusqlite::Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE torrents SET only_files = ?2 WHERE download_id = ?1",
            params![download_id, only_files.map(join_ids)],
        )?;
        tx.execute(
            "UPDATE downloads SET total_size = ?2, updated_at = ?3 WHERE id = ?1",
            params![download_id, to_i64(total_size), now()],
        )?;
        tx.execute(
            "UPDATE segments SET end = ?2, downloaded = ?3 WHERE download_id = ?1",
            params![
                download_id,
                total_size.checked_sub(1).map(to_i64),
                to_i64(downloaded.min(total_size))
            ],
        )?;
        tx.commit()
    }

    pub fn set_torrent_sequential(&self, download_id: i64, on: bool) -> rusqlite::Result<()> {
        self.conn().execute(
            "UPDATE torrents SET sequential = ?2 WHERE download_id = ?1",
            params![download_id, on],
        )?;
        Ok(())
    }

    /// Verified bytes of each file, in torrent order.
    pub fn set_torrent_file_progress(
        &self,
        download_id: i64,
        bytes: &[u64],
    ) -> rusqlite::Result<()> {
        let text = bytes
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        self.conn().execute(
            "UPDATE torrents SET file_progress = ?2 WHERE download_id = ?1",
            params![download_id, text],
        )?;
        Ok(())
    }

    /// Stores seeding progress (cumulative).
    pub fn set_seed_state(&self, download_id: i64, seed: SeedState) -> rusqlite::Result<()> {
        self.conn().execute(
            "UPDATE torrents SET uploaded = ?2, seeded_secs = ?3, seed_done = ?4
             WHERE download_id = ?1",
            params![
                download_id,
                to_i64(seed.uploaded),
                to_i64(seed.seeded_secs),
                seed.done
            ],
        )?;
        Ok(())
    }

    /// Completed torrents whose seeding is not over (to resume at launch).
    pub fn torrents_to_seed(&self) -> rusqlite::Result<Vec<i64>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT t.download_id FROM torrents t JOIN downloads d ON d.id = t.download_id
             WHERE d.status = 'completed' AND t.seed_done = 0 ORDER BY d.position",
        )?;
        stmt.query_map([], |r| r.get(0))?.collect()
    }

    /// Torrent progress (bytes of the selected files that are verified).
    pub fn set_torrent_progress(&self, download_id: i64, bytes: u64) -> rusqlite::Result<()> {
        self.conn().execute(
            "UPDATE segments SET downloaded = ?2 WHERE download_id = ?1",
            params![download_id, to_i64(bytes)],
        )?;
        Ok(())
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Download>> {
        self.conn()
            .query_row(
                &format!("SELECT {DOWNLOAD_COLS} FROM downloads WHERE id = ?1"),
                [id],
                row_to_download,
            )
            .optional()
    }

    pub fn list(&self) -> rusqlite::Result<Vec<Download>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {DOWNLOAD_COLS} FROM downloads ORDER BY position, id"
        ))?;
        stmt.query_map([], row_to_download)?.collect()
    }

    pub fn segments(&self, download_id: i64) -> rusqlite::Result<Vec<Segment>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT id, start, end, downloaded FROM segments WHERE download_id = ?1 ORDER BY start",
        )?;
        stmt.query_map([download_id], |r| {
            Ok(Segment {
                id: r.get(0)?,
                start: from_i64(r.get(1)?),
                end: r.get::<_, Option<i64>>(2)?.map(from_i64),
                downloaded: from_i64(r.get(3)?),
            })
        })?
        .collect()
    }

    /// Total bytes durably downloaded.
    pub fn downloaded(&self, download_id: i64) -> rusqlite::Result<u64> {
        Ok(self
            .segments(download_id)?
            .iter()
            .map(|s| s.downloaded)
            .sum())
    }

    /// Records progress of a segment. Call only after the data is synced to disk.
    pub fn set_segment_progress(&self, segment_id: i64, downloaded: u64) -> rusqlite::Result<()> {
        self.conn().execute(
            "UPDATE segments SET downloaded = ?2 WHERE id = ?1",
            params![segment_id, to_i64(downloaded)],
        )?;
        Ok(())
    }

    /// Replaces all segments with one segment at zero progress (restart from
    /// scratch, e.g. the server no longer supports resume).
    pub fn reset_progress(&self, download_id: i64) -> rusqlite::Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let total: Option<i64> = tx.query_row(
            "SELECT total_size FROM downloads WHERE id = ?1",
            [download_id],
            |r| r.get(0),
        )?;
        tx.execute("DELETE FROM segments WHERE download_id = ?1", [download_id])?;
        tx.execute(
            "INSERT INTO segments (download_id, start, end, downloaded) VALUES (?1, 0, ?2, 0)",
            params![download_id, total.and_then(|t| t.checked_sub(1))],
        )?;
        tx.commit()
    }

    /// Splits a segment: `segment_id` now ends at `new_end` (inclusive) and a new
    /// segment `[new_end + 1, old_end]` is created. Returns the new segment id.
    pub fn split_segment(
        &self,
        download_id: i64,
        segment_id: i64,
        new_end: u64,
        old_end: u64,
    ) -> rusqlite::Result<i64> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE segments SET end = ?2 WHERE id = ?1",
            params![segment_id, to_i64(new_end)],
        )?;
        tx.execute(
            "INSERT INTO segments (download_id, start, end, downloaded) VALUES (?1, ?2, ?3, 0)",
            params![download_id, to_i64(new_end + 1), to_i64(old_end)],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// Records progress of several segments atomically. Call only after the data is synced.
    pub fn persist_progress(&self, progress: &[(i64, u64)]) -> rusqlite::Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare("UPDATE segments SET downloaded = ?2 WHERE id = ?1")?;
            for (id, downloaded) in progress {
                stmt.execute(params![id, to_i64(*downloaded)])?;
            }
        }
        tx.commit()
    }

    /// Updates size and validators after a new probe, and rewrites the single segment end.
    pub fn update_remote_info(
        &self,
        id: i64,
        total_size: Option<u64>,
        accepts_ranges: bool,
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> rusqlite::Result<()> {
        let conn = self.conn();
        conn.execute(
            "UPDATE downloads SET total_size = ?2, accepts_ranges = ?3, etag = ?4,
                 last_modified = ?5, updated_at = ?6 WHERE id = ?1",
            params![
                id,
                total_size.map(to_i64),
                accepts_ranges,
                etag,
                last_modified,
                now()
            ],
        )?;
        Ok(())
    }

    /// Points a download at a new URL (expired link refreshed) with fresh validators.
    pub fn set_url(
        &self,
        id: i64,
        url: &str,
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> rusqlite::Result<()> {
        self.conn().execute(
            "UPDATE downloads SET url = ?2, etag = ?3, last_modified = ?4, updated_at = ?5
             WHERE id = ?1",
            params![id, url, etag, last_modified, now()],
        )?;
        Ok(())
    }

    /// Erases stored cookies (privacy: once a download is done they are not needed).
    pub fn clear_cookies(&self, id: i64) -> rusqlite::Result<()> {
        self.conn()
            .execute("UPDATE downloads SET cookies = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_status(&self, id: i64, status: Status, error: Option<&str>) -> rusqlite::Result<()> {
        self.conn().execute(
            "UPDATE downloads SET status = ?2, error = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, status.as_str(), error, now()],
        )?;
        Ok(())
    }

    pub fn set_priority(&self, id: i64, priority: Priority) -> rusqlite::Result<bool> {
        Ok(self.conn().execute(
            "UPDATE downloads SET priority = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, priority.to_i64(), now()],
        )? > 0)
    }

    pub fn set_speed_limit(&self, id: i64, bytes_per_sec: u64) -> rusqlite::Result<bool> {
        Ok(self.conn().execute(
            "UPDATE downloads SET speed_limit = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, to_i64(bytes_per_sec), now()],
        )? > 0)
    }

    /// Puts the given downloads first, in this order; the rest keep their
    /// relative order after them.
    pub fn reorder(&self, ids: &[i64]) -> rusqlite::Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let rest: Vec<i64> = {
            let mut stmt = tx.prepare("SELECT id FROM downloads ORDER BY position, id")?;
            stmt.query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>()?
                .into_iter()
                .filter(|id| !ids.contains(id))
                .collect()
        };
        {
            let mut stmt = tx.prepare("UPDATE downloads SET position = ?2 WHERE id = ?1")?;
            for (pos, id) in ids.iter().chain(rest.iter()).enumerate() {
                stmt.execute(params![id, pos as i64 + 1])?;
            }
        }
        tx.commit()
    }

    pub fn status(&self, id: i64) -> rusqlite::Result<Option<Status>> {
        self.conn()
            .query_row("SELECT status FROM downloads WHERE id = ?1", [id], |r| {
                Status::parse(&r.get::<_, String>(0)?)
            })
            .optional()
    }

    /// Whether another download already targets `path`.
    pub fn path_in_use(&self, path: &Path) -> rusqlite::Result<bool> {
        self.conn().query_row(
            "SELECT EXISTS(SELECT 1 FROM downloads WHERE file_path = ?1)",
            [path.to_string_lossy()],
            |r| r.get(0),
        )
    }

    /// Points a download at another file, for when the app's folder moved
    /// (iOS gives an app a new container path on reinstall and on updates).
    pub fn set_file_path(&self, id: i64, path: &Path) -> rusqlite::Result<()> {
        self.conn().execute(
            "UPDATE downloads SET file_path = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, path.to_string_lossy(), now()],
        )?;
        Ok(())
    }

    /// Deletes a download and its segments. Returns whether it existed.
    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        Ok(self
            .conn()
            .execute("DELETE FROM downloads WHERE id = ?1", [id])?
            > 0)
    }

    /// Adds received bytes to a day's total.
    pub fn add_usage(&self, day: &str, bytes: u64) -> rusqlite::Result<()> {
        self.conn().execute(
            "INSERT INTO usage (day, bytes) VALUES (?1, ?2)
             ON CONFLICT(day) DO UPDATE SET bytes = bytes + excluded.bytes",
            params![day, to_i64(bytes)],
        )?;
        Ok(())
    }

    /// Bytes received on days starting with `prefix` ("2026-12-18" or "2026-12-").
    pub fn usage(&self, prefix: &str) -> rusqlite::Result<u64> {
        let total: Option<i64> = self.conn().query_row(
            "SELECT SUM(bytes) FROM usage WHERE substr(day, 1, length(?1)) = ?1",
            [prefix],
            |r| r.get(0),
        )?;
        Ok(from_i64(total.unwrap_or(0)))
    }

    pub fn get_setting(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.conn()
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.conn().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }
}

const DOWNLOAD_COLS: &str = "id, url, file_path, total_size, accepts_ranges, etag, \
     last_modified, status, error, checksum_algo, checksum_hex, referer, user_agent, cookies, \
     priority, position, speed_limit, kind";

fn row_to_download(r: &rusqlite::Row<'_>) -> rusqlite::Result<Download> {
    Ok(Download {
        id: r.get(0)?,
        url: r.get(1)?,
        file_path: PathBuf::from(r.get::<_, String>(2)?),
        total_size: r.get::<_, Option<i64>>(3)?.map(from_i64),
        accepts_ranges: r.get(4)?,
        etag: r.get(5)?,
        last_modified: r.get(6)?,
        status: Status::parse(&r.get::<_, String>(7)?)?,
        error: r.get(8)?,
        checksum: match (
            r.get::<_, Option<String>>(9)?,
            r.get::<_, Option<String>>(10)?,
        ) {
            (Some(algo), Some(hex)) => {
                ChecksumAlgo::parse(&algo).map(|algo| Checksum { algo, hex })
            }
            _ => None,
        },
        request: RequestOptions {
            referer: r.get(11)?,
            user_agent: r.get(12)?,
            cookies: r.get(13)?,
        },
        priority: Priority::from_i64(r.get(14)?),
        position: r.get(15)?,
        speed_limit: from_i64(r.get(16)?),
        kind: Kind::parse(&r.get::<_, String>(17)?),
    })
}

fn join_ids(ids: &[usize]) -> String {
    ids.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn split_ids(s: &str) -> Vec<usize> {
    s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn from_i64(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_order_and_priority() {
        let db = Db::open_in_memory().unwrap();
        let a = db.insert_download(&sample("/t/a")).unwrap();
        let b = db.insert_download(&sample("/t/b")).unwrap();
        let c = db.insert_download(&sample("/t/c")).unwrap();
        let order = |db: &Db| db.list().unwrap().iter().map(|d| d.id).collect::<Vec<_>>();
        assert_eq!(order(&db), [a, b, c]);
        db.reorder(&[c, a]).unwrap();
        assert_eq!(order(&db), [c, a, b]);
        assert!(db.set_priority(b, Priority::High).unwrap());
        assert_eq!(db.get(b).unwrap().unwrap().priority, Priority::High);
        assert_eq!(db.get(a).unwrap().unwrap().priority, Priority::Normal);
        let d = db.insert_download(&sample("/t/d")).unwrap();
        assert_eq!(order(&db), [c, a, b, d]);
    }

    fn sample(path: &str) -> NewDownload {
        NewDownload {
            url: "http://example.com/a.bin".into(),
            file_path: PathBuf::from(path),
            total_size: Some(100),
            accepts_ranges: true,
            etag: Some("\"x\"".into()),
            last_modified: None,
            checksum: None,
            request: RequestOptions::default(),
        }
    }

    #[test]
    fn migrates_to_latest() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap() as usize, MIGRATIONS.len());
    }

    #[test]
    fn reopening_file_db_keeps_data_and_version() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("state.db");
        let id = Db::open(&path)
            .unwrap()
            .insert_download(&sample("/tmp/a"))
            .unwrap();
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap() as usize, MIGRATIONS.len());
        assert_eq!(db.get(id).unwrap().unwrap().url, "http://example.com/a.bin");
    }

    #[test]
    fn upgrades_from_older_version() {
        // A database at version 0 (fresh file) is migrated forward on open.
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("old.db");
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE unrelated (x INTEGER);")
            .unwrap();
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap() as usize, MIGRATIONS.len());
    }

    #[test]
    fn download_crud_and_segments() {
        let db = Db::open_in_memory().unwrap();
        let id = db.insert_download(&sample("/tmp/a")).unwrap();
        let d = db.get(id).unwrap().unwrap();
        assert_eq!(d.status, Status::Queued);
        assert_eq!(d.total_size, Some(100));

        let segs = db.segments(id).unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!((segs[0].start, segs[0].end), (0, Some(99)));

        db.set_segment_progress(segs[0].id, 40).unwrap();
        assert_eq!(db.downloaded(id).unwrap(), 40);
        db.reset_progress(id).unwrap();
        assert_eq!(db.downloaded(id).unwrap(), 0);

        db.set_status(id, Status::Failed, Some("boom")).unwrap();
        let d = db.get(id).unwrap().unwrap();
        assert_eq!(
            (d.status, d.error.as_deref()),
            (Status::Failed, Some("boom"))
        );

        assert!(db.path_in_use(Path::new("/tmp/a")).unwrap());
        assert!(db.delete(id).unwrap());
        assert!(db.get(id).unwrap().is_none());
        assert!(db.segments(id).unwrap().is_empty(), "segments cascade");
    }

    #[test]
    fn split_and_persist_segments() {
        let db = Db::open_in_memory().unwrap();
        let id = db.insert_download(&sample("/tmp/a")).unwrap();
        let first = db.segments(id).unwrap()[0].id;
        let second = db.split_segment(id, first, 49, 99).unwrap();
        db.persist_progress(&[(first, 10), (second, 5)]).unwrap();
        let segs = db.segments(id).unwrap();
        assert_eq!(
            segs.iter()
                .map(|s| (s.start, s.end, s.downloaded))
                .collect::<Vec<_>>(),
            vec![(0, Some(49), 10), (50, Some(99), 5)]
        );
        db.reset_progress(id).unwrap();
        let segs = db.segments(id).unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(
            (segs[0].start, segs[0].end, segs[0].downloaded),
            (0, Some(99), 0)
        );
    }

    #[test]
    fn stores_checksum() {
        let db = Db::open_in_memory().unwrap();
        let mut d = sample("/tmp/c");
        d.checksum = Some(Checksum {
            algo: ChecksumAlgo::Sha256,
            hex: "ABCD".into(),
        });
        let id = db.insert_download(&d).unwrap();
        let c = db.get(id).unwrap().unwrap().checksum.unwrap();
        assert_eq!((c.algo, c.hex.as_str()), (ChecksumAlgo::Sha256, "abcd"));
    }

    #[test]
    fn request_options_and_url_refresh() {
        let db = Db::open_in_memory().unwrap();
        let mut d = sample("/tmp/r");
        d.request = RequestOptions {
            referer: Some("https://site/page".into()),
            user_agent: Some("UA/1".into()),
            cookies: Some("session=abc".into()),
        };
        let id = db.insert_download(&d).unwrap();
        assert_eq!(db.get(id).unwrap().unwrap().request, d.request);
        db.clear_cookies(id).unwrap();
        db.set_url(id, "http://new/url", Some("\"e2\""), None)
            .unwrap();
        let got = db.get(id).unwrap().unwrap();
        assert_eq!(got.request.cookies, None);
        assert_eq!(got.request.referer.as_deref(), Some("https://site/page"));
        assert_eq!(got.url, "http://new/url");
        assert_eq!(got.etag.as_deref(), Some("\"e2\""));
    }

    #[test]
    fn settings_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_setting("k").unwrap(), None);
        db.set_setting("k", "1").unwrap();
        db.set_setting("k", "2").unwrap();
        assert_eq!(db.get_setting("k").unwrap().as_deref(), Some("2"));
    }

    #[test]
    fn seeding_state_survives_and_selects_torrents_to_seed() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .insert_torrent(&NewTorrent {
                url: "magnet:?xt=urn:btih:00".into(),
                file_path: "/tmp/t".into(),
                info_hash: "00".into(),
                metainfo: None,
                magnet: None,
                total_size: Some(10),
                only_files: None,
            })
            .unwrap();
        assert!(db.torrents_to_seed().unwrap().is_empty());
        db.set_status(id, Status::Completed, None).unwrap();
        assert_eq!(db.torrents_to_seed().unwrap(), vec![id]);
        let seed = SeedState {
            uploaded: 7,
            seeded_secs: 30,
            done: false,
        };
        db.set_seed_state(id, seed).unwrap();
        assert_eq!(db.torrent(id).unwrap().unwrap().seed, seed);
        db.set_seed_state(id, SeedState { done: true, ..seed })
            .unwrap();
        assert!(db.torrents_to_seed().unwrap().is_empty());
    }

    #[test]
    fn torrent_selection_order_and_file_progress_are_stored() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .insert_torrent(&NewTorrent {
                url: "magnet:?xt=urn:btih:01".into(),
                file_path: "/tmp/t".into(),
                info_hash: "01".into(),
                metainfo: None,
                magnet: None,
                total_size: Some(30),
                only_files: None,
            })
            .unwrap();
        let t = db.torrent(id).unwrap().unwrap();
        assert!(!t.sequential);
        assert_eq!(t.file_progress, None);
        db.set_torrent_selection(id, Some(&[0, 2]), 20, 25).unwrap();
        db.set_torrent_sequential(id, true).unwrap();
        db.set_torrent_file_progress(id, &[10, 0, 5_000_000_000])
            .unwrap();
        let t = db.torrent(id).unwrap().unwrap();
        assert_eq!(t.only_files, Some(vec![0, 2]));
        assert!(t.sequential);
        assert_eq!(t.file_progress, Some(vec![10, 0, 5_000_000_000]));
        assert_eq!(db.get(id).unwrap().unwrap().total_size, Some(20));
        assert_eq!(
            db.segments(id).unwrap()[0].downloaded,
            20,
            "never more than the selection"
        );
        db.set_torrent_selection(id, None, 30, 0).unwrap();
        assert_eq!(db.torrent(id).unwrap().unwrap().only_files, None);
    }
}
