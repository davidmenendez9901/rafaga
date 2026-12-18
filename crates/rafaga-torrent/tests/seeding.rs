//! Sprint 13: seeding after completion with ratio/time limits, and torrents
//! that survive an app restart. Offline: a second local session plays the
//! peer that downloads from Ráfaga.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use common::*;
use librqbit::{
    AddTorrent, AddTorrentOptions, ListenerMode, ListenerOptions, Session, SessionOptions,
};
use rafaga_core::db::Status;
use rafaga_core::storage::FsBackend;
use rafaga_core::{Engine, Event, Manager};
use rafaga_torrent::{LibrqbitRunner, SeedPolicy, SeedStart};
use tokio::sync::broadcast::Receiver;

/// Another peer that downloads the torrent from `from` only.
async fn leech(bytes: Vec<u8>, from: SocketAddr) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let session = Session::new_with_opts(
        dir.path().to_path_buf(),
        SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
                enable_upnp_port_forwarding: false,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let h = session
        .add_torrent(
            AddTorrent::from_bytes(bytes),
            Some(AddTorrentOptions {
                initial_peers: Some(vec![from]),
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(60), h.wait_until_completed())
        .await
        .expect("the other peer did not get the torrent from Ráfaga")
        .unwrap();
    session.stop().await;
    dir
}

async fn seeding_stopped(rx: &mut Receiver<Event>, id: i64) {
    wait_for(
        rx,
        |e| matches!(e, Event::Seeding { id: i, active: false, .. } if *i == id),
    )
    .await;
}

async fn download(m: &Arc<Manager>, seed: &Seed, out: &std::path::Path) -> i64 {
    let mut rx = m.engine().subscribe();
    let id = m.add_torrent(&whole_torrent(seed, out), true).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn seeds_until_the_ratio_is_reached() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    r.set_seed_policy(SeedPolicy {
        enabled: true,
        ratio: 1.0,
        time: Duration::ZERO,
    });
    let m = manager(r.clone());
    let mut rx = m.engine().subscribe();
    let id = download(&m, &seed, out.path()).await;
    assert!(m.get(id).unwrap().seeding);

    let got = leech(seed.bytes.clone(), r.listen_addr().await.unwrap()).await;
    assert!(same(
        &got.path().join("pack/c.bin"),
        &seed.root.join("c.bin")
    ));
    seeding_stopped(&mut rx, id).await;

    let t = m.engine().db().torrent(id).unwrap().unwrap();
    assert!(t.seed.done);
    assert!(t.seed.uploaded >= 4_200_000, "sent {}", t.seed.uploaded);
    let v = m.get(id).unwrap();
    assert!(!v.seeding);
    assert_eq!(v.uploaded, t.seed.uploaded);
    // The data saver counts both directions.
    assert!(m.engine().usage().view().today >= 8_400_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stops_seeding_after_the_time_limit() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    r.set_seed_policy(SeedPolicy {
        enabled: true,
        ratio: 0.0,
        time: Duration::from_secs(1),
    });
    let m = manager(r);
    let mut rx = m.engine().subscribe();
    let id = download(&m, &seed, out.path()).await;
    tokio::time::timeout(Duration::from_secs(10), seeding_stopped(&mut rx, id))
        .await
        .expect("still seeding");
    let t = m.engine().db().torrent(id).unwrap().unwrap();
    assert!(t.seed.done);
    assert!(t.seed.seeded_secs >= 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn does_not_seed_when_turned_off() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    r.set_seed_policy(SeedPolicy {
        enabled: false,
        ..Default::default()
    });
    let m = manager(r);
    let id = download(&m, &seed, out.path()).await;
    let v = m.get(id).unwrap();
    assert_eq!(v.status, Status::Completed);
    assert!(!v.seeding);
    assert!(m.engine().db().torrent(id).unwrap().unwrap().seed.done);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_user_can_stop_seeding() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    let m = manager(r.clone());
    let mut rx = m.engine().subscribe();
    let id = download(&m, &seed, out.path()).await;
    let hash = m.engine().db().torrent(id).unwrap().unwrap().info_hash;
    assert!(r.stop_seeding(&hash));
    seeding_stopped(&mut rx, id).await;
    assert!(m.engine().db().torrent(id).unwrap().unwrap().seed.done);
    assert!(!m.get(id).unwrap().seeding);
}

/// A new manager and runner over the same database: the app restarted.
fn restart(
    m: &Arc<Manager>,
    data: &std::path::Path,
    seed: &Seed,
) -> (Arc<Manager>, LibrqbitRunner) {
    let r = runner(data, seed);
    let engine = Engine::new(m.engine().db_arc(), Arc::new(FsBackend)).unwrap();
    engine.set_torrent_runner(Arc::new(r.clone()));
    (Manager::new(engine).unwrap(), r)
}

fn seed_start(m: &Arc<Manager>, id: i64) -> SeedStart {
    let engine = m.engine();
    let db = engine.db();
    SeedStart {
        id,
        record: db.torrent(id).unwrap().unwrap(),
        file_path: db.get(id).unwrap().unwrap().file_path,
        usage: Some(engine.usage_arc()),
        report: engine.seed_reporter(),
    }
}

async fn resume(m: &Arc<Manager>, r: &LibrqbitRunner, id: i64) -> rafaga_core::Result<()> {
    r.resume_seeding(seed_start(m, id)).await
}

/// Downloads the whole torrent, then closes the app.
async fn completed_then_closed(
    seed: &Seed,
    data: &std::path::Path,
    out: &std::path::Path,
) -> (Arc<Manager>, i64) {
    let r = runner(data, seed);
    let m = manager(r.clone());
    let id = download(&m, seed, out).await;
    m.shutdown().await;
    r.shutdown().await;
    (m, id)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_files_are_not_shared_or_created_again() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let (m, id) = completed_then_closed(&seed, data.path(), out.path()).await;
    let gone = out.path().join("pack/c.bin");
    std::fs::remove_file(&gone).unwrap();

    let (m2, r2) = restart(&m, data.path(), &seed);
    resume(&m2, &r2, id).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!gone.exists(), "the deleted file came back");
    assert!(m2.engine().db().torrent(id).unwrap().unwrap().seed.done);
    assert!(!m2.get(id).unwrap().seeding);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn limits_reached_while_closed_end_seeding_at_launch() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let (m, id) = completed_then_closed(&seed, data.path(), out.path()).await;
    let (m2, r2) = restart(&m, data.path(), &seed);
    r2.set_seed_policy(SeedPolicy {
        enabled: false,
        ..Default::default()
    });
    resume(&m2, &r2, id).await.unwrap();
    assert!(m2.engine().db().torrent(id).unwrap().unwrap().seed.done);
    assert!(!m2.get(id).unwrap().seeding);
}

/// Usually the stop lands after the check (4 MB is re-checked at once), so
/// this covers the result, not the check window itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_sharing_during_the_launch_check_holds() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let (m, id) = completed_then_closed(&seed, data.path(), out.path()).await;
    let hash = m.engine().db().torrent(id).unwrap().unwrap().info_hash;

    let (m2, r2) = restart(&m, data.path(), &seed);
    let mut rx = m2.engine().subscribe();
    let task = {
        let (m2, r2) = (m2.clone(), r2.clone());
        tokio::spawn(async move { resume(&m2, &r2, id).await })
    };
    // The seeder is registered before the files are checked.
    tokio::time::timeout(Duration::from_secs(10), async {
        while !r2.stop_seeding(&hash) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("never registered");
    task.await.unwrap().unwrap();
    seeding_stopped(&mut rx, id).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(m2.engine().db().torrent(id).unwrap().unwrap().seed.done);
    assert!(m2.engine().db().torrents_to_seed().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn seeding_resumes_after_a_restart() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    let m = manager(r.clone());
    let id = download(&m, &seed, out.path()).await;
    m.shutdown().await;
    r.shutdown().await;

    let (m2, r2) = restart(&m, data.path(), &seed);
    let mut rx = m2.engine().subscribe();
    let db = m2.engine().db();
    assert_eq!(db.torrents_to_seed().unwrap(), vec![id]);
    r2.set_seed_policy(SeedPolicy {
        enabled: true,
        ratio: 1.0,
        time: Duration::ZERO,
    });
    resume(&m2, &r2, id).await.unwrap();
    leech(seed.bytes.clone(), r2.listen_addr().await.unwrap()).await;
    seeding_stopped(&mut rx, id).await;
    assert!(db.torrent(id).unwrap().unwrap().seed.done);
    assert!(db.torrents_to_seed().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_download_continues_after_a_restart() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    let m = manager(r.clone());
    let mut rx = m.engine().subscribe();
    let id = m
        .add_torrent(&whole_torrent(&seed, out.path()), false)
        .unwrap();
    m.engine().set_download_limit(id, 1024 * 1024).unwrap();
    m.start(id).unwrap();
    wait_for(&mut rx, |e| matches!(e, Event::Progress { id: i, downloaded, .. } if *i == id && *downloaded > 1_000_000)).await;
    m.shutdown().await;
    r.shutdown().await;
    assert_eq!(m.get(id).unwrap().status, Status::Paused);

    let (m2, _r2) = restart(&m, data.path(), &seed);
    let mut rx = m2.engine().subscribe();
    m2.start(id).unwrap();
    // The first report already includes what was on disk.
    let first = std::cell::Cell::new(None);
    wait_for(&mut rx, |e| {
        if let Event::Progress {
            id: i, downloaded, ..
        } = e
            && *i == id
            && first.get().is_none()
        {
            first.set(Some(*downloaded));
        }
        matches!(e, Event::Completed { id: i, .. } if *i == id)
    })
    .await;
    let first = first.get();
    assert!(first.unwrap_or(0) > 1_000_000, "started over: {first:?}");
    for (name, _) in FILES {
        assert!(
            same(&out.path().join("pack").join(name), &seed.root.join(name)),
            "{name}"
        );
    }
}
