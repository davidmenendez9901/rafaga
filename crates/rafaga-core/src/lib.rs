//! Ráfaga core engine.
//!
//! All download logic lives here; UIs (desktop, Android, CLI) are thin layers on top.

pub mod categories;
pub mod datasaver;
pub mod db;
pub mod engine;
pub mod error;
pub mod events;
pub mod logging;
pub mod manager;
mod multi;
pub mod probe;
pub mod queue;
pub mod ratelimit;
pub mod retry;
pub mod schedule;
mod single;
pub mod source;
pub mod storage;
pub mod telegram;
pub mod torrent;
mod verify;

pub use categories::Category;
pub use db::Priority;
pub use engine::{
    AddOptions, DEFAULT_CONNECTIONS, Engine, EngineConfig, MAX_CONNECTIONS, Progress, RunOutcome,
};
pub use error::{Error, Result};
pub use events::{Event, FailureKind};
pub use manager::{DownloadView, Manager, SegmentView};

#[cfg(feature = "self-update")]
pub mod self_update;

#[cfg(feature = "youtube")]
pub mod youtube;

/// Engine version, taken from the crate metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
