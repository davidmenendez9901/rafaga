//! Ráfaga core engine.
//!
//! All download logic lives here; UIs (desktop, Android, CLI) are thin layers on top.

pub mod db;
pub mod engine;
pub mod error;
pub mod logging;
mod multi;
pub mod probe;
pub mod retry;
mod single;
pub mod storage;
mod verify;

pub use engine::{AddOptions, Engine, EngineConfig, MAX_CONNECTIONS, Progress, RunOutcome};
pub use error::{Error, Result};

#[cfg(feature = "self-update")]
pub mod self_update;

#[cfg(feature = "youtube")]
pub mod youtube;

/// Engine version, taken from the crate metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
