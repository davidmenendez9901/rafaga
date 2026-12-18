//! Ráfaga core engine.
//!
//! All download logic lives here; UIs (desktop, Android, CLI) are thin layers on top.

pub mod db;
pub mod engine;
pub mod error;
pub mod logging;
pub mod probe;
pub mod storage;

pub use engine::{AddOptions, Engine, Progress, RunOutcome};
pub use error::{Error, Result};

#[cfg(feature = "self-update")]
pub mod self_update;

#[cfg(feature = "youtube")]
pub mod youtube;

/// Engine version, taken from the crate metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
