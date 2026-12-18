//! Sprint 14: a Telegram file goes through the same segments, queue,
//! statuses and events as an HTTP download; the provider only turns the
//! stored link into a range source (here an in-memory fake that serves
//! fixed 512 KiB parts like Telegram).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use futures_util::StreamExt;
use rafaga_core::db::{Db, Download, Kind, NewDownload, Status};
use rafaga_core::source::{ByteStream, RangeSource};
use rafaga_core::storage::FsBackend;
use rafaga_core::telegram::TelegramProvider;
use rafaga_core::torrent::BoxFuture;
use rafaga_core::{Engine, Error, Event, Manager, Result};
use tokio::sync::broadcast::Receiver;

const PART: u64 = 512 * 1024;
const LEN: usize = 3 * 1024 * 1024 + 12345;

fn content() -> Vec<u8> {
    (0..LEN).map(|i| (i % 251) as u8).collect()
}

/// Serves `data` in whole parts, dropping the bytes before `from`; can
/// fail the first request and slow every part down.
struct FakeFile {
    data: Arc<Vec<u8>>,
    part_delay: Duration,
    fail_once: AtomicBool,
    opened_from: Mutex<Vec<u64>>,
}

impl RangeSource for FakeFile {
    fn open(&self, from: u64, end: u64) -> BoxFuture<Result<ByteStream>> {
        self.opened_from.lock().unwrap().push(from);
        if self.fail_once.swap(false, Ordering::SeqCst) {
            return Box::pin(async { Err(Error::Network("connection reset".into())) });
        }
        let data = self.data.clone();
        let delay = self.part_delay;
        let first = from - from % PART;
        let parts = (first..=end).step_by(PART as usize);
        Box::pin(async move {
            let s = futures_util::stream::iter(parts).then(move |offset| {
                let data = data.clone();
                async move {
                    tokio::time::sleep(delay).await;
                    let lo = offset.max(from) as usize;
                    let hi = ((offset + PART).min(end + 1) as usize).min(data.len());
                    Ok(Bytes::copy_from_slice(&data[lo..hi]))
                }
            });
            Ok(s.boxed())
        })
    }

    fn alignment(&self) -> u64 {
        PART
    }
}

struct FakeTelegram {
    file: Arc<FakeFile>,
    protected: bool,
    opens: AtomicUsize,
}

impl TelegramProvider for FakeTelegram {
    fn open(&self, d: Download) -> BoxFuture<Result<Arc<dyn RangeSource>>> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        assert_eq!(d.kind, Kind::Telegram);
        let r: Result<Arc<dyn RangeSource>> = if self.protected {
            Err(Error::Protected)
        } else {
            Ok(self.file.clone())
        };
        Box::pin(async move { r })
    }
}

fn setup(protected: bool, part_delay: Duration) -> (Arc<Manager>, Arc<FakeTelegram>) {
    let db = Db::open_in_memory().unwrap();
    let engine = Engine::new(Arc::new(db), Arc::new(FsBackend)).unwrap();
    let tg = Arc::new(FakeTelegram {
        file: Arc::new(FakeFile {
            data: Arc::new(content()),
            part_delay,
            fail_once: AtomicBool::new(true),
            opened_from: Mutex::default(),
        }),
        protected,
        opens: AtomicUsize::new(0),
    });
    engine.set_telegram_provider(tg.clone());
    (Manager::new(engine).unwrap(), tg)
}

fn new_file(dir: &std::path::Path) -> NewDownload {
    NewDownload {
        url: "https://t.me/somechannel/42".into(),
        file_path: dir.join("video.mp4"),
        total_size: Some(LEN as u64),
        accepts_ranges: false,
        etag: None,
        last_modified: None,
        checksum: None,
        request: Default::default(),
    }
}

