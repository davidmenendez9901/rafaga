//! Sprint 9: speed limits on real downloads.

use std::sync::Arc;
use std::time::{Duration, Instant};

use rafaga_core::db::Db;
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, EngineConfig};
use rafaga_testkit::{Content, ServerConfig, TestServer};
use tokio_util::sync::CancellationToken;

fn engine() -> Engine {
    Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig {
            connections: 4,
            min_split: 64 * 1024,
            block_size: 64 * 1024,
            ..Default::default()
        },
    )
    .unwrap()
}

async fn timed_download(e: &Engine, url: &str, dir: &std::path::Path) -> (i64, Duration) {
    let id = e
        .add(
            url,
            &AddOptions {
                dir: dir.to_path_buf(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let start = Instant::now();
    e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    (id, start.elapsed())
}

#[tokio::test(flavor = "multi_thread")]
async fn global_limit_caps_all_connections_together() {
    let len = 768 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 21 },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine();
    e.set_global_limit(256 * 1024);
    let (_, took) = timed_download(&e, &server.url("a.bin"), tmp.path()).await;
    // 768 KiB at 256 KiB/s ≈ 3 s (minus the initial burst).
    assert!(took >= Duration::from_millis(2500), "{took:?}");
    assert!(took <= Duration::from_secs(6), "{took:?}");
    assert_eq!(
        std::fs::metadata(tmp.path().join("a.bin")).unwrap().len(),
        len
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn own_limit_applies_and_unlimited_is_fast() {
    let len = 512 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 22 },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine();
    let (_, fast) = timed_download(&e, &server.url("fast.bin"), tmp.path()).await;
    assert!(fast < Duration::from_secs(1), "{fast:?}");

    let id = e
        .add(
            &server.url("slow.bin"),
            &AddOptions {
                dir: tmp.path().to_path_buf(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    e.set_download_limit(id, 256 * 1024).unwrap();
    assert_eq!(e.db().get(id).unwrap().unwrap().speed_limit, 256 * 1024);
    let start = Instant::now();
    e.run(id, CancellationToken::new(), |_| {}).await.unwrap();
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(1500), "{took:?}");
}
