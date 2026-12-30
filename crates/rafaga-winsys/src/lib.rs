//! Windows system integration for the desktop app. Kept out of the app
//! crate so `cargo clippy --target x86_64-pc-windows-msvc -p rafaga-winsys`
//! checks it from a Mac (the app itself pulls in C code that does not
//! cross-compile).

pub mod assoc;
pub mod login;
pub mod motw;
pub mod power;
