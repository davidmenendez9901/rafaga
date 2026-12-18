//! `rafaga` command-line interface: exercises the engine without a UI.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use rafaga_core::db::{Checksum, ChecksumAlgo, Db, Download};
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, EngineConfig, MAX_CONNECTIONS, Progress, RunOutcome};
use tokio_util::sync::CancellationToken;

#[derive(Parser)]
#[command(name = "rafaga", version, about = "Ráfaga download manager (CLI)")]
struct Cli {
    /// Directory for the state database and logs.
    #[arg(long, env = "RAFAGA_DATA_DIR", global = true)]
    data_dir: Option<PathBuf>,
    /// Connections per download (1-16).
    #[arg(short = 'n', long, global = true, default_value_t = 8,
          value_parser = clap::value_parser!(u8).range(1..=MAX_CONNECTIONS as i64))]
    connections: u8,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Add a download and start it (unless --no-start).
    Add {
        url: String,
        /// Target directory (default: the Downloads folder).
        #[arg(short = 'o', long)]
        dir: Option<PathBuf>,
        /// File name (default: from the server or the URL).
        #[arg(long)]
        name: Option<String>,
        /// Only register the download.
        #[arg(long)]
        no_start: bool,
        /// Expected SHA-256 (hex), verified after download.
        #[arg(long, conflicts_with = "md5")]
        sha256: Option<String>,
        /// Expected MD5 (hex), verified after download.
        #[arg(long)]
        md5: Option<String>,
    },
    /// Resume (or start) a download in the foreground.
    Resume { id: i64 },
    /// Pause a download running in another process.
    Pause { id: i64 },
    /// List downloads.
    List,
    /// Remove a download from the list.
    Rm {
        id: i64,
        /// Also delete the file.
        #[arg(long)]
        delete_file: bool,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let data_dir = match cli.data_dir {
        Some(d) => d,
        None => dirs::data_dir()
            .context("cannot find the user data directory; pass --data-dir")?
            .join("Rafaga"),
    };
    let _log_guard = rafaga_core::logging::init(&data_dir.join("logs"), "warn")?;
    let db = Arc::new(Db::open(&data_dir.join("state.db")).context("cannot open state database")?);
    let config = EngineConfig {
        connections: cli.connections.into(),
        ..EngineConfig::default()
    };
    let engine = Engine::with_config(db, Arc::new(FsBackend), config)?;

    match cli.command {
        Command::Add {
            url,
            dir,
            name,
            no_start,
            sha256,
            md5,
        } => {
            let checksum = match (sha256, md5) {
                (Some(hex), _) => Some(Checksum {
                    algo: ChecksumAlgo::Sha256,
                    hex,
                }),
                (_, Some(hex)) => Some(Checksum {
                    algo: ChecksumAlgo::Md5,
                    hex,
                }),
                _ => None,
            };
            let dir = match dir {
                Some(d) => d,
                None => dirs::download_dir()
                    .or_else(|| std::env::current_dir().ok())
                    .context("cannot find a download directory; pass --dir")?,
            };
            let id = engine
                .add(
                    &url,
                    &AddOptions {
                        dir,
                        file_name: name,
                        checksum,
                    },
                )
                .await?;
            let d = engine.db().get(id)?.context("download vanished")?;
            println!("added {id}: {}", d.file_path.display());
            if no_start {
                return Ok(ExitCode::SUCCESS);
            }
            start(&engine, id).await
        }
        Command::Resume { id } => start(&engine, id).await,
        Command::Pause { id } => {
            engine.pause(id)?;
            println!("pause requested for {id}");
            Ok(ExitCode::SUCCESS)
        }
        Command::List => {
            let downloads = engine.db().list()?;
            if downloads.is_empty() {
                println!("no downloads");
            }
            for d in downloads {
                print_row(&engine, &d)?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Rm { id, delete_file } => {
            engine.remove(id, delete_file)?;
            println!("removed {id}");
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Runs a download in the foreground; Ctrl-C pauses it.
async fn start(engine: &Engine, id: i64) -> Result<ExitCode> {
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            c.cancel();
        }
    });
    let outcome = engine.run(id, cancel, print_progress).await;
    eprintln!();
    match outcome? {
        RunOutcome::Completed => println!("completed {id}"),
        RunOutcome::Paused => println!("paused {id}"),
    }
    Ok(ExitCode::SUCCESS)
}

fn print_progress(p: Progress) {
    let total = p
        .total
        .map(|t| {
            let pct = if t == 0 {
                100.0
            } else {
                p.downloaded as f64 * 100.0 / t as f64
            };
            format!("{pct:5.1}% of {}", human(t))
        })
        .unwrap_or_else(|| "?".into());
    eprint!(
        "\r{} {total} at {}/s   ",
        human(p.downloaded),
        human(p.speed as u64)
    );
    let _ = std::io::stderr().flush();
}

fn print_row(engine: &Engine, d: &Download) -> Result<()> {
    let done = engine.db().downloaded(d.id)?;
    let size = d.total_size.map(human).unwrap_or_else(|| "?".into());
    println!(
        "{:>4}  {:<11}  {:>10} / {:<10}  {}{}",
        d.id,
        d.status.as_str(),
        human(done),
        size,
        d.file_path.display(),
        d.error
            .as_deref()
            .map(|e| format!("  ({e})"))
            .unwrap_or_default()
    );
    Ok(())
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::human;

    #[test]
    fn human_sizes() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(1536), "1.5 KB");
        assert_eq!(human(5 * 1024 * 1024 * 1024), "5.0 GB");
    }
}
