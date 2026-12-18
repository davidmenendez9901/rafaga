//! The Android app's side of the Rust core. The Flutter UI reaches it
//! through flutter_rust_bridge (the generated `api` wrappers come once the
//! codegen is installed); everything here is plain Rust and tested on the
//! host.
//!
//! The engine lives in [`Mobile`]. On the phone there is one per process
//! ([`global`]), owned by Rust rather than by the Flutter isolate, so a
//! background job (Sprint 19) keeps it running with no UI.

#[cfg(unix)]
pub mod fd;
pub mod mobile;

pub use mobile::{DownloadItem, DownloadState, Mobile, MobileConfig, global, init};
