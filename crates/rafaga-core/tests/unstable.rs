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

#[tokio::test(flavor = "multi_thread")]
async fn sends_request_headers_and_clears_cookies_after_completion() {
    use rafaga_core::db::RequestOptions;
    let server = TestServer::start(
        Content::Generated {
            len: 300_000,
            seed: 7,
        },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(2, fast_retry(Some(2)), Duration::from_secs(5));
    let request = RequestOptions {
        referer: Some("https://example.org/page".into()),
        user_agent: Some("TestBrowser/1.0".into()),
        cookies: Some("session=s3cret".into()),
    };
    let o = AddOptions {
        request: request.clone(),
        ..opts(tmp.path())
    };
    let id = e.add(&server.url("f"), &o).await.unwrap();
    finish(&e, id).await.unwrap();

    let heads = server.request_heads();
    assert!(heads.len() >= 2);
    for h in &heads {
        let lower = h.to_ascii_lowercase();
        assert!(lower.contains("referer: https://example.org/page"), "{h}");
        assert!(lower.contains("user-agent: testbrowser/1.0"), "{h}");
        assert!(lower.contains("cookie: session=s3cret"), "{h}");
    }
    let d = e.db().get(id).unwrap().unwrap();
    assert_eq!(
        d.request.cookies, None,
        "cookies must be erased after completion"
    );
    assert_eq!(d.request.referer, request.referer);
}

#[tokio::test(flavor = "multi_thread")]
async fn expired_link_can_be_refreshed() {
    let len = 2 * 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 8 },
        ServerConfig {
            rate: Some(256 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(2, fast_retry(Some(2)), Duration::from_secs(5));
    let id = e
        .add(&server.url("old.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        c.cancel();
    });
    e.run(id, cancel, |_| {}).await.unwrap();
    let partial = e.db().downloaded(id).unwrap();
    assert!(partial > 0);

    // The link expires.
    server.update_config(|c| c.forbidden_path = Some("/old.bin".into()));
    let err = finish(&e, id).await.unwrap_err();
    assert!(matches!(err, Error::LinkExpired(403)), "{err}");

    // A link to a different file is rejected.
    server.set_content(Content::Generated {
        len: len + 1,
        seed: 8,
    });
    let err = e
        .refresh_url(id, &server.url("other.bin"))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::DifferentFile(_)), "{err}");

    // The same file at a new URL continues where it stopped.
    server.set_content(Content::Generated { len, seed: 8 });
    server.update_config(|c| c.rate = None);
    e.refresh_url(id, &server.url("new.bin")).await.unwrap();
    assert_eq!(e.db().status(id).unwrap(), Some(Status::Paused));
    assert!(e.db().downloaded(id).unwrap() >= partial, "progress kept");
    assert_eq!(finish(&e, id).await.unwrap(), RunOutcome::Completed);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha(&path), sha(len, 8));
}

#[tokio::test(flavor = "multi_thread")]
async fn adaptive_reduces_connections_under_errors() {
    let len = 6 * 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 9 },
        ServerConfig {
            rate: Some(256 * 1024),
            drop_every: Some(Duration::from_millis(400)),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(8, fast_retry(None), Duration::from_secs(5));
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();
    let min_conns = std::sync::Mutex::new(usize::MAX);
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;
        c.cancel();
    });
    e.run(id, cancel, |p| {
        if p.connections > 0 {
            let mut m = min_conns.lock().unwrap();
            *m = (*m).min(p.connections);
        }
    })
    .await
    .unwrap();
    let min = *min_conns.lock().unwrap();
    assert!(min < 8, "connections never went down (min {min})");
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_preset_completes_through_drops() {
    let len = 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 10 },
        ServerConfig {
            global_rate: Some(200 * 1024),
            drop_every: Some(Duration::from_millis(1500)),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let config = EngineConfig {
        retry: fast_retry(None),
        ..EngineConfig::slow()
    };
    let e = Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        config,
    )
    .unwrap();
    let id = e.add(&server.url("f"), &opts(tmp.path())).await.unwrap();
    assert_eq!(finish(&e, id).await.unwrap(), RunOutcome::Completed);
    assert!(server.drops() >= 2);
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha(&path), sha(len, 10));
}

/// Runs a slow-mode download over a link of `rate` B/s that drops every
/// `drop_every`, and checks the result byte for byte.
async fn slow_link_with_drops(len: u64, rate: u64, drop_every: Duration, min_drops: u64) {
    let server = TestServer::start(
        Content::Generated { len, seed: 50 },
        ServerConfig {
            global_rate: Some(rate),
            drop_every: Some(drop_every),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig::slow(),
    )
    .unwrap();
    let id = e
        .add(&server.url("slow.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    let limit = Duration::from_secs_f64(len as f64 / rate as f64 * 2.0 + 30.0);
    let out = tokio::time::timeout(limit, e.run(id, CancellationToken::new(), |_| {}))
        .await
        .expect("download did not finish in time")
        .unwrap();
    assert_eq!(out, RunOutcome::Completed);
    assert!(server.drops() >= min_drops, "only {} drops", server.drops());
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(file_sha(&path), sha(len, 50));
}

/// Sprint 4 AC, time-compressed: 50 KB/s link, drop every 2 s.
#[tokio::test(flavor = "multi_thread")]
async fn ac_fast_50kbps_with_frequent_drops() {
    slow_link_with_drops(300 * 1024, 50 * 1024, Duration::from_secs(2), 2).await;
}

/// Sprint 4 AC at real scale: 50 KB/s link, forced drop every minute (~85 s).
/// `cargo test -p rafaga-core --test unstable -- --ignored ac_real`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn ac_real_50kbps_drop_every_minute() {
    slow_link_with_drops(4 * 1024 * 1024, 50 * 1024, Duration::from_secs(60), 1).await;
}
