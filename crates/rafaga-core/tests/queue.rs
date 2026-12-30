//! Sprint 8: queue control (max concurrent, priorities, reorder).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rafaga_core::db::{Db, Status};
use rafaga_core::retry::RetryPolicy;
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, EngineConfig, Event, Manager, Priority};
use rafaga_testkit::{Content, ServerConfig, TestServer};

fn manager() -> Arc<Manager> {
    let engine = Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig {
            connections: 1,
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

fn opts(dir: &Path, name: &str) -> AddOptions {
    AddOptions {
        dir: dir.to_path_buf(),
        file_name: Some(name.into()),
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn runs_two_at_a_time_in_priority_and_user_order() {
    // ~0.4 s per download, so the queue order is observable.
    let server = TestServer::start(
        Content::Generated {
            len: 160 * 1024,
            seed: 8,
        },
        ServerConfig {
            rate: Some(400 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager();
    m.set_max_concurrent(2);
    let mut rx = m.subscribe();

    let mut ids = Vec::new();
    for i in 0..6 {
        let id = m
            .add(
                &server.url("f.bin"),
                &opts(tmp.path(), &format!("f{i}.bin")),
                false,
            )
            .await
            .unwrap();
        assert_eq!(m.get(id).unwrap().status, Status::Paused);
        ids.push(id);
    }
    m.set_priority(ids[5], Priority::High).unwrap();
    m.set_priority(ids[4], Priority::Low).unwrap();

    m.resume_all().unwrap();
    assert_eq!(m.active(), 2);
    // Reordering while the first two run decides who goes next.
    m.reorder(&[ids[3], ids[2]]).unwrap();
    // From here on one at a time: two slots freeing together would start two
    // downloads whose "downloading" events can arrive in either order, so
    // their order could not be observed.
    m.set_max_concurrent(1);

    let mut started = Vec::new();
    let mut active = 0usize;
    let mut done = 0;
    tokio::time::timeout(Duration::from_secs(30), async {
        while done < 6 {
            match rx.recv().await {
                Ok(Event::StatusChanged { id, status }) => match status {
                    Status::Downloading => {
                        started.push(id);
                        active += 1;
                        assert!(active <= 2, "more than 2 running: {started:?}");
                    }
                    Status::Completed => {
                        active -= 1;
                        done += 1;
                    }
                    Status::Failed => panic!("download {id} failed"),
                    _ => {}
                },
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(e) => panic!("{e}"),
            }
        }
    })
    .await
    .expect("queue did not finish");

    // The first two were started before we subscribed to their events (on a
    // slow machine their events may still arrive after subscribing).
    let expected_rest = [ids[3], ids[2], ids[1], ids[4]];
    assert_eq!(started[started.len() - 4..], expected_rest, "{started:?}");
    for i in 0..6 {
        assert_eq!(
            std::fs::metadata(tmp.path().join(format!("f{i}.bin")))
                .unwrap()
                .len(),
            160 * 1024
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_all_empties_the_queue_and_limit_changes_apply() {
    let server = TestServer::start(
        Content::Generated {
            len: 512 * 1024,
            seed: 9,
        },
        ServerConfig {
            rate: Some(128 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager();
    m.set_max_concurrent(1);
    let mut ids = Vec::new();
    for i in 0..3 {
        ids.push(
            m.add(
                &server.url("g.bin"),
                &opts(tmp.path(), &format!("g{i}.bin")),
                true,
            )
            .await
            .unwrap(),
        );
    }
    assert_eq!(m.active(), 1);
    assert_eq!(m.get(ids[1]).unwrap().status, Status::Queued);

    m.set_max_concurrent(3);
    assert_eq!(m.active(), 3);

    m.pause_all().await.unwrap();
    assert_eq!(m.active(), 0);
    for id in &ids {
        assert_eq!(m.get(*id).unwrap().status, Status::Paused);
    }
    // Pausing one running download must not start a paused one.
    m.set_max_concurrent(1);
    m.start(ids[0]).unwrap();
    m.start(ids[1]).unwrap();
    assert_eq!(m.active(), 1);
    m.pause(ids[0]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    // The freed slot goes to the queued one, not to the paused ones.
    assert!(m.is_running(ids[1]));
    assert_eq!(m.get(ids[2]).unwrap().status, Status::Paused);
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn files_land_in_their_category_folders() {
    let server = TestServer::start(
        Content::Generated {
            len: 64 * 1024,
            seed: 3,
        },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager();
    let mut rx = m.subscribe();
    let video = tmp.path().join("Video");
    let docs = tmp.path().join("Mis documentos");
    let base = AddOptions {
        dir: tmp.path().to_path_buf(),
        category_dirs: vec![
            (rafaga_core::Category::Video, video.clone()),
            (rafaga_core::Category::Documents, docs.clone()),
        ],
        ..Default::default()
    };
    for name in ["clip.mp4", "paper.pdf", "notes"] {
        let o = AddOptions {
            file_name: Some(name.into()),
            ..base.clone()
        };
        m.add(&server.url("x.bin"), &o, true).await.unwrap();
    }
    let mut done = 0;
    tokio::time::timeout(Duration::from_secs(20), async {
        while done < 3 {
            if let Ok(Event::Completed { .. }) = rx.recv().await {
                done += 1;
            }
        }
    })
    .await
    .unwrap();
    assert!(video.join("clip.mp4").is_file());
    assert!(docs.join("paper.pdf").is_file());
    assert!(tmp.path().join("notes").is_file());
}

#[tokio::test(flavor = "multi_thread")]
async fn queue_finished_is_reported_once_and_not_after_a_pause() {
    let server = TestServer::start(
        Content::Generated {
            len: 64 * 1024,
            seed: 4,
        },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager();
    // Add them paused and start them together: `add` probes the server first,
    // and a 64 KiB local download can finish during the next probe, leaving
    // the queue really idle for a moment (a correct "queue finished").
    m.set_max_concurrent(1);
    let mut rx = m.subscribe();
    for i in 0..3 {
        m.add(
            &server.url("q.bin"),
            &opts(tmp.path(), &format!("q{i}.bin")),
            false,
        )
        .await
        .unwrap();
    }
    m.resume_all().unwrap();
    let mut finished = Vec::new();
    let mut completed = 0;
    tokio::time::timeout(Duration::from_secs(20), async {
        while completed < 3 || finished.is_empty() {
            match rx.recv().await {
                Ok(Event::Completed { .. }) => completed += 1,
                Ok(Event::QueueFinished { completed, failed }) => {
                    finished.push((completed, failed))
                }
                _ => {}
            }
        }
    })
    .await
    .unwrap();
    // Nothing else arrives.
    tokio::time::sleep(Duration::from_millis(200)).await;
    while let Ok(e) = rx.try_recv() {
        if let Event::QueueFinished { completed, failed } = e {
            finished.push((completed, failed));
        }
    }
    assert_eq!(finished, [(3, 0)]);

    // A user pause is not "queue finished".
    let slow = TestServer::start(
        Content::Generated {
            len: 1024 * 1024,
            seed: 5,
        },
        ServerConfig {
            rate: Some(64 * 1024),
            ..Default::default()
        },
    )
    .await;
    let id = m
        .add(&slow.url("s.bin"), &opts(tmp.path(), "s.bin"), true)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    m.pause(id).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    while let Ok(e) = rx.try_recv() {
        assert!(!matches!(e, Event::QueueFinished { .. }), "{e:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn low_bandwidth_mode_runs_one_at_a_time() {
    let server = TestServer::start(
        Content::Generated {
            len: 512 * 1024,
            seed: 11,
        },
        ServerConfig {
            rate: Some(128 * 1024),
            ..Default::default()
        },
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let m = manager();
    m.set_max_concurrent(3);
    m.set_low_bandwidth(true);
    for i in 0..3 {
        m.add(
            &server.url("l.bin"),
            &opts(tmp.path(), &format!("l{i}.bin")),
            true,
        )
        .await
        .unwrap();
    }
    assert_eq!(m.active(), 1);
    m.set_low_bandwidth(false);
    assert_eq!(m.active(), 3);
    m.shutdown().await;
}
