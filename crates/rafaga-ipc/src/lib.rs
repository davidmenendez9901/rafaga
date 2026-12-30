//! Local IPC between Ráfaga's helpers and the running desktop app.
//!
//! Transport: a Unix domain socket (mode 0600) carrying one JSON object per
//! line in each direction: a [`Request`], then a [`Response`]. On Windows
//! the same lines go over a named pipe (`\\.\pipe\…`), see [`PIPE_FILE`].
//!
//! Location: inside the app's data folder for now. The Safari appex is
//! sandboxed and can only reach a shared App Group container; the path moves
//! there once the Apple Team ID is known (plan.md §2, Sprint 11 spike).

pub mod auth;
pub mod host_manifest;
#[cfg(feature = "server")]
pub mod server;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Bumped on incompatible changes; the server rejects other versions.
pub const PROTOCOL_VERSION: u32 = 1;

/// Largest accepted request line (cookies can be long, but not this long).
pub const MAX_LINE: usize = 256 * 1024;

/// Bundle identifier of the desktop app; names its data folder.
pub const APP_ID: &str = "app.rafaga.desktop";

pub const SOCKET_NAME: &str = "rafaga.sock";

/// Name of the Native Messaging host (manifest file name and `name` field).
pub const NATIVE_HOST_NAME: &str = "app.rafaga.host";

/// Extensions allowed to talk to `rafaga-host`. The development ID comes
/// from the public `key` in `extension/manifest.json`; store IDs are added
/// when the listings exist (Sprint 10).
pub const ALLOWED_EXTENSION_ORIGINS: &[&str] =
    &["chrome-extension://ainagiklncgpdkflibpglikofiggiean/"];

/// Firefox add-on IDs allowed to talk to `rafaga-host` (fixed in the
/// extension's `browser_specific_settings.gecko.id`).
pub const ALLOWED_FIREFOX_IDS: &[&str] = &["rafaga@davidmenendez.dev"];

/// Where the app listens, and the key it must prove it knows (Windows
/// pipes, see [`auth`]; `None` for the Unix socket, whose file permissions
/// already keep other users out).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub path: PathBuf,
    pub key: Option<auth::Key>,
}

/// The running app's endpoint: the socket file (Unix) or the pipe and key
/// recorded in [`pipe_file`] (Windows; `None` when the app is not running).
/// `RAFAGA_IPC_SOCKET` overrides it (tests; no key).
pub fn default_endpoint() -> Option<Endpoint> {
    if let Some(p) = std::env::var_os("RAFAGA_IPC_SOCKET") {
        return Some(Endpoint {
            path: PathBuf::from(p),
            key: None,
        });
    }
    #[cfg(windows)]
    {
        read_pipe_file(&pipe_file()?)
    }
    #[cfg(not(windows))]
    {
        Some(Endpoint {
            path: dirs::data_dir()?.join(APP_ID).join(SOCKET_NAME),
            key: None,
        })
    }
}

/// The path part of [`default_endpoint`].
pub fn default_socket_path() -> Option<PathBuf> {
    default_endpoint().map(|e| e.path)
}

/// Windows: the file in the app's data folder (inside the user's profile,
/// which other users cannot read or write) naming the running app's pipe
/// and its key.
///
/// Pipe names are visible to every user of the machine and anyone may
/// create one. A random name per launch, published only in the profile,
/// stops another user from sitting in front of a running app; the key
/// (see [`auth`]) also stops them after a crash, when the file still names
/// a pipe that no longer exists.
pub const PIPE_FILE: &str = "ipc-pipe.txt";

pub fn pipe_file() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join(APP_ID).join(PIPE_FILE))
}

const PIPE_PREFIX: &str = r"\\.\pipe\app.rafaga.desktop.ipc.";

/// A fresh, unguessable pipe name (128 random bits) and its key.
pub fn new_pipe_endpoint() -> Endpoint {
    Endpoint {
        path: PathBuf::from(format!("{PIPE_PREFIX}{}", auth::hex(&auth::random::<16>()))),
        key: Some(auth::random()),
    }
}

