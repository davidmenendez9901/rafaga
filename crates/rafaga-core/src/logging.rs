//! Structured logging with a daily-rotating log file.

use std::path::Path;

pub use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt;
use tracing_subscriber::prelude::*;

/// Number of rotated log files kept on disk.
pub const MAX_LOG_FILES: usize = 7;

/// Errors raised while setting up logging.
#[derive(Debug, thiserror::Error)]
pub enum LoggingError {
    #[error("cannot create log directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("cannot create rolling log file: {0}")]
    Appender(#[from] tracing_appender::rolling::InitError),
    #[error("a global logger is already installed")]
    AlreadyInstalled,
}

/// Installs the global logger: human-readable output on stderr plus a daily
/// rotating file `rafaga.<date>.log` in `log_dir`, keeping [`MAX_LOG_FILES`].
///
/// The level comes from `RUST_LOG`, or `default_filter` (e.g. `"info"`). Keep
/// the returned guard alive for the whole program, otherwise buffered lines are lost.
pub fn init(log_dir: &Path, default_filter: &str) -> Result<WorkerGuard, LoggingError> {
    let (writer, guard) = file_writer(log_dir)?;
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_writer(std::io::stderr))
        .with(fmt::layer().with_ansi(false).with_writer(writer))
        .try_init()
        .map_err(|_| LoggingError::AlreadyInstalled)?;
    Ok(guard)
}

fn file_writer(
    log_dir: &Path,
) -> Result<(tracing_appender::non_blocking::NonBlocking, WorkerGuard), LoggingError> {
    std::fs::create_dir_all(log_dir)?;
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("rafaga")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(log_dir)?;
    Ok(tracing_appender::non_blocking(appender))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn file_writer_creates_dir_and_writes_log_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("nested").join("logs");
        let (mut writer, guard) = file_writer(&dir).unwrap();
        writer.write_all(b"hello\n").unwrap();
        drop(writer);
        drop(guard); // flushes the background worker

        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(files.len(), 1);
        let name = files[0].file_name().into_string().unwrap();
        assert!(
            name.starts_with("rafaga.") && name.ends_with(".log"),
            "{name}"
        );
        let content = std::fs::read_to_string(files[0].path()).unwrap();
        assert_eq!(content, "hello\n");
    }
}
