//! Native Messaging host: Chrome starts it, writes framed JSON messages to
//! stdin and reads framed replies from stdout. Each message is a
//! `rafaga_ipc::Request`; it is forwarded to the running app over the local
//! IPC socket, and the app's `Response` goes back to the browser.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rafaga_ipc::{Command, Response};

/// Chrome limits messages to the host at 64 MiB; ours are tiny, so refuse
/// anything above this to avoid buffering junk.
pub const MAX_IN: u32 = 1024 * 1024;

/// Replies to the browser are capped at 1 MiB by Chrome.
pub const MAX_OUT: usize = 1024 * 1024;

/// Reads one framed message; `None` at a clean EOF (browser closed the port).
pub fn read_message(r: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_ne_bytes(len);
    if len > MAX_IN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf)?;
    Ok(Some(buf))
}

pub fn write_message(w: &mut impl Write, json: &[u8]) -> io::Result<()> {
    if json.len() > MAX_OUT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "reply too large",
        ));
    }
    w.write_all(&(json.len() as u32).to_ne_bytes())?;
    w.write_all(json)?;
    w.flush()
}

/// How the host reaches the app; swapped out in tests.
pub trait App {
    fn send(&self, cmd: Command) -> io::Result<Response>;
    /// Starts the app in the background; returns false if it cannot.
    fn launch(&self) -> bool;
}

/// The real app behind the IPC socket or pipe.
pub struct SocketApp {
    /// Where the app listens, looked up on every send: on Windows the pipe
    /// name and key change each time the app starts (see
    /// `rafaga_ipc::PIPE_FILE`), and `None` means it is not running.
    pub endpoint: fn() -> Option<rafaga_ipc::Endpoint>,
    pub timeout: Duration,
}

impl App for SocketApp {
    fn send(&self, cmd: Command) -> io::Result<Response> {
        let Some(endpoint) = (self.endpoint)() else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "app not running"));
        };
        #[cfg(any(unix, windows))]
        {
            rafaga_ipc::client::send_to(&endpoint, cmd, self.timeout)
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (endpoint, cmd);
            Err(io::Error::other("not supported on this platform yet"))
        }
    }

    fn launch(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            // -g: do not bring it to the front; the download just starts.
            std::process::Command::new("/usr/bin/open")
                .args(["-g", "-b", rafaga_ipc::APP_ID])
                .status()
                .is_ok_and(|s| s.success())
        }
        #[cfg(windows)]
        {
            let Some(host) = std::env::current_exe().ok() else {
                return false;
            };
            match app_beside(&host, |p| p.is_file()) {
                Some(app) => launch_detached(&app),
                None => false,
            }
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            false
        }
    }
}

/// Windows: names the app's exe may have next to `rafaga-host.exe` (Tauri
/// installs the host as a sidecar in the app's folder; the exe takes the
/// product name or the Cargo binary name depending on the bundler).
pub const WINDOWS_APP_EXES: &[&str] = &["Ráfaga.exe", "rafaga-desktop.exe"];

/// The app's exe in the host's folder, if one is there.
pub fn app_beside(host: &Path, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let dir = host.parent()?;
    WINDOWS_APP_EXES
        .iter()
        .map(|n| dir.join(n))
        .find(|p| exists(p))
}

/// Starts the app so it outlives the host, by asking Explorer to open it.
///
/// A child of ours would inherit the browser's stdin/stdout pipes (Windows
/// passes on every inheritable handle, even with `Stdio::null()`), so the
/// browser would never see the host's end of the conversation close. It
/// would also be in the browser's job object, which kills its processes
/// when the host exits. Explorer hands the exe to the user's running shell,
/// which has neither.
#[cfg(windows)]
fn launch_detached(app: &Path) -> bool {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return false;
    };
    std::process::Command::new(Path::new(&root).join("explorer.exe"))
        .arg(app)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}

