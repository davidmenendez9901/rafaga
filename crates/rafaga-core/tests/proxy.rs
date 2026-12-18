//! Sprint 4: HTTP and SOCKS5 proxies.

use std::path::Path;
use std::sync::Arc;

use rafaga_core::db::Db;
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, EngineConfig, Error, RunOutcome};
use rafaga_testkit::{Content, ServerConfig, Socks5Proxy, TestServer, generated_chunk};
use tokio_util::sync::CancellationToken;

fn engine(proxy: Option<String>) -> rafaga_core::Result<Engine> {
    Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig {
            connections: 4,
            min_split: 64 * 1024,
            proxy,
            ..Default::default()
        },
    )
}

fn opts(dir: &Path) -> AddOptions {
    AddOptions {
        dir: dir.to_path_buf(),
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_through_http_proxy() {
    let len = 1024 * 1024;
    // The test server also acts as the HTTP proxy: it serves any absolute-form request.
    let proxy =
        TestServer::start(Content::Generated { len, seed: 1 }, ServerConfig::default()).await;
    let proxy_url = proxy.url("").trim_end_matches('/').to_string();
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Some(proxy_url)).unwrap();

    // This host does not exist: only the proxy can answer.
    let id = e
        .add(
            "http://rafaga-proxy-test.invalid/file.bin",
            &opts(tmp.path()),
        )
        .await
        .unwrap();
    assert_eq!(
        e.run(id, CancellationToken::new(), |_| {}).await.unwrap(),
        RunOutcome::Completed
    );
    let heads = proxy.request_heads();
    assert!(
        heads
            .iter()
            .all(|h| h.starts_with("GET http://rafaga-proxy-test.invalid/"))
    );
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(
        std::fs::read(path).unwrap(),
        generated_chunk(1, 0, len as usize)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_through_socks5_proxy() {
    let len = 1024 * 1024;
    let server =
        TestServer::start(Content::Generated { len, seed: 2 }, ServerConfig::default()).await;
    let socks = Socks5Proxy::start().await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(Some(socks.url())).unwrap();

    let id = e
        .add(&server.url("f.bin"), &opts(tmp.path()))
        .await
        .unwrap();
    assert_eq!(
        e.run(id, CancellationToken::new(), |_| {}).await.unwrap(),
        RunOutcome::Completed
    );
    assert!(socks.tunnels() >= 2, "traffic did not go through the proxy");
    let path = e.db().get(id).unwrap().unwrap().file_path;
    assert_eq!(
        std::fs::read(path).unwrap(),
        generated_chunk(2, 0, len as usize)
    );
}

#[test]
fn rejects_unknown_proxy_schemes() {
    assert!(matches!(
        engine(Some("ftp://x:21".into())),
        Err(Error::InvalidProxy(_))
    ));
    assert!(engine(Some("socks5h://127.0.0.1:9050".into())).is_ok());
}