/// Whether `name` is one of ours: the prefix and 32 lowercase hex digits.
/// Anything else in the pipe file (a path, a stale format) is ignored.
pub fn valid_pipe_name(name: &str) -> bool {
    name.strip_prefix(PIPE_PREFIX).is_some_and(|id| {
        id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The pipe and key recorded in `file` (first line the name, second the key
/// in hex), if both are valid.
pub fn read_pipe_file(file: &std::path::Path) -> Option<Endpoint> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut lines = text.lines().map(str::trim);
    let name = lines.next()?;
    let key = auth::unhex::<{ auth::KEY_LEN }>(lines.next()?)?;
    valid_pipe_name(name).then(|| Endpoint {
        path: PathBuf::from(name),
        key: Some(key),
    })
}

/// Records a pipe endpoint in `file` atomically (temporary file, then
/// rename).
pub fn write_pipe_file(file: &std::path::Path, endpoint: &Endpoint) -> std::io::Result<()> {
    let key = endpoint
        .key
        .ok_or_else(|| std::io::Error::other("a pipe endpoint needs a key"))?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("tmp");
    std::fs::write(
        &tmp,
        format!("{}\n{}\n", endpoint.path.display(), auth::hex(&key)),
    )?;
    std::fs::rename(&tmp, file)
}

/// App Group shared by the desktop app and the sandboxed Safari extension
/// (Team ID prefix, required for Developer ID apps; see docs/safari.md).
pub const APP_GROUP: &str = "QK8UL8V9R2.app.rafaga";

/// Longest Unix socket path macOS accepts (`sun_path` is 104 bytes with the
/// terminating NUL).
pub const MAX_SOCKET_PATH: usize = 103;

/// Where the desktop app listens for the Safari extension: inside the App
/// Group container, the only place the extension's sandbox can reach.
/// `RAFAGA_IPC_GROUP_SOCKET` overrides it (tests).
pub fn group_socket_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RAFAGA_IPC_GROUP_SOCKET") {
        return Some(PathBuf::from(p));
    }
    Some(
        dirs::home_dir()?
            .join("Library/Group Containers")
            .join(APP_GROUP)
            .join(SOCKET_NAME),
    )
}

/// Whether `path` fits in a Unix socket address.
pub fn socket_path_fits(path: &std::path::Path) -> bool {
    path.as_os_str().len() <= MAX_SOCKET_PATH
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub v: u32,
    #[serde(flatten)]
    pub cmd: Command,
}

impl Request {
    pub fn new(cmd: Command) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            cmd,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub enum Command {
    /// Is the app running? Answers with its version.
    Ping,
    /// Bring the window to the front.
    Show,
    /// Download a link captured by a browser.
    #[serde(rename_all = "camelCase")]
    Add {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file_name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        referer: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        user_agent: Option<String>,
        /// `Cookie` header value; the engine erases it when the download ends.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cookies: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Response {
    pub fn ok() -> Self {
        Self {
            ok: true,
            id: None,
            version: None,
            error: None,
        }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(msg.into()),
            ..Self::ok()
        }
    }
}

/// Parses one request line, checking size and protocol version.
pub fn parse_request(line: &str) -> Result<Request, String> {
    if line.len() > MAX_LINE {
        return Err("request too large".into());
    }
    let req: Request = serde_json::from_str(line).map_err(|e| format!("bad request: {e}"))?;
    if req.v != PROTOCOL_VERSION {
        return Err(format!(
            "unsupported protocol version {} (app speaks {PROTOCOL_VERSION})",
            req.v
        ));
    }
    Ok(req)
}

pub mod client {
    //! Blocking client used by `rafaga-host` and tests.

    use std::io::{BufRead, BufReader, Read, Write};
    use std::path::Path;
    use std::time::Duration;

    use super::{Command, Endpoint, Request, Response, auth};

    /// Sends one request and reads the one-line reply.
    pub fn exchange<S>(mut stream: S, cmd: Command) -> std::io::Result<Response>
    where
        S: Read + Write,
    {
        let mut line = serde_json::to_string(&Request::new(cmd))?;
        line.push('\n');
        stream.write_all(line.as_bytes())?;
        stream.flush()?;
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply)?;
        serde_json::from_str(&reply).map_err(std::io::Error::other)
    }

    /// Sends to a socket or pipe without a key (see [`send_to`]).
    pub fn send(socket: &Path, cmd: Command, timeout: Duration) -> std::io::Result<Response> {
        send_to(
            &Endpoint {
                path: socket.to_path_buf(),
                key: None,
            },
            cmd,
            timeout,
        )
    }

    /// Connects, makes the app prove it holds the endpoint's key (if any),
    /// then sends one request.
    pub fn send_to(
        endpoint: &Endpoint,
        cmd: Command,
        timeout: Duration,
    ) -> std::io::Result<Response> {
        let start = std::time::Instant::now();
        let mut stream = connect(&endpoint.path, timeout)?;
        let key = endpoint.key;
        let talk = move || {
            if let Some(key) = &key {
                auth::challenge(&mut stream, key)?;
            }
            exchange(stream, cmd)
        };
        // Unix sockets time out by themselves (see `connect`).
        if cfg!(windows) {
            within(timeout.saturating_sub(start.elapsed()), talk)
        } else {
            talk()
        }
    }

    /// Runs `f` on its own thread and gives up on it after `timeout`: a pipe
    /// opened as a file has no read timeout. A thread left behind ends when
    /// the app closes the pipe or this process exits.
    fn within<T: Send + 'static>(
        timeout: Duration,
        f: impl FnOnce() -> std::io::Result<T> + Send + 'static,
    ) -> std::io::Result<T> {
        use std::sync::mpsc::{RecvTimeoutError, channel};
        let (tx, rx) = channel();
        std::thread::spawn(move || tx.send(f()));
        rx.recv_timeout(timeout).unwrap_or_else(|e| {
            Err(match e {
                RecvTimeoutError::Timeout => std::io::ErrorKind::TimedOut.into(),
                RecvTimeoutError::Disconnected => std::io::Error::other("IPC thread failed"),
            })
        })
    }

    #[cfg(unix)]
    fn connect(
        socket: &Path,
        timeout: Duration,
    ) -> std::io::Result<std::os::unix::net::UnixStream> {
        let stream = std::os::unix::net::UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        Ok(stream)
    }

    /// Windows: `socket` is the pipe path. `timeout` covers waiting for a
    /// free instance; [`within`] covers the conversation.
    #[cfg(windows)]
    fn connect(socket: &Path, timeout: Duration) -> std::io::Result<std::fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        /// All pipe instances are taken: wait for one to free up.
        const ERROR_PIPE_BUSY: i32 = 231;
        /// `SecurityIdentification << 16`; std adds `SECURITY_SQOS_PRESENT`.
        const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
        let start = std::time::Instant::now();
        let pipe = loop {
            // Identification level only: the pipe's server can learn who
            // we are but cannot act as us.
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .security_qos_flags(SECURITY_IDENTIFICATION)
                .open(socket)
            {
                Ok(p) => break p,
                Err(e)
                    if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && start.elapsed() < timeout =>
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(e),
            }
        };
        Ok(pipe)
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn pipe_endpoints_are_random_and_validated() {
        let a = new_pipe_endpoint();
        let b = new_pipe_endpoint();
        assert_ne!(a.path, b.path);
        assert_ne!(a.key, b.key);
        let name = a.path.to_str().unwrap();
        assert!(valid_pipe_name(name), "{name}");
        assert!(name.starts_with(r"\\.\pipe\app.rafaga.desktop.ipc."));
        assert!(!valid_pipe_name(r"\\.\pipe\app.rafaga.desktop.ipc.Ana"));
        assert!(!valid_pipe_name(r"C:\Users\x\evil"));
        assert!(!valid_pipe_name(&format!("{name}0")));
        assert!(!valid_pipe_name(&name.to_uppercase()));
    }

    #[test]
    fn the_pipe_file_round_trips_and_rejects_junk() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sub").join(PIPE_FILE);
        assert_eq!(read_pipe_file(&file), None);
        let endpoint = new_pipe_endpoint();
        write_pipe_file(&file, &endpoint).unwrap();
        assert_eq!(read_pipe_file(&file), Some(endpoint.clone()));
        // A name without its key, an old one-line file or junk: ignored.
        std::fs::write(&file, format!("{}\n", endpoint.path.display())).unwrap();
        assert_eq!(read_pipe_file(&file), None);
        std::fs::write(&file, "not a pipe\nabcd\n").unwrap();
        assert_eq!(read_pipe_file(&file), None);
        assert!(
            write_pipe_file(
                &file,
                &Endpoint {
                    path: endpoint.path,
                    key: None
                }
            )
            .is_err()
        );
    }

    #[test]
    fn firefox_id_matches_the_extension_build() {
        let script = include_str!("../../../extension/scripts/manifest.mjs");
        for id in ALLOWED_FIREFOX_IDS {
            assert!(script.contains(&format!("FIREFOX_ID = \"{id}\"")), "{id}");
        }
    }

    use super::*;

    #[test]
    fn wire_format() {
        let r = Request::new(Command::Add {
            url: "https://a.com/x".into(),
            file_name: None,
            referer: Some("https://a.com/".into()),
            user_agent: None,
            cookies: None,
        });
        let s = serde_json::to_string(&r).unwrap();
        assert_eq!(
            s,
            r#"{"v":1,"cmd":"add","url":"https://a.com/x","referer":"https://a.com/"}"#
        );
        assert_eq!(parse_request(&s).unwrap(), r);
        assert_eq!(
            parse_request(r#"{"v":1,"cmd":"ping"}"#).unwrap().cmd,
            Command::Ping
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert!(
            parse_request(r#"{"v":2,"cmd":"ping"}"#)
                .unwrap_err()
                .contains("version")
        );
        assert!(parse_request(r#"{"v":1,"cmd":"rm"}"#).is_err());
        assert!(parse_request("not json").is_err());
        let huge = format!(r#"{{"v":1,"cmd":"ping","x":"{}"}}"#, "a".repeat(MAX_LINE));
        assert!(parse_request(&huge).unwrap_err().contains("too large"));
    }

    // On Windows there is no fixed path: it is known only while the app runs.
    #[cfg(not(windows))]
    #[test]
    fn env_override() {
        // Only checks the default shape; the override is used by tests.
        let p = default_socket_path().unwrap();
        assert!(p.ends_with(SOCKET_NAME));
    }

    #[test]
    fn group_socket_is_in_the_app_group_container() {
        let p = group_socket_path().unwrap();
        assert!(p.ends_with(format!(
            "Library/Group Containers/{APP_GROUP}/{SOCKET_NAME}"
        )));
        // A typical home folder fits; a very long one does not.
        assert!(socket_path_fits(std::path::Path::new(
            "/Users/someone/Library/Group Containers/QK8UL8V9R2.app.rafaga/rafaga.sock"
        )));
        let long = format!("/Users/{}/x.sock", "a".repeat(100));
        assert!(!socket_path_fits(std::path::Path::new(&long)));
    }
}
