//! Ráfaga core engine.
//!
//! All download logic lives here; UIs (desktop, Android, CLI) are thin layers on top.

pub mod logging;

#[cfg(feature = "self-update")]
pub mod self_update;

#[cfg(feature = "youtube")]
pub mod youtube;

/// Engine version, taken from the crate metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
