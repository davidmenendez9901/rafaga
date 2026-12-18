//! Runs the real `rafaga-host` binary the way Chrome does.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};

const ORIGIN: &str = "chrome-extension://ainagiklncgpdkflibpglikofiggiean/";

fn frame(json: &str) -> Vec<u8> {
    let mut v = (json.len() as u32).to_ne_bytes().to_vec();
    v.extend_from_slice(json.as_bytes());
    v
}

#[test]
fn forwards_to_the_app_socket() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("t.sock");
    let listener = UnixListener::bind(&sock).unwrap();
    // A fake app: answers one request with the id 42 and echoes the URL.
    let server = std::thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&s).read_line(&mut line).unwrap();
        (&s).write_all(b"{\"ok\":true,\"id\":42}\n").unwrap();
        line
    });

    let mut child = Command::new(env!("CARGO_BIN_EXE_rafaga-host"))
        .arg(ORIGIN)
        .env("RAFAGA_IPC_SOCKET", &sock)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&frame(
            r#"{"v":1,"cmd":"add","url":"https://example.com/a.zip","cookies":"s=1"}"#,
        ))
        .unwrap(); // stdin dropped: EOF after one message
    let mut out = Vec::new();
    child.stdout.take().unwrap().read_to_end(&mut out).unwrap();
    assert!(child.wait().unwrap().success());

    let len = u32::from_ne_bytes(out[..4].try_into().unwrap()) as usize;
    let reply: serde_json::Value = serde_json::from_slice(&out[4..4 + len]).unwrap();
    assert_eq!(reply["id"], 42);
    let forwarded = server.join().unwrap();
    assert!(forwarded.contains("https://example.com/a.zip"));
    assert!(forwarded.contains(r#""cookies":"s=1""#));
}

#[test]
fn refuses_unknown_callers() {
    let status = Command::new(env!("CARGO_BIN_EXE_rafaga-host"))
        .arg("chrome-extension://someoneelse/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}
