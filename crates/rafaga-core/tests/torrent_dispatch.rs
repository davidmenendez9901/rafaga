//! Sprint 12: torrents go through the same queue, statuses and events as
//! HTTP downloads; the runner (librqbit in `rafaga-torrent`) only moves bytes.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rafaga_core::db::{Db, Kind, NewTorrent, Status, TorrentRecord};
use rafaga_core::storage::FsBackend;
use rafaga_core::torrent::{BoxFuture, TorrentProgress, TorrentRun, TorrentRunner};
use rafaga_core::{Engine, Event, Manager, Result, RunOutcome};
use tokio::sync::broadcast::Receiver;

const HASH: &str = "ABCDEF0123456789ABCDEF0123456789ABCDEF01";

fn manager() -> Arc<Manager> {
    let db = Db::open_in_memory().unwrap();
    Manager::new(Engine::new(Arc::new(db), Arc::new(FsBackend)).unwrap()).unwrap()
}

fn magnet() -> NewTorrent {
    NewTorrent {
        url: format!("magnet:?xt=urn:btih:{HASH}&dn=ubuntu"),
        file_path: PathBuf::from("/tmp/rafaga-test/ubuntu"),
        info_hash: HASH.into(),
        metainfo: None,
        magnet: Some(format!("magnet:?xt=urn:btih:{HASH}")),
        total_size: None,
        only_files: Some(vec![0, 2]),
    }
}

/// Learns the metadata, reports progress twice, then completes; or, with
/// `wait_for_pause`, reports once and waits for the pause.
#[derive(Default)]
struct FakeRunner {
    wait_for_pause: bool,
    removed: Mutex<Vec<(i64, String, bool)>>,
    seen_only_files: Mutex<Option<Vec<usize>>>,
}

impl TorrentRunner for FakeRunner {
    fn run(&self, run: TorrentRun) -> BoxFuture<Result<RunOutcome>> {
        *self.seen_only_files.lock().unwrap() = run.record.only_files.clone();
        let wait = self.wait_for_pause;
        Box::pin(async move {
            run.db.set_torrent_metainfo(
                run.id,
                b"d4:infod...ee",
                std::path::Path::new("/tmp/rafaga-test/ubuntu-24.04.iso"),
                1000,
            )?;
            let report = |downloaded| {
                (run.progress)(TorrentProgress {
                    downloaded,
                    total: Some(1000),
                    speed: 500.0,
                    peers: 7,
                })
            };
            report(400);
            if wait {
                run.cancel.cancelled().await;
                return Ok(RunOutcome::Paused);
            }
            report(1000);
            Ok(RunOutcome::Completed)
        })
    }

    fn remove(
        &self,
        record: TorrentRecord,
        _file_path: PathBuf,
        delete_files: bool,
    ) -> BoxFuture<Result<()>> {
        self.removed
            .lock()
            .unwrap()
            .push((record.download_id, record.info_hash, delete_files));
        Box::pin(async { Ok(()) })
    }
}

async fn wait_for(rx: &mut Receiver<Event>, pred: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut seen = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let e = rx.recv().await.unwrap();
            let hit = pred(&e);
            seen.push(e);
            if hit {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("event not received; saw {seen:?}"));
    seen
}

#[tokio::test(flavor = "multi_thread")]
async fn a_torrent_runs_through_the_queue_and_completes() {
    let m = manager();
    let runner = Arc::new(FakeRunner::default());
    m.engine().set_torrent_runner(runner.clone());
    let mut rx = m.engine().subscribe();

    let id = m.add_torrent(&magnet(), true).unwrap();
    let seen = wait_for(&mut rx, |e| matches!(e, Event::Completed { .. })).await;
    // The root learned from the metadata, not the name the magnet guessed.
    assert!(
        matches!(seen.last(), Some(Event::Completed { file_path, .. }) if file_path == std::path::Path::new("/tmp/rafaga-test/ubuntu-24.04.iso")),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|e| matches!(
            e,
            Event::Progress {
                downloaded: 400,
                total: Some(1000),
                connections: 7,
                ..
            }
        )),
        "{seen:?}"
    );

    let v = m.get(id).unwrap();
    assert_eq!(v.kind, Kind::Torrent);
    assert_eq!(v.status, Status::Completed);
    assert_eq!(v.total_size, Some(1000));
    assert_eq!(v.downloaded, 1000);
    assert_eq!(v.file_name, "ubuntu-24.04.iso");
    assert_eq!(*runner.seen_only_files.lock().unwrap(), Some(vec![0, 2]));
    let t = m.engine().db().torrent(id).unwrap().unwrap();
    assert_eq!(t.info_hash, HASH.to_ascii_lowercase());
    assert_eq!(t.metainfo.as_deref(), Some(&b"d4:infod...ee"[..]));
}

#[tokio::test(flavor = "multi_thread")]
async fn adding_the_same_torrent_again_returns_the_existing_download() {
    let m = manager();
    let a = m.add_torrent(&magnet(), false).unwrap();
    let mut again = magnet();
    again.info_hash = HASH.to_ascii_lowercase();
    let b = m.add_torrent(&again, false).unwrap();
    assert_eq!(a, b);
    assert_eq!(m.list().unwrap().len(), 1);
    assert_eq!(m.get(a).unwrap().status, Status::Paused);
}

#[tokio::test(flavor = "multi_thread")]
async fn pausing_a_torrent_stops_the_runner() {
    let m = manager();
    let runner = Arc::new(FakeRunner {
        wait_for_pause: true,
        ..Default::default()
    });
    m.engine().set_torrent_runner(runner);
    let mut rx = m.engine().subscribe();
    let id = m.add_torrent(&magnet(), true).unwrap();
    wait_for(&mut rx, |e| matches!(e, Event::Progress { .. })).await;
    m.pause(id).await.unwrap();
    let v = m.get(id).unwrap();
    assert_eq!(v.status, Status::Paused);
    assert_eq!(v.downloaded, 400);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_runner_a_torrent_fails_with_a_clear_message() {
    let m = manager();
    let mut rx = m.engine().subscribe();
    let id = m.add_torrent(&magnet(), true).unwrap();
    wait_for(&mut rx, |e| matches!(e, Event::Failed { .. })).await;
    let v = m.get(id).unwrap();
    assert_eq!(v.status, Status::Failed);
    assert!(v.error.unwrap().contains("torrent support"));
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_a_torrent_tells_the_runner_and_drops_its_row() {
    let m = manager();
    let runner = Arc::new(FakeRunner::default());
    m.engine().set_torrent_runner(runner.clone());
    let id = m.add_torrent(&magnet(), false).unwrap();
    m.remove(id, true).await.unwrap();
    assert_eq!(
        *runner.removed.lock().unwrap(),
        vec![(id, HASH.to_ascii_lowercase(), true)]
    );
    assert!(m.engine().db().torrent(id).unwrap().is_none());
    assert!(m.engine().db().torrent_by_hash(HASH).unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn restart_and_new_link_are_refused_for_torrents() {
    let m = manager();
    let id = m.add_torrent(&magnet(), false).unwrap();
    assert!(m.restart(id).await.is_err());
    assert!(m.refresh_url(id, "https://example.com/x").await.is_err());
}
