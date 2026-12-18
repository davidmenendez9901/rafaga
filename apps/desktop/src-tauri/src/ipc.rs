//! Server side of the local IPC endpoint (protocol in `rafaga-ipc`).

use std::future::Future;
use std::path::Path;

use rafaga_ipc::{Command, Response, parse_request};

#[cfg(unix)]
pub use unix::{bind, serve};

#[cfg(unix)]
mod unix {
    use std::io;
    use std::os::unix::fs::PermissionsExt;

    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::UnixListener;

    use super::*;

    /// Creates the socket (removing a stale one) readable only by this user.
    pub fn bind(path: &Path) -> io::Result<UnixListener> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if path.exists() {
            // A live app would answer; the single-instance plugin already
            // guarantees there is none, so this is a leftover from a crash.
            std::fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        Ok(listener)
    }

    /// Answers requests until the listener fails. One request per connection.
    pub async fn serve<F, Fut>(listener: UnixListener, handle: F)
    where
        F: Fn(Command) -> Fut + Clone + Send + 'static,
        Fut: Future<Output = Response> + Send,
    {
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(s) => s,
                Err(e) => {
                    tracing::warn!(error = %e, "IPC accept failed");
                    continue;
                }
            };
            let handle = handle.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                // Bound the read so a client cannot make us buffer forever.
                let mut reader = BufReader::new(read.take(rafaga_ipc::MAX_LINE as u64 + 2));
                let mut line = String::new();
                let reply = match tokio::time::timeout(
                    std::time::Duration::from_secs(10),
                    reader.read_line(&mut line),
                )
                .await
                {
                    Ok(Ok(_)) => match parse_request(line.trim_end()) {
                        Ok(req) => handle(req.cmd).await,
                        Err(e) => Response::error(e),
                    },
                    Ok(Err(e)) => Response::error(format!("read failed: {e}")),
                    Err(_) => Response::error("timed out"),
                };
                let mut out = serde_json::to_string(&reply).unwrap_or_default();
                out.push('\n');
                let _ = write.write_all(out.as_bytes()).await;
            });
        }
    }
}

/// Checks a captured link before it reaches the engine.
pub fn validate_add(url: &str) -> Result<String, String> {
    crate::links::extract_url(url).ok_or_else(|| "only single http(s) links are accepted".into())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    use rafaga_ipc::client;

    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn round_trip_and_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("r.sock");
        std::fs::write(&path, b"stale").unwrap();
        let listener = bind(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        tokio::spawn(serve(listener, |cmd| async move {
            match cmd {
                Command::Ping => Response {
                    version: Some("t".into()),
                    ..Response::ok()
                },
                Command::Add { url, .. } => match validate_add(&url) {
                    Ok(_) => Response {
                        id: Some(7),
                        ..Response::ok()
                    },
                    Err(e) => Response::error(e),
                },
                Command::Show => Response::ok(),
            }
        }));

        let p = path.clone();
        let (ping, add, bad, raw) = tokio::task::spawn_blocking(move || {
            let t = Duration::from_secs(5);
            let ping = client::send(&p, Command::Ping, t).unwrap();
            let add = client::send(
                &p,
                Command::Add {
                    url: "https://a.com/x".into(),
                    file_name: None,
                    referer: None,
                    user_agent: None,
                    cookies: None,
                },
                t,
            )
            .unwrap();
            let bad = client::send(
                &p,
                Command::Add {
                    url: "file:///etc/passwd".into(),
                    file_name: None,
                    referer: None,
                    user_agent: None,
                    cookies: None,
                },
                t,
            )
            .unwrap();
            // Garbage gets an error reply, not a hang or a crash.
            use std::io::{BufRead, BufReader, Write};
            let mut s = std::os::unix::net::UnixStream::connect(&p).unwrap();
            s.write_all(b"{\"v\":9,\"cmd\":\"ping\"}\n").unwrap();
            let mut line = String::new();
            BufReader::new(s).read_line(&mut line).unwrap();
            (ping, add, bad, line)
        })
        .await
        .unwrap();
        assert_eq!(ping.version.as_deref(), Some("t"));
        assert_eq!(add.id, Some(7));
        assert!(!bad.ok);
        assert!(raw.contains("unsupported protocol version"), "{raw}");
    }
}
