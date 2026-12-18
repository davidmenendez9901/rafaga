//! Server side of the local IPC endpoint (protocol in `rafaga-ipc`).

#[cfg(unix)]
pub use rafaga_ipc::server::{bind, serve};
#[cfg(windows)]
pub use rafaga_ipc::server::{bind_pipe, serve_pipe};

/// Checks a captured link before it reaches the engine.
pub fn validate_add(url: &str) -> Result<String, String> {
    crate::links::extract_url(url).ok_or_else(|| "only single http(s) links are accepted".into())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    use rafaga_ipc::client;

    use rafaga_ipc::{Command, Response};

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
