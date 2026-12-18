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

/// Sprint 9 AC (schedule + global limit part): at the start time the paused
/// queue starts and stays under the global limit; at the stop time it pauses.
#[tokio::test(flavor = "multi_thread")]
async fn scheduled_queue_starts_and_pauses_on_time_under_the_global_limit() {
    use rafaga_core::Manager;
    use rafaga_core::db::Status;
    use rafaga_core::schedule::{ScheduleAction, ScheduleEntry, due, minute_of_week};

    let len = 4 * 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 23 },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let e = engine();
    e.set_global_limit(512 * 1024);
    let m = Manager::new(e).unwrap();
    let mut ids = Vec::new();
    for i in 0..2 {
        ids.push(
            m.add(
                &server.url("s.bin"),
                &AddOptions {
                    dir: tmp.path().to_path_buf(),
                    file_name: Some(format!("s{i}.bin")),
                    ..Default::default()
                },
                false,
            )
            .await
            .unwrap(),
        );
    }
    let entries = [
        ScheduleEntry {
            enabled: true,
            action: ScheduleAction::Start,
            days: [true; 7],
            minute: 2 * 60,
        },
        ScheduleEntry {
            enabled: true,
            action: ScheduleAction::Pause,
            days: [true; 7],
            minute: 2 * 60 + 1,
        },
    ];
    // 01:59 → nothing yet.
    assert!(due(&entries, minute_of_week(2, 118), minute_of_week(2, 119)).is_empty());
    assert_eq!(m.active(), 0);
    // 02:00 → start.
    for a in due(&entries, minute_of_week(2, 119), minute_of_week(2, 120)) {
        m.apply_schedule(a).await.unwrap();
    }
    assert_eq!(m.active(), 2);
    let start = Instant::now();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let got: u64 = ids.iter().map(|id| m.get(*id).unwrap().downloaded).sum();
    let rate = got as f64 / start.elapsed().as_secs_f64();
    // Persisted progress lags up to 1 s, so only check the upper bound.
    assert!(got > 0, "nothing downloaded");
    assert!(rate <= 512.0 * 1024.0 * 1.15, "{rate} B/s");
    // 02:01 → pause.
    for a in due(&entries, minute_of_week(2, 120), minute_of_week(2, 121)) {
        m.apply_schedule(a).await.unwrap();
    }
    assert_eq!(m.active(), 0);
    for id in &ids {
        assert_eq!(m.get(*id).unwrap().status, Status::Paused);
    }
}

/// Sprint 9 AC (data saver part): the queue stops when the cap is reached,
/// waits, and continues when the cap allows it again.
#[tokio::test(flavor = "multi_thread")]
async fn queue_stops_at_the_data_cap() {
    use rafaga_core::Event;
    use rafaga_core::Manager;
    use rafaga_core::datasaver::DataCap;
    use rafaga_core::db::Status;

    let len = 8 * 1024 * 1024;
    let server = TestServer::start(
        Content::Generated { len, seed: 24 },
        ServerConfig::default(),
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    // Two connections per download: the overshoot bound below is per reader.
    let e = Engine::with_config(
        Arc::new(Db::open_in_memory().unwrap()),
        Arc::new(FsBackend),
        EngineConfig {
            connections: 2,
            min_split: 64 * 1024,
            block_size: 64 * 1024,
            adaptive: false,
            ..Default::default()
        },
    )
    .unwrap();
    let cap = 1024 * 1024;
    e.usage().set_cap(DataCap {
        daily: cap,
        monthly: 0,
    });
    // Slow enough that the cap is crossed mid-download.
    e.set_global_limit(1024 * 1024);
    let m = Manager::new(e).unwrap();
    let mut rx = m.subscribe();
    let mut ids = Vec::new();
    for i in 0..2 {
        ids.push(
            m.add(
                &server.url("c.bin"),
                &AddOptions {
                    dir: tmp.path().to_path_buf(),
                    file_name: Some(format!("c{i}.bin")),
                    ..Default::default()
                },
                true,
            )
            .await
            .unwrap(),
        );
    }
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Ok(Event::DataCapReached) = rx.recv().await {
                break;
            }
        }
    })
    .await
    .expect("no DataCapReached");
    // Let both runs wind down.
    tokio::time::timeout(Duration::from_secs(5), async {
        while m.active() > 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    let usage = m.engine().usage().view();
    assert!(usage.over_cap);
    // Overshoot: about one read chunk per reader (4 here; hyper reads up to
    // ~512 KiB at once on localhost), counted because it was really received.
    assert!(
        usage.today >= cap && usage.today <= cap + 4 * 640 * 1024,
        "{usage:?}"
    );
    for id in &ids {
        let d = m.get(*id).unwrap();
        assert!(d.downloaded < len, "download {id} was not stopped");
        assert_eq!(d.status, Status::Queued, "{d:?}");
        assert_eq!(
            d.error.as_deref(),
            Some(rafaga_core::engine::DATA_CAP_MESSAGE)
        );
    }
    m.pump();
    assert_eq!(m.active(), 0, "nothing starts while over the cap");

    // A higher cap lets the queue finish.
    m.engine().usage().set_cap(DataCap::default());
    m.engine().set_global_limit(0);
    m.pump();
    tokio::time::timeout(Duration::from_secs(20), async {
        let mut done = 0;
        while done < 2 {
            if let Ok(Event::Completed { .. }) = rx.recv().await {
                done += 1;
            }
        }
    })
    .await
    .expect("queue did not finish after raising the cap");
    for i in 0..2 {
        assert_eq!(
            std::fs::metadata(tmp.path().join(format!("c{i}.bin")))
                .unwrap()
                .len(),
            len
        );
    }
}
