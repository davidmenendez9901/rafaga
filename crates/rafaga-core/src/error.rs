//! Engine error type.

/// Errors produced by the engine.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("server answered HTTP {0}")]
    Status(u16),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("disk error: {0}")]
    Io(#[from] std::io::Error),
    #[error("download {0} not found")]
    NotFound(i64),
    #[error("not enough disk space: {needed} bytes needed, {available} available")]
    InsufficientSpace { needed: u64, available: u64 },
    #[error("the file changed on the server ({0}); resume blocked to avoid mixing data")]
    ResumeBlocked(String),
    #[error("size mismatch: expected {expected} bytes, got {got}")]
    SizeMismatch { expected: u64, got: u64 },
    #[error("the link expired or access was denied (HTTP {0}); paste a new link to continue")]
    LinkExpired(u16),
    #[error("the new link points to a different file ({0})")]
    DifferentFile(String),
    #[error("server is limiting requests (HTTP {status})")]
    Throttled {
        status: u16,
        retry_after: Option<std::time::Duration>,
    },
    #[error("no data received for {0:?}")]
    Stalled(std::time::Duration),
    #[error("the server stopped honoring byte ranges")]
    RangeNotHonored,
    #[error("a connection closed before its segment was complete")]
    IncompleteSegment,
    #[error("{algo} checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch {
        algo: &'static str,
        expected: String,
        actual: String,
    },
    #[error("invalid proxy (use http://, https://, socks5:// or socks5h://): {0}")]
    InvalidProxy(String),
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    /// Typically a login page: the browser had a session Ráfaga cannot use
    /// (e.g. HttpOnly cookies in Safari).
    #[error(
        "the server sent a web page instead of {0}; the site may need you to be logged in, so download it in the browser"
    )]
    WebPageInsteadOfFile(String),
    #[error("this build of Ráfaga does not include torrent support")]
    NoTorrentSupport,
    #[error("torrent error: {0}")]
    Torrent(String),
    #[error("this build of Ráfaga does not include Telegram support")]
    NoTelegramSupport,
    /// Hard rule 1: the owner turned on "Restrict saving content".
    #[error("the owner of this file does not allow saving it")]
    Protected,
    #[error("Telegram error: {0}")]
    Telegram(String),
    /// A dropped or failed connection of a non-HTTP source (retried).
    #[error("network error: {0}")]
    Network(String),
    #[error("internal task failed: {0}")]
    Join(#[from] tokio::task::JoinError),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
