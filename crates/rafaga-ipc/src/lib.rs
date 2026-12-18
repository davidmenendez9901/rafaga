//! Local IPC between Ráfaga's helpers and the running desktop app.
//!
//! Transport: a Unix domain socket (mode 0600) carrying one JSON object per
//! line in each direction: a [`Request`], then a [`Response`]. On Windows
//! the same lines go over a named pipe (`\\.\pipe\…`), see [`pipe_path`].
//!
//! Location: inside the app's data folder for now. The Safari appex is
//! sandboxed and can only reach a shared App Group container; the path moves
//! there once the Apple Team ID is known (plan.md §2, Sprint 11 spike).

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

/// Where the desktop app listens: a socket file (Unix) or a named pipe
/// (Windows). `RAFAGA_IPC_SOCKET` overrides it (tests).
pub fn default_socket_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RAFAGA_IPC_SOCKET") {
        return Some(PathBuf::from(p));
    }
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").ok()?;
        Some(PathBuf::from(pipe_path(&user)))
    }
    #[cfg(not(windows))]
    {
        Some(dirs::data_dir()?.join(APP_ID).join(SOCKET_NAME))
    }
}

/// The Windows pipe for `user`. Pipe names are shared by every user of the
/// machine, so the user name is part of it; characters outside
/// `[A-Za-z0-9._-]` become `_`.
pub fn pipe_path(user: &str) -> String {
    let user: String = user
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!(r"\\.\pipe\{APP_ID}.ipc.{user}")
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

    use super::{Command, Request, Response};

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

    #[cfg(unix)]
    pub fn send(socket: &Path, cmd: Command, timeout: Duration) -> std::io::Result<Response> {
        let stream = std::os::unix::net::UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        exchange(stream, cmd)
    }

    /// Windows: `socket` is the pipe path. A pipe has no read timeout; the
    /// app answers or closes within its own 10 s limit.
    #[cfg(windows)]
    pub fn send(socket: &Path, cmd: Command, timeout: Duration) -> std::io::Result<Response> {
        /// All pipe instances are taken: wait for one to free up.
        const ERROR_PIPE_BUSY: i32 = 231;
        let start = std::time::Instant::now();
        let pipe = loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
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
        exchange(pipe, cmd)
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn pipe_names_are_per_user_and_safe() {
        assert_eq!(pipe_path("Ana"), r"\\.\pipe\app.rafaga.desktop.ipc.Ana");
        assert_eq!(
            pipe_path(r"a b\c"),
            r"\\.\pipe\app.rafaga.desktop.ipc.a_b_c"
        );
        assert_ne!(pipe_path("ana"), pipe_path("luis"));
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
