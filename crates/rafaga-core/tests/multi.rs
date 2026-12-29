//! Sprint 3: multi-connection downloads and dynamic splitting.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rafaga_core::db::{Checksum, ChecksumAlgo, Db, Status};
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, EngineConfig, Error, RunOutcome};
use rafaga_testkit::{Content, ServerConfig, TestServer, generated_chunk};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

fn engine(connections: usize, min_split: u64) -> Engine {
    Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig {
            connections,
            min_split,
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

fn generated(len: u64, seed: u64) -> Content {
    Content::Generated { len, seed }
}

fn expected_sha256(len: u64, seed: u64) -> String {
    let mut h = Sha256::new();
    let mut off = 0;
    while off < len {
        let n = (len - off).min(4 * 1024 * 1024);
        h.update(generated_chunk(seed, off, n as usize));
        off += n;
    }
    hex(&h.finalize())
}

fn file_sha256(path: &Path) -> String {
    hex(&Sha256::digest(std::fs::read(path).unwrap()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn cancel_after(ms: u64) -> CancellationToken {
    let t = CancellationToken::new();
    let c = t.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        c.cancel();
    });
    t
}

#[tokio::test(flavor = "multi_thread")]
async fn uses_eight_distinct_connections() {
    let len = 16 * 1024 * 1024;
    let server = TestServer::start(
        generated(len, 1),
        ServerConfig {
            rate: Some(4 * 1024 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(8, 256 * 1024);
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    server.reset_peak();

    let out = e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    assert_eq!(out, RunOutcome::Completed);
    assert_eq!(
        server.peak_connections(),
        8,
        "8 segments must use 8 TCP sockets"
    );
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha256(&path), expected_sha256(len, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn splits_dynamically_when_connections_finish() {
    let len = 8 * 1024 * 1024;
    // The last quarter is slow, so the other connections finish first and
    // split it (unthrottled, all four could finish together on a busy machine).
    let server = TestServer::start(
        generated(len, 2),
        ServerConfig {
            rate: Some(2 * 1024 * 1024),
            slow_from: Some(len * 3 / 4),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(4, 64 * 1024);
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();

    e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    let segs = e.db().segments(id).unwrap();
    assert!(
        segs.len() > 4,
        "expected extra splits, got {} segments",
        segs.len()
    );
    // Segments tile the file exactly and are all complete.
    let mut next = 0;
    for s in &segs {
        assert_eq!(s.start, next);
        let end = s.end.unwrap();
        assert_eq!(s.downloaded, end - s.start + 1);
        next = end + 1;
    }
    assert_eq!(next, len);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha256(&path), expected_sha256(len, 2));
}

#[tokio::test(flavor = "multi_thread")]
async fn resumes_multi_segment_download() {
    let len = 24 * 1024 * 1024;
    let server = TestServer::start(
        generated(len, 3),
        ServerConfig {
            rate: Some(1024 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(8, 256 * 1024);
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();

    assert_eq!(
        e.run(id, cancel_after(1500), |_| {}).await.unwrap(),
        RunOutcome::Paused
    );
    let first = e.db().downloaded(id).unwrap();
    assert!(first > 0);
    assert_eq!(
        e.run(id, cancel_after(1500), |_| {}).await.unwrap(),
        RunOutcome::Paused
    );
    let second = e.db().downloaded(id).unwrap();
    assert!(second > first, "{first} → {second}");

    server.update_config(|c| c.rate = None);
    assert_eq!(
        e.run(id, CancellationToken::new(), |_| {}).await.unwrap(),
        RunOutcome::Completed
    );
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(std::fs::metadata(&path).unwrap().len(), len);
    assert_eq!(file_sha256(&path), expected_sha256(len, 3));
}

#[tokio::test(flavor = "multi_thread")]
async fn reduces_connections_when_server_answers_429() {
    let len = 16 * 1024 * 1024;
    let server = TestServer::start(
        generated(len, 6),
        ServerConfig {
            rate: Some(2 * 1024 * 1024),
            max_connections: Some(3),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(8, 256 * 1024);
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    let out = e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    assert_eq!(out, RunOutcome::Completed);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha256(&path), expected_sha256(len, 6));
}

/// Resuming probes the server first; a busy answer there must be retried,
/// not fail the download (seen on a public mirror after many downloads).
#[tokio::test(flavor = "multi_thread")]
async fn a_busy_server_at_probe_time_is_retryable() {
    let server = TestServer::start(
        generated(1024, 1),
        ServerConfig {
            max_connections: Some(0),
            ..Default::default()
        },
    )
    .await;
    let e = engine(1, 64 * 1024);
    let err = e
        .probe(&server.url("f.bin"), &Default::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, rafaga_core::Error::Throttled { status: 429, .. }),
        "{err:?}"
    );
    assert!(rafaga_core::retry::is_retryable(&err));
}

#[tokio::test(flavor = "multi_thread")]
async fn single_connection_on_range_server() {
    let len = 3 * 1024 * 1024;
    let server = TestServer::start(generated(len, 4), ServerConfig::default()).await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(1, 64 * 1024);
    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    assert_eq!(e.db().segments(id).unwrap().len(), 1);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha256(&path), expected_sha256(len, 4));
}

#[tokio::test(flavor = "multi_thread")]
async fn verifies_checksums() {
    let len = 2 * 1024 * 1024;
    let server = TestServer::start(generated(len, 5), ServerConfig::default()).await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(4, 64 * 1024);

    let good = AddOptions {
        checksum: Some(Checksum {
            algo: ChecksumAlgo::Sha256,
            hex: expected_sha256(len, 5),
        }),
        ..opts(tmp.path())
    };
    let id = e.add(&server.url("good.bin"), &good).await.unwrap();
    e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    assert_eq!(e.db().status(id).unwrap(), Some(Status::Completed));

    let bad = AddOptions {
        checksum: Some(Checksum {
            algo: ChecksumAlgo::Sha256,
            hex: "00".repeat(32),
        }),
        ..opts(tmp.path())
    };
    let id = e.add(&server.url("bad.bin"), &bad).await.unwrap();
    let err = e
        .run(id, CancellationToken::new(), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, Error::ChecksumMismatch { .. }), "{err}");
    assert_eq!(e.db().status(id).unwrap(), Some(Status::Failed));
}

/// Sprint 3 AC at full size: 1 GB, 8 connections, killed twice, SHA-256
/// matches. Heavy (≈1 GB on disk), so run explicitly:
/// `cargo test -p rafaga-core --release --test multi -- --ignored`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn one_gigabyte_eight_connections_interrupted_twice() {
    let len: u64 = 1024 * 1024 * 1024;
    let server = TestServer::start(
        generated(len, 1234),
        ServerConfig {
            rate: Some(12 * 1024 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(8, 1024 * 1024);
    let id = e
        .add(&server.url("big.iso"), &opts(tmp.path()))
        .await
        .unwrap();

    server.reset_peak();
    assert_eq!(
        e.run(id, cancel_after(3000), |_| {}).await.unwrap(),
        RunOutcome::Paused
    );
    assert_eq!(server.peak_connections(), 8);
    let first = e.db().downloaded(id).unwrap();
    assert_eq!(
        e.run(id, cancel_after(3000), |_| {}).await.unwrap(),
        RunOutcome::Paused
    );
    let second = e.db().downloaded(id).unwrap();
    assert!(0 < first && first < second && second < len);

    server.update_config(|c| c.rate = None);
    assert_eq!(
        e.run(id, CancellationToken::new(), |_| {}).await.unwrap(),
        RunOutcome::Completed
    );
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(std::fs::metadata(&path).unwrap().len(), len);
    // Stream the file instead of loading 1 GB.
    let mut h = Sha256::new();
    let mut f = std::fs::File::open(&path).unwrap();
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    loop {
        let n = std::io::Read::read(&mut f, &mut buf).unwrap();
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    assert_eq!(hex(&h.finalize()), expected_sha256(len, 1234));
}