/// Handles one message from the browser.
pub fn handle(app: &impl App, raw: &[u8], launch_wait: Duration) -> Response {
    let text = match std::str::from_utf8(raw) {
        Ok(t) => t,
        Err(_) => return Response::error("message is not UTF-8"),
    };
    let req = match rafaga_ipc::parse_request(text) {
        Ok(r) => r,
        Err(e) => return Response::error(e),
    };
    // A status check must not start the app; actions may.
    let may_launch = !matches!(req.cmd, Command::Ping);
    match app.send(req.cmd.clone()) {
        Ok(r) => r,
        // It is running but slow, and may already have taken the request:
        // asking again could add the download twice.
        Err(e) if timed_out(&e) => Response::error("appTimedOut"),
        Err(_) if may_launch && app.launch() => {
            let deadline = Instant::now() + launch_wait;
            loop {
                std::thread::sleep(Duration::from_millis(200));
                match app.send(req.cmd.clone()) {
                    Ok(r) => return r,
                    Err(e) if timed_out(&e) => return Response::error("appTimedOut"),
                    Err(_) if Instant::now() < deadline => continue,
                    Err(e) => return not_running(&e),
                }
            }
        }
        Err(e) => not_running(&e),
    }
}

/// A Unix socket's read timeout reports `WouldBlock`.
fn timed_out(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}

fn not_running(e: &io::Error) -> Response {
    Response {
        error: Some(format!("appNotRunning: {e}")),
        ..Response::error("")
    }
}

/// Serves messages until the browser closes stdin.
pub fn run(app: &impl App, input: &mut impl Read, output: &mut impl Write) -> io::Result<()> {
    while let Some(msg) = read_message(input)? {
        let reply = handle(app, &msg, Duration::from_secs(10));
        let json = serde_json::to_vec(&reply).map_err(io::Error::other)?;
        write_message(output, &json)?;
    }
    Ok(())
}

/// Chrome passes the caller's origin as the first argument.
pub fn origin_allowed(origin: &str) -> bool {
    rafaga_ipc::ALLOWED_EXTENSION_ORIGINS.contains(&origin)
}

