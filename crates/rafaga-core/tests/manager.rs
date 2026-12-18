//! Sprint 5: manager and event bus used by the UIs.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rafaga_core::db::{Db, NewDownload, RequestOptions, Status};
use rafaga_core::retry::RetryPolicy;
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, EngineConfig, Event, FailureKind, Manager};
use rafaga_testkit::{Content, ServerConfig, TestServer};
use tokio::sync::broadcast::Receiver;

fn manager(db: Db) -> Arc<Manager> {
    let engine = Engine::with_config(
        Arc::new(db),
        Arc::new(FsBackend),
        EngineConfig {
            connections: 4,
            min_split: 64 * 1024,
            retry: RetryPolicy {
                max_retries: Some(3),
                base_delay: Duration::from_millis(50),
                max_delay: Duration::from_millis(200),
            },
            ..Default::default()
        },
    )
    .unwrap();
    Manager::new(engine).unwrap()
}

fn opts(dir: &Path) -> AddOptions {
    AddOptions {
        dir: dir.to_path_buf(),
        ..Default::default()
    }
}

/// Waits for the first event matching `pred`, collecting everything seen.
async fn wait_for(rx: &mut Receiver<Event>, pred: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut seen = Vec::new();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match rx.recv().await {
                Ok(e) => {
                    let hit = pred(&e);
                    seen.push(e);
                    if hit {
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(e) => panic!("{e}"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("event not received; saw {seen:?}"));
    seen
}

#[tokio::test(flavor = "multi_thread")]
async fn lifecycle_emits_events() {
    let len = 2 * 1024 * 1024;
    let server =
        TestServer::start(Content::Generated { len, seed: 1 }, ServerConfig::default()).await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager(Db::open_in_memory().unwrap());
    let mut rx = m.subscribe();

    let id = m
        .add(&server.url("a.bin"), &opts(tmp.path()), true)
        .await
        .unwrap();
    let seen = wait_for(&mut rx, |e| matches!(e, Event::Completed { .. })).await;
    assert!(matches!(seen[0], Event::Added { id: i } if i == id));
    assert!(seen.iter().any(|e| matches!(
        e,
        Event::StatusChanged {
            status: Status::Downloading,
            ..
        }
    )));
    assert!(seen.iter().any(|e| matches!(e, Event::Progress { .. })));

    let v = m.get(id).unwrap();
    assert_eq!(v.status, Status::Completed);
    assert_eq!(v.downloaded, len);
    assert_eq!(v.file_name, "a.bin");
    assert!(!v.segments.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_resume_and_remove() {
    let len = 8 * 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 2 },
        ServerConfig {
            rate: Some(512 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager(Db::open_in_memory().unwrap());
    let mut rx = m.subscribe();
    let id = m
        .add(&server.url("b.bin"), &opts(tmp.path()), true)
        .await
        .unwrap();

    wait_for(
        &mut rx,
        |e| matches!(e, Event::Progress { downloaded, .. } if *downloaded > 0),
    )
    .await;
    assert!(m.is_running(id));
    m.pause(id).await.unwrap();
    assert!(!m.is_running(id));
    assert_eq!(m.get(id).unwrap().status, Status::Paused);
    let partial = m.get(id).unwrap().downloaded;
    assert!(partial > 0 && partial < len);

    m.resume_all().unwrap();
    assert!(m.is_running(id));
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Progress { downloaded, .. } if *downloaded > partial),
    )
    .await;

    let path = m.get(id).unwrap().file_path;
    m.remove(id, true).await.unwrap();
    assert!(!path.exists());
    assert!(m.list().unwrap().is_empty());
    wait_for(&mut rx, |e| matches!(e, Event::Removed { .. })).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn resets_stale_downloading_rows_on_startup() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let id = db
        .insert_download(&NewDownload {
            url: "http://x/y".into(),
            file_path: tmp.path().join("y"),
            total_size: Some(10),
            accepts_ranges: true,
            etag: None,
            last_modified: None,
            checksum: None,
            request: RequestOptions::default(),
        })
        .unwrap();
    db.set_status(id, Status::Downloading, None).unwrap();
    let m = manager(db);
    assert_eq!(m.get(id).unwrap().status, Status::Paused);
    assert_eq!(m.active(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn failures_carry_a_kind() {
    let server = TestServer::start(
        Content::Generated {
            len: 1024 * 1024,
            seed: 3,
        },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager(Db::open_in_memory().unwrap());
    let mut rx = m.subscribe();
    let id = m
        .add(&server.url("gone.bin"), &opts(tmp.path()), false)
        .await
        .unwrap();
    server.update_config(|c| c.forbidden_path = Some("/gone.bin".into()));
    m.start(id).unwrap();
    let seen = wait_for(&mut rx, |e| matches!(e, Event::Failed { .. })).await;
    match seen.last().unwrap() {
        Event::Failed { kind, .. } => assert_eq!(*kind, FailureKind::LinkExpired),
        _ => unreachable!(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn reports_waiting_for_network_and_recovery() {
    let len = 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 4 },
        ServerConfig {
            rate: Some(128 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let engine = Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig {
            connections: 2,
            min_split: 64 * 1024,
            retry: RetryPolicy {
                max_retries: None,
                base_delay: Duration::from_millis(100),
                max_delay: Duration::from_millis(300),
            },
            adaptive: false,
            ..Default::default()
        },
    )
    .unwrap();
    let m = Manager::new(engine).unwrap();
    let mut rx = m.subscribe();
    let id = m
        .add(&server.url("n.bin"), &opts(tmp.path()), true)
        .await
        .unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Progress { downloaded, .. } if *downloaded > 0),
    )
    .await;

    // The "network" goes down: every request fails for a while.
    server.update_config(|c| c.drop_every = Some(Duration::from_millis(50)));
    server.fail_next(u64::MAX, 502);
    wait_for(&mut rx, |e| matches!(e, Event::WaitingForNetwork { .. })).await;

    server.fail_next(0, 502);
    server.update_config(|c| {
        c.drop_every = None;
        c.rate = None;
    });
    let seen = wait_for(&mut rx, |e| matches!(e, Event::Completed { .. })).await;
    assert!(
        seen.iter()
            .any(|e| matches!(e, Event::NetworkRestored { .. })),
        "{seen:?}"
    );
    assert_eq!(m.get(id).unwrap().status, Status::Completed);
}

#[tokio::test(flavor = "multi_thread")]
async fn restart_after_file_changed_on_server() {
    let len = 4 * 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 5 },
        ServerConfig {
            rate: Some(512 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager(Db::open_in_memory().unwrap());
    let mut rx = m.subscribe();
    let id = m
        .add(&server.url("c.bin"), &opts(tmp.path()), true)
        .await
        .unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Progress { downloaded, .. } if *downloaded > 0),
    )
    .await;
    m.pause(id).await.unwrap();

    // The server now has a different file (new ETag, new size).
    let new_len = 3 * 1024 * 1024;
    server.set_content(Content::Generated {
        len: new_len,
        seed: 6,
    });
    server.update_config(|c| {
        c.etag = Some("\"v2\"".into());
        c.rate = None;
    });
    m.start(id).unwrap();
    let seen = wait_for(&mut rx, |e| matches!(e, Event::Failed { .. })).await;
    assert!(matches!(
        seen.last().unwrap(),
        Event::Failed {
            kind: FailureKind::FileChanged,
            ..
        }
    ));

    m.restart(id).await.unwrap();
    wait_for(&mut rx, |e| matches!(e, Event::Completed { .. })).await;
    let v = m.get(id).unwrap();
    assert_eq!(v.status, Status::Completed);
    assert_eq!(v.total_size, Some(new_len));
    let data = std::fs::read(&v.file_path).unwrap();
    assert_eq!(
        data,
        rafaga_testkit::generated_chunk(6, 0, new_len as usize)
    );
}
