//! Sprint 4: slow and unstable networks.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rafaga_core::db::{Db, Status};
use rafaga_core::retry::RetryPolicy;
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, EngineConfig, Error, RunOutcome};
use rafaga_testkit::{Content, ServerConfig, TestServer, generated_chunk};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

fn fast_retry(max: Option<u32>) -> RetryPolicy {
    RetryPolicy {
        max_retries: max,
        base_delay: Duration::from_millis(50),
        max_delay: Duration::from_millis(300),
    }
}

fn engine(connections: usize, retry: RetryPolicy, stall: Duration) -> Engine {
    Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig {
            connections,
            min_split: 64 * 1024,
            retry,
            stall_timeout: stall,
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

fn sha(len: u64, seed: u64) -> String {
    let mut h = Sha256::new();
    h.update(generated_chunk(seed, 0, len as usize));
    hex(&h.finalize())
}

fn file_sha(path: &Path) -> String {
    hex(&Sha256::digest(std::fs::read(path).unwrap()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

async fn finish(e: &Engine, id: i64) -> rafaga_core::Result<RunOutcome> {
    tokio::time::timeout(
        Duration::from_secs(60),
        e.run(id, CancellationToken::new(), |_| {}),
    )
    .await
    .expect("download hung")
}

#[tokio::test(flavor = "multi_thread")]
async fn survives_repeated_network_drops() {
    let len = 4 * 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 1 },
        ServerConfig {
            rate: Some(512 * 1024),
            drop_every: Some(Duration::from_millis(700)),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(4, fast_retry(Some(5)), Duration::from_secs(5));
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();

    assert_eq!(finish(&e, id).await.unwrap(), RunOutcome::Completed);
    assert!(server.drops() >= 2, "only {} drops", server.drops());
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha(&path), sha(len, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn reconnects_stalled_connections() {
    let len = 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 2 },
        ServerConfig {
            stall_after: Some(100 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(2, fast_retry(Some(3)), Duration::from_millis(300));
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();

    assert_eq!(finish(&e, id).await.unwrap(), RunOutcome::Completed);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha(&path), sha(len, 2));
}

#[tokio::test(flavor = "multi_thread")]
async fn retries_server_errors_with_retry_after() {
    let len = 512 * 1024;
    let server =
        TestServer::start(Content::Generated { len, seed: 3 }, ServerConfig::default()).await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(2, fast_retry(Some(5)), Duration::from_secs(5));
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();

    // Every connection refused twice (503 + Retry-After: 1).
    server.fail_next(2, 503);
    let started = std::time::Instant::now();
    assert_eq!(finish(&e, id).await.unwrap(), RunOutcome::Completed);
    assert!(
        started.elapsed() >= Duration::from_millis(900),
        "Retry-After ignored"
    );
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha(&path), sha(len, 3));
}

#[tokio::test(flavor = "multi_thread")]
async fn single_connection_path_retries() {
    let len = 300_000;
    let server = TestServer::start(
        Content::Generated { len, seed: 4 },
        ServerConfig {
            accept_ranges: false,
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(4, fast_retry(Some(5)), Duration::from_secs(5));
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();
    server.fail_next(3, 502);
    assert_eq!(finish(&e, id).await.unwrap(), RunOutcome::Completed);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha(&path), sha(len, 4));
}

#[tokio::test(flavor = "multi_thread")]
async fn gives_up_after_max_retries() {
    let server = TestServer::start(
        Content::Generated {
            len: 200_000,
            seed: 5,
        },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(1, fast_retry(Some(2)), Duration::from_secs(5));
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();
    server.fail_next(100, 500);
    let err = finish(&e, id).await.unwrap_err();
    assert!(matches!(err, Error::Status(500)), "{err}");
    assert_eq!(e.db().status(id).unwrap(), Some(Status::Failed));
}

#[tokio::test(flavor = "multi_thread")]
async fn pausing_during_backoff_is_immediate() {
    let server = TestServer::start(
        Content::Generated {
            len: 200_000,
            seed: 6,
        },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let slow = RetryPolicy {
        max_retries: None,
        base_delay: Duration::from_secs(60),
        max_delay: Duration::from_secs(60),
    };
    let e = engine(1, slow, Duration::from_secs(5));
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();
    server.fail_next(100, 500);
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        c.cancel();
    });
    let out = tokio::time::timeout(Duration::from_secs(5), e.run(id, cancel, |_| {}))
        .await
        .expect("cancel must interrupt the backoff")
        .unwrap();
    assert_eq!(out, RunOutcome::Paused);
}