/// Whether the browser started us for an allowed extension. `args` are the
/// arguments after the program name: Chromium passes the caller's origin
/// first (Windows adds `--parent-window=…`); Firefox passes the path of
/// the host manifest, then the add-on ID.
pub fn caller_allowed(args: &[String]) -> bool {
    match args {
        [origin, ..] if origin_allowed(origin) => true,
        [_manifest, id, ..] => rafaga_ipc::ALLOWED_FIREFOX_IDS.contains(&id.as_str()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_the_app_next_to_the_host() {
        let dir = Path::new("Program Files").join("Ráfaga");
        let host = dir.join("rafaga-host.exe");
        let host = host.as_path();
        let found = app_beside(host, |p| p.ends_with("rafaga-desktop.exe"));
        assert_eq!(found, Some(dir.join("rafaga-desktop.exe")));
        assert_eq!(app_beside(host, |_| false), None);
    }

    use std::cell::Cell;
    use std::io::Cursor;

    use super::*;

    fn frame(json: &str) -> Vec<u8> {
        let mut v = (json.len() as u32).to_ne_bytes().to_vec();
        v.extend_from_slice(json.as_bytes());
        v
    }

    struct Fake {
        running: Cell<bool>,
        launches: Cell<u32>,
        can_launch: bool,
    }

    impl App for Fake {
        fn send(&self, cmd: Command) -> io::Result<Response> {
            if !self.running.get() {
                return Err(io::Error::new(io::ErrorKind::ConnectionRefused, "refused"));
            }
            Ok(match cmd {
                Command::Ping => Response {
                    version: Some("1".into()),
                    ..Response::ok()
                },
                Command::Add { .. } => Response {
                    id: Some(3),
                    ..Response::ok()
                },
                Command::Show => Response::ok(),
            })
        }
        fn launch(&self) -> bool {
            self.launches.set(self.launches.get() + 1);
            if self.can_launch {
                self.running.set(true);
            }
            self.can_launch
        }
    }

    fn fake(running: bool, can_launch: bool) -> Fake {
        Fake {
            running: Cell::new(running),
            launches: Cell::new(0),
            can_launch,
        }
    }

    #[test]
    fn framing_round_trip_and_eof() {
        let mut input = Cursor::new(
            [
                frame(r#"{"v":1,"cmd":"ping"}"#),
                frame(r#"{"v":1,"cmd":"show"}"#),
            ]
            .concat(),
        );
        let mut out = Vec::new();
        run(&fake(true, false), &mut input, &mut out).unwrap();
        let mut r = Cursor::new(out);
        let a: Response = serde_json::from_slice(&read_message(&mut r).unwrap().unwrap()).unwrap();
        let b: Response = serde_json::from_slice(&read_message(&mut r).unwrap().unwrap()).unwrap();
        assert_eq!(a.version.as_deref(), Some("1"));
        assert!(b.ok);
        assert!(read_message(&mut r).unwrap().is_none());
    }

    #[test]
    fn rejects_oversized_frames() {
        let mut input = Cursor::new((MAX_IN + 1).to_ne_bytes().to_vec());
        assert!(read_message(&mut input).is_err());
    }

    #[test]
    fn launches_app_for_actions_not_for_ping() {
        let app = fake(false, true);
        let ping = handle(&app, br#"{"v":1,"cmd":"ping"}"#, Duration::from_secs(1));
        assert!(!ping.ok);
        assert!(ping.error.unwrap().starts_with("appNotRunning"));
        assert_eq!(app.launches.get(), 0);

        let add = handle(
            &app,
            br#"{"v":1,"cmd":"add","url":"https://a.com/x"}"#,
            Duration::from_secs(1),
        );
        assert_eq!(add.id, Some(3));
        assert_eq!(app.launches.get(), 1);
    }

    #[test]
    fn reports_not_running_when_launch_fails() {
        let app = fake(false, false);
        let add = handle(
            &app,
            br#"{"v":1,"cmd":"add","url":"https://a.com/x"}"#,
            Duration::from_millis(300),
        );
        assert!(add.error.unwrap().starts_with("appNotRunning"));
    }

    #[test]
    fn a_slow_app_is_not_asked_twice() {
        struct Slow(Cell<u32>);
        impl App for Slow {
            fn send(&self, _: Command) -> io::Result<Response> {
                self.0.set(self.0.get() + 1);
                Err(io::ErrorKind::TimedOut.into())
            }
            fn launch(&self) -> bool {
                panic!("the app is already running");
            }
        }
        let app = Slow(Cell::new(0));
        let add = handle(
            &app,
            br#"{"v":1,"cmd":"add","url":"https://a.com/x"}"#,
            Duration::from_secs(1),
        );
        assert_eq!(add.error.as_deref(), Some("appTimedOut"));
        assert_eq!(app.0.get(), 1);
    }

    #[test]
    fn bad_messages_get_errors() {
        let app = fake(true, false);
        assert!(!handle(&app, b"\xff", Duration::ZERO).ok);
        assert!(!handle(&app, br#"{"v":7,"cmd":"ping"}"#, Duration::ZERO).ok);
        assert!(!handle(&app, br#"{"cmd":"ping"}"#, Duration::ZERO).ok);
    }

    #[test]
    fn origins() {
        assert!(origin_allowed(
            "chrome-extension://ainagiklncgpdkflibpglikofiggiean/"
        ));
        assert!(!origin_allowed("chrome-extension://evil/"));
        assert!(!origin_allowed(""));
    }

    #[test]
    fn callers_from_chromium_and_firefox() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let chrome = "chrome-extension://ainagiklncgpdkflibpglikofiggiean/";
        assert!(caller_allowed(&args(&[chrome])));
        assert!(caller_allowed(&args(&[chrome, "--parent-window=0"])));
        let manifest = "/Users/x/Library/Application Support/Mozilla/NativeMessagingHosts/app.rafaga.host.json";
        assert!(caller_allowed(&args(&[
            manifest,
            "rafaga@davidmenendez.dev"
        ])));
        assert!(!caller_allowed(&args(&[manifest, "evil@example.com"])));
        assert!(!caller_allowed(&args(&["chrome-extension://evil/"])));
        assert!(!caller_allowed(&args(&[])));
    }
}
