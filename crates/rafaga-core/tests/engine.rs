use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rafaga_core::db::{Db, Status};
use rafaga_core::storage::{FsBackend, Storage, StorageBackend};
use rafaga_core::{AddOptions, Engine, EngineConfig, Error, RunOutcome};
use rafaga_testkit::{ServerConfig, TestServer, test_content};
use tokio_util::sync::CancellationToken;

/// Single-connection engine: these tests cover the one-connection path
/// (multi-connection behavior lives in tests/multi.rs).
fn engine(backend: Arc<dyn StorageBackend>) -> Engine {
    Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        backend,
        EngineConfig {
            connections: 1,
            ..Default::default()
        },
    )
    .unwrap()
}

fn opts(dir: &Path) -> AddOptions {
    AddOptions {
        dir: dir.to_path_buf(),
        ..Default::default()
    }
}

#[tokio::test]
async fn downloads_whole_file() {
    let content = test_content(3 * 1024 * 1024 + 17, 1);
    let server = TestServer::start(content.clone(), ServerConfig::default()).await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Arc::new(FsBackend));

    let id = e
        .add(&server.url("dir/file.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    let out = e.run(id, CancellationToken::new(), |_| {}).await.unwrap();

    assert_eq!(out, RunOutcome::Completed);
    let d = e.db().get(id).unwrap().unwrap();
    assert_eq!(d.status, Status::Completed);
    assert_eq!(d.file_path, tmp.path().join("file.bin"));
    assert_eq!(std::fs::read(&d.file_path).unwrap(), content);
    assert_eq!(e.db().downloaded(id).unwrap(), content.len() as u64);
}

#[tokio::test]
async fn uses_content_disposition_and_avoids_collisions() {
    let server = TestServer::start(
        test_content(1000, 2),
        ServerConfig {
            content_disposition: Some("attachment; filename=\"report.pdf\"".into()),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("report.pdf"), b"existing").unwrap();
    let e = engine(Arc::new(FsBackend));

    let a = e.add(&server.url("x"), &opts(tmp.path())).await.unwrap();
    let b = e.add(&server.url("x"), &opts(tmp.path())).await.unwrap();
    let pa = e.db().get(a).unwrap().unwrap().file_path;
    let pb = e.db().get(b).unwrap().unwrap().file_path;
    assert_eq!(pa, tmp.path().join("report (1).pdf"));
    assert_eq!(pb, tmp.path().join("report (2).pdf"));
}

#[tokio::test]
async fn resumes_after_cancel_without_redownloading() {
    let content = test_content(2 * 1024 * 1024, 3);
    let server = TestServer::start(
        content.clone(),
        ServerConfig {
            rate: Some(1024 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Arc::new(FsBackend));
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();

    let cancel = CancellationToken::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1300)).await;
        c.cancel();
    });
    assert_eq!(e.run(id, cancel, |_| {}).await.unwrap(), RunOutcome::Paused);
    assert_eq!(e.db().status(id).unwrap(), Some(Status::Paused));
    let partial = e.db().downloaded(id).unwrap();
    assert!(partial > 0 && partial < content.len() as u64, "{partial}");

    server.update_config(|c| c.rate = None);
    let out = e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    assert_eq!(out, RunOutcome::Completed);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(std::fs::read(path).unwrap(), content);
}

#[tokio::test]
async fn pause_requested_through_database_stops_run() {
    let content = test_content(4 * 1024 * 1024, 4);
    let server = TestServer::start(
        content,
        ServerConfig {
            rate: Some(512 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("state.db");
    let e = Engine::new(Arc::new(Db::open(&db_path).unwrap()), Arc::new(FsBackend)).unwrap();
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();

    // Another handle (as another process would) requests the pause.
    let other = Engine::new(Arc::new(Db::open(&db_path).unwrap()), Arc::new(FsBackend)).unwrap();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        other.pause(id).unwrap();
    });
    let out = tokio::time::timeout(
        Duration::from_secs(5),
        e.run(id, CancellationToken::new(), |_| {}),
    )
    .await
    .expect("run should stop after pause")
    .unwrap();
    assert_eq!(out, RunOutcome::Paused);
}

#[tokio::test]
async fn restarts_when_server_has_no_range_support() {
    let content = test_content(2 * 1024 * 1024, 5);
    let server = TestServer::start(
        content.clone(),
        ServerConfig {
            rate: Some(1024 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Arc::new(FsBackend));
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        c.cancel();
    });
    e.run(id, cancel, |_| {}).await.unwrap();

    server.update_config(|c| {
        c.rate = None;
        c.accept_ranges = false;
    });
    e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(std::fs::read(path).unwrap(), content);
}

#[tokio::test]
async fn blocks_resume_when_file_changed_on_server() {
    let server = TestServer::start(
        test_content(2 * 1024 * 1024, 6),
        ServerConfig {
            rate: Some(1024 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Arc::new(FsBackend));
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        c.cancel();
    });
    e.run(id, cancel, |_| {}).await.unwrap();

    server.update_config(|c| c.etag = Some("\"v2\"".into()));
    let err = e
        .run(id, CancellationToken::new(), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, Error::ResumeBlocked(_)), "{err}");
    let d = e.db().get(id).unwrap().unwrap();
    assert_eq!(d.status, Status::Failed);
    assert!(d.error.unwrap().contains("ETag"));
}

#[tokio::test]
async fn downloads_when_length_is_unknown() {
    let content = test_content(500_000, 7);
    let server = TestServer::start(
        content.clone(),
        ServerConfig {
            accept_ranges: false,
            hide_length: true,
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Arc::new(FsBackend));
    let id = e
        .add(&server.url("stream"), &opts(tmp.path()))
        .await
        .unwrap();
    assert_eq!(e.db().get(id).unwrap().unwrap().total_size, None);
    e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(std::fs::read(path).unwrap(), content);
}

/// Backend that reports a nearly full disk.
struct FullDisk;

impl StorageBackend for FullDisk {
    fn open(&self, path: &Path) -> io::Result<Arc<dyn Storage>> {
        FsBackend.open(path)
    }
    fn available_space(&self, _: &Path) -> io::Result<u64> {
        Ok(10)
    }
    fn exists(&self, path: &Path) -> bool {
        FsBackend.exists(path)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        FsBackend.remove(path)
    }
}

#[tokio::test]
async fn refuses_when_disk_is_full() {
    let server = TestServer::start(test_content(1000, 8), ServerConfig::default()).await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Arc::new(FullDisk));
    let err = e
        .add(&server.url("f"), &opts(tmp.path()))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::InsufficientSpace {
                needed: 1000,
                available: 10
            }
        ),
        "{err}"
    );
}

#[tokio::test]
async fn http_errors_are_reported() {
    let e = engine(Arc::new(FsBackend));
    let tmp = tempfile::tempdir().unwrap();
    let err = e.add("not a url", &opts(tmp.path())).await.unwrap_err();
    assert!(matches!(err, Error::InvalidUrl(_)));
}

/// A login page served where a file was expected (Safari cannot hand over
/// HttpOnly session cookies): refused before anything is written.
#[tokio::test]
async fn refuses_a_web_page_instead_of_the_file() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf).await;
                let body = "<!doctype html><title>Sign in</title>";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes()).await;
            });
        }
    });
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Arc::new(FsBackend));
    let err = e
        .add(
            &format!("http://{addr}/private/invoice.pdf"),
            &opts(tmp.path()),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::WebPageInsteadOfFile(n) if n == "invoice.pdf"),
        "{err}"
    );
    assert!(e.db().list().unwrap().is_empty());
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
}
