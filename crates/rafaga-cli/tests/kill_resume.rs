//! Sprint 2/3 AC at the process level: kill the CLI (SIGKILL) mid-download
//! with 8 connections, resume, and the file matches the original byte for byte.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use rafaga_core::db::{Db, Status};
use rafaga_testkit::{ServerConfig, TestServer, test_content};
use tokio::process::{Child, Command};

fn rafaga(data_dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rafaga"));
    cmd.arg("--data-dir")
        .arg(data_dir)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    cmd
}

/// Lets the child download for `secs`, then kills it (SIGKILL on Unix).
async fn kill_after(mut child: Child, secs: f64) {
    tokio::time::sleep(Duration::from_secs_f64(secs)).await;
    assert!(child.try_wait().unwrap().is_none(), "finished too early");
    child.kill().await.unwrap();
}

fn progress(data_dir: &Path) -> u64 {
    let db = Db::open(&data_dir.join("state.db")).unwrap();
    assert!(
        db.segments(1).unwrap().len() > 1,
        "expected several segments"
    );
    db.downloaded(1).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn killed_twice_resumes_and_matches_byte_for_byte() {
    let content = test_content(40 * 1024 * 1024 + 123, 42);
    let server = TestServer::start(
        content.clone(),
        ServerConfig {
            // 8 connections × 512 KiB/s ≈ 4 MiB/s: about 10 s for the whole file.
            rate: Some(512 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let out = tmp.path().join("out");
    let out_s = out.to_str().unwrap();
    let url = server.url("big.bin");

    // 1st run, killed.
    let child = rafaga(&data, &["-n", "8", "add", &url, "-o", out_s])
        .spawn()
        .unwrap();
    kill_after(child, 3.0).await;
    let p1 = progress(&data);
    assert!(p1 > 0, "progress must be persisted before the kill");

    // 2nd run resumes, killed again.
    let child = rafaga(&data, &["-n", "8", "resume", "1"]).spawn().unwrap();
    kill_after(child, 3.0).await;
    let p2 = progress(&data);
    assert!(
        p2 > p1,
        "second run must continue, not restart ({p1} → {p2})"
    );

    // 3rd run finishes.
    server.update_config(|c| c.rate = None);
    let status = rafaga(&data, &["resume", "1"]).status().await.unwrap();
    assert!(status.success());

    let db = Db::open(&data.join("state.db")).unwrap();
    let d = db.get(1).unwrap().unwrap();
    assert_eq!(d.status, Status::Completed);
    let got = std::fs::read(&d.file_path).unwrap();
    assert_eq!(got.len(), content.len());
    assert!(got == content, "file differs from the original");
}

#[tokio::test(flavor = "multi_thread")]
async fn list_pause_and_rm() {
    let server = TestServer::start(test_content(1000, 1), ServerConfig::default()).await;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let out = tmp.path().join("out");
    let url = server.url("small.bin");

    let ok = |s: std::process::ExitStatus| assert!(s.success());
    ok(rafaga(
        &data,
        &["add", &url, "-o", out.to_str().unwrap(), "--no-start"],
    )
    .status()
    .await
    .unwrap());
    ok(rafaga(&data, &["pause", "1"]).status().await.unwrap());
    let listed = rafaga(&data, &["list"])
        .stdout(Stdio::piped())
        .output()
        .await
        .unwrap();
    let text = String::from_utf8(listed.stdout).unwrap();
    assert!(
        text.contains("paused") && text.contains("small.bin"),
        "{text}"
    );

    ok(rafaga(&data, &["resume", "1"]).status().await.unwrap());
    assert!(out.join("small.bin").exists());
    ok(rafaga(&data, &["rm", "1", "--delete-file"])
        .status()
        .await
        .unwrap());
    assert!(!out.join("small.bin").exists());
    let missing = rafaga(&data, &["rm", "1"]).status().await.unwrap();
    assert!(!missing.success());
}