async fn wait_for(rx: &mut Receiver<Event>, pred: impl Fn(&Event) -> bool) -> Event {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let e = rx.recv().await.unwrap();
            if pred(&e) {
                return e;
            }
        }
    })
    .await
    .expect("event not seen")
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_by_aligned_segments_and_retries() {
    let dir = tempfile::tempdir().unwrap();
    let (m, tg) = setup(false, Duration::from_millis(20));
    let mut rx = m.engine().subscribe();
    let id = m.add_telegram(&new_file(dir.path()), true).unwrap();
    let e = wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } | Event::Failed { id: i, .. } if *i == id),
    )
    .await;
    assert!(matches!(e, Event::Completed { .. }), "{e:?}");
    assert_eq!(
        std::fs::read(dir.path().join("video.mp4")).unwrap(),
        content()
    );
    let d = m.engine().db().get(id).unwrap().unwrap();
    assert_eq!((d.kind, d.status), (Kind::Telegram, Status::Completed));
    let segs = m.engine().db().segments(id).unwrap();
    assert!(segs.len() > 1, "downloaded over several connections");
    assert!(segs.iter().all(|s| s.start % PART == 0), "{segs:?}");
    // The first request failed and was retried.
    assert!(tg.file.opened_from.lock().unwrap().len() > segs.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn resumes_where_it_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let (m, tg) = setup(false, Duration::from_millis(150));
    let mut rx = m.engine().subscribe();
    let id = m.add_telegram(&new_file(dir.path()), true).unwrap();
    wait_for(&mut rx, |e| matches!(e, Event::Progress { id: i, downloaded, .. } if *i == id && *downloaded >= PART)).await;
    m.pause(id).await.unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::StatusChanged { id: i, status: Status::Paused } if *i == id),
    )
    .await;
    let done = m.engine().db().downloaded(id).unwrap();
    assert!(done > 0);
    // What is already on disk, per segment. A segment that had saved nothing
    // yet may legitimately reopen at its own start (even 0).
    let saved: Vec<(u64, u64)> = m
        .engine()
        .db()
        .segments(id)
        .unwrap()
        .iter()
        .map(|s| (s.start, s.start + s.downloaded))
        .collect();
    tg.file.opened_from.lock().unwrap().clear();
    m.start(id).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;
    let froms = tg.file.opened_from.lock().unwrap().clone();
    let refetched: Vec<u64> = froms
        .iter()
        .copied()
        .filter(|f| saved.iter().any(|(start, end)| start <= f && f < end))
        .collect();
    assert!(
        refetched.is_empty(),
        "re-downloaded saved data: {refetched:?} saved {saved:?}"
    );
    assert_eq!(
        std::fs::read(dir.path().join("video.mp4")).unwrap(),
        content()
    );
    assert_eq!(
        tg.opens.load(Ordering::SeqCst),
        2,
        "checked again on resume"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_protected_file_fails_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (m, _) = setup(true, Duration::ZERO);
    let mut rx = m.engine().subscribe();
    let id = m.add_telegram(&new_file(dir.path()), true).unwrap();
    let e = wait_for(
        &mut rx,
        |e| matches!(e, Event::Failed { id: i, .. } if *i == id),
    )
    .await;
    let Event::Failed { message, .. } = e else {
        unreachable!()
    };
    assert!(message.contains("does not allow saving"), "{message}");
    assert!(!dir.path().join("video.mp4").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn needs_telegram_support_and_has_no_new_link() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open_in_memory().unwrap();
    let m = Manager::new(Engine::new(Arc::new(db), Arc::new(FsBackend)).unwrap()).unwrap();
    let mut rx = m.engine().subscribe();
    let id = m.add_telegram(&new_file(dir.path()), true).unwrap();
    let e = wait_for(
        &mut rx,
        |e| matches!(e, Event::Failed { id: i, .. } if *i == id),
    )
    .await;
    let Event::Failed { message, .. } = e else {
        unreachable!()
    };
    assert!(message.contains("Telegram support"), "{message}");
    assert!(
        m.engine()
            .refresh_url(id, "https://t.me/other/1")
            .await
            .is_err()
    );
    let mut unknown = new_file(dir.path());
    unknown.total_size = None;
    assert!(m.add_telegram(&unknown, false).is_err());
}
