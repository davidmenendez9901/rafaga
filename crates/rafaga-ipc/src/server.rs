//! Server side of the IPC endpoint, used by the desktop app. Unix: a socket
//! file readable only by this user. Windows: a named pipe.

use std::future::Future;
use std::io;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

use crate::{Command, MAX_LINE, Response, parse_request};

/// Answers the one request a connection carries.
async fn answer<S, F, Fut>(stream: S, handle: F)
where
    S: AsyncRead + AsyncWrite,
    F: Fn(Command) -> Fut,
    Fut: Future<Output = Response>,
{
    let (read, mut write) = tokio::io::split(stream);
    // Bound the read so a client cannot make us buffer forever.
    let mut reader = BufReader::new(read.take(MAX_LINE as u64 + 2));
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
                    tokio::spawn(answer(stream, handle.clone()));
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

    /// Creates the first instance of `name` (see [`crate::new_pipe_name`]).
    /// Publish the name in [`crate::pipe_file`] only after this succeeds.
    /// Must run inside a Tokio runtime (the pipe registers with its
    /// reactor); outside one it fails.
    pub fn bind_pipe(name: &str) -> io::Result<NamedPipeServer> {
        create(name, true)
    }

    /// Answers requests on `first` and further instances of `name`.
    /// Returns only if a new instance cannot be created.
    pub async fn serve_pipe<F, Fut>(name: &str, first: NamedPipeServer, handle: F) -> io::Result<()>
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
            tokio::spawn(answer(connected, handle.clone()));
        }
    }
}
