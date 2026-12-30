//! Server side of the IPC endpoint, used by the desktop app. Unix: a socket
//! file readable only by this user. Windows: a named pipe.

use std::future::Future;
use std::io;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

use crate::auth::{Key, NONCE_LEN, proof, unhex};
use crate::{Command, MAX_LINE, Response, parse_request};

/// Answers the one request a connection carries. With a `key` (Windows
/// pipes), the client first sends a nonce and we prove we hold the key
/// (see [`crate::auth`]); a client that sends anything else is dropped.
async fn answer<S, F, Fut>(stream: S, key: Option<Key>, handle: F)
where
    S: AsyncRead + AsyncWrite,
    F: Fn(Command) -> Fut,
    Fut: Future<Output = Response>,
{
    let (read, mut write) = tokio::io::split(stream);
    // Bound the reads so a client cannot make us buffer forever.
    let limit = MAX_LINE as u64 + 2 + 2 * NONCE_LEN as u64 + 2;
    let mut reader = BufReader::new(read.take(limit));
    if let Some(key) = key {
        let mut nonce = String::new();
        let got = tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut nonce)).await;
        let Some(nonce) = matches!(got, Ok(Ok(n)) if n > 0)
            .then(|| unhex::<NONCE_LEN>(nonce.trim_end()))
            .flatten()
        else {
            return;
        };
        let answer = format!("{}\n", proof(&key, &nonce));
        if write.write_all(answer.as_bytes()).await.is_err() || write.flush().await.is_err() {
            return;
        }
    }
    let mut line = String::new();
    let reply =
        match tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut line)).await {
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
    let _ = write.flush().await;
}

#[cfg(unix)]
pub use unix::{bind, serve};

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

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
        Fut: Future<Output = Response> + Send + 'static,
    {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    tokio::spawn(answer(stream, None, handle.clone()));
                }
                Err(e) => tracing::warn!(error = %e, "IPC accept failed"),
            }
        }
    }
}

#[cfg(windows)]
pub use windows::{bind_pipe, serve_pipe};

#[cfg(windows)]
mod windows {
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

    use super::*;

    /// A pipe's default security lets only this user, administrators and
    /// SYSTEM write to it (everyone else may only read), which is what we
    /// want without hand-written ACLs. `first_pipe_instance` fails if
    /// another process already owns the name, so nobody can sit in front
    /// of the app; remote clients are refused.
    fn create(name: &str, first: bool) -> io::Result<NamedPipeServer> {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .max_instances(16)
            .create(name)
    }

    /// Creates the first instance of `name` (see [`crate::new_pipe_endpoint`]).
    /// Publish the name in [`crate::pipe_file`] only after this succeeds.
    /// Must run inside a Tokio runtime (the pipe registers with its
    /// reactor); outside one it fails.
    pub fn bind_pipe(name: &str) -> io::Result<NamedPipeServer> {
        create(name, true)
    }

    /// Answers requests on `first` and further instances of `name`, proving
    /// to each client that we hold `key` (see [`crate::auth`]). Returns only
    /// if a new instance cannot be created.
    pub async fn serve_pipe<F, Fut>(
        name: &str,
        key: Key,
        first: NamedPipeServer,
        handle: F,
    ) -> io::Result<()>
    where
        F: Fn(Command) -> Fut + Clone + Send + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        let mut server = first;
        loop {
            if let Err(e) = server.connect().await {
                tracing::warn!(error = %e, "IPC pipe connect failed");
                server = create(name, false)?;
                continue;
            }
            // Open the next instance before serving this one, so a client
            // never finds the name missing.
            let connected = std::mem::replace(&mut server, create(name, false)?);
            tokio::spawn(answer(connected, Some(key), handle.clone()));
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::auth::{self, KEY_LEN};
    use crate::{Endpoint, client};

    /// Serves keyed answers on a Unix socket, standing in for the pipe.
    async fn keyed_server(path: std::path::PathBuf, key: Key) {
        let listener = tokio::net::UnixListener::bind(&path).unwrap();
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            tokio::spawn(answer(stream, Some(key), |_cmd| async {
                Response {
                    version: Some("real".into()),
                    ..Response::ok()
                }
            }));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_client_only_talks_to_the_holder_of_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.sock");
        let key = auth::random::<KEY_LEN>();
        tokio::spawn(keyed_server(path.clone(), key));
        tokio::time::sleep(Duration::from_millis(50)).await;
        let t = Duration::from_secs(5);

        let good = Endpoint {
            path: path.clone(),
            key: Some(key),
        };
        let reply = tokio::task::spawn_blocking(move || client::send_to(&good, Command::Ping, t))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reply.version.as_deref(), Some("real"));

        // Someone holding the pipe without the key fails the check, and
        // the request (which may carry cookies) is never sent.
        let wrong = Endpoint {
            path: path.clone(),
            key: Some(auth::random()),
        };
        let err = tokio::task::spawn_blocking(move || client::send_to(&wrong, Command::Ping, t))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);

        // A keyed server drops a client that skips the challenge.
        let skip = tokio::task::spawn_blocking(move || client::send(&path, Command::Ping, t))
            .await
            .unwrap();
        assert!(skip.is_err());
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use crate::{Endpoint, auth, client, new_pipe_endpoint};

    async fn send(e: &Endpoint, timeout: Duration) -> io::Result<Response> {
        let e = e.clone();
        tokio::task::spawn_blocking(move || client::send_to(&e, Command::Ping, timeout))
            .await
            .unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_real_pipe_answers_only_the_holder_of_the_key() {
        let good = new_pipe_endpoint();
        let name = good.path.to_str().unwrap().to_owned();
        let first = bind_pipe(&name).unwrap();
        // Nobody else can create the same pipe.
        assert!(bind_pipe(&name).is_err());
        let key = good.key.unwrap();
        tokio::spawn(async move {
            serve_pipe(&name, key, first, |_| async {
                Response {
                    version: Some("real".into()),
                    ..Response::ok()
                }
            })
            .await
        });
        let t = Duration::from_secs(5);
        // Several in a row: each connection gets a new pipe instance.
        for _ in 0..3 {
            let reply = send(&good, t).await.unwrap();
            assert_eq!(reply.version.as_deref(), Some("real"));
        }
        let wrong = Endpoint {
            key: Some(auth::random()),
            ..good.clone()
        };
        let err = send(&wrong, t).await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        let skip = Endpoint { key: None, ..good };
        assert!(send(&skip, t).await.is_err());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_hung_app_does_not_hang_the_client() {
        let e = new_pipe_endpoint();
        let name = e.path.to_str().unwrap().to_owned();
        let key = e.key.unwrap();
        let first = bind_pipe(&name).unwrap();
        tokio::spawn(async move {
            serve_pipe(&name, key, first, |_| std::future::pending::<Response>()).await
        });
        let start = std::time::Instant::now();
        let err = send(&e, Duration::from_millis(300)).await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
