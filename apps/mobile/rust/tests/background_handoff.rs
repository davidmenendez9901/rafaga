//! iOS background transfers, without iOS: the engine hands what is left of
//! a download over as byte ranges, the test writes some of them into the
//! file the way the Swift side does, and the engine takes the rest back.

use std::io::{Seek, SeekFrom, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rafaga_core::storage::FsBackend;
use rafaga_mobile::{DownloadItem, DownloadState, Mobile, MobileConfig};
use rafaga_testkit::{ServerConfig, TestServer, test_content};

fn wait_for(mobile: &Mobile, what: &str, f: impl Fn(&DownloadItem) -> bool) -> DownloadItem {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(d) = mobile.list().unwrap().into_iter().find(|d| f(d)) {
            return d;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}: {:?}",
            mobile.list().unwrap()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn start(server_cfg: ServerConfig, len: usize) -> (tokio::runtime::Runtime, TestServer, Vec<u8>) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let content = test_content(len, 11);
    let server = rt.block_on(TestServer::start(content.clone(), server_cfg));
    (rt, server, content)
}

fn mobile(dir: &std::path::Path) -> Mobile {
    let config = MobileConfig {
        data_dir: dir.join("data").to_string_lossy().into_owned(),
        download_dir: dir.join("Ráfaga").to_string_lossy().into_owned(),
        connections: 4,
        max_concurrent: 3,
    };
    Mobile::new(&config, Arc::new(FsBackend)).unwrap()
}

#[test]
fn hands_off_ranges_and_takes_back_the_finished_ones() {
    let (_rt, server, content) = start(
        ServerConfig {
            rate: Some(512 * 1024),
            etag: Some("\"v1\"".into()),
            ..Default::default()
        },
        4 * 1024 * 1024,
    );
    let dir = tempfile::tempdir().unwrap();
    let m = mobile(dir.path());
    let id = m.add(&server.url("files/big.iso")).unwrap();
    wait_for(&m, "progress", |d| d.id == id && d.downloaded > 0);

    // iOS refuses plain HTTP, so without `allow_http` nothing is handed off.
    assert!(m.hand_off(256 * 1024, false).unwrap().is_empty());
    let plan = m.hand_off(256 * 1024, true).unwrap();
    assert_eq!(plan.len(), 1);
    let h = &plan[0];
    assert_eq!(h.id, id);
    assert_eq!(h.file_name, "big.iso");
    assert_eq!(h.total_size, content.len() as u64);
    assert_eq!(h.if_range.as_deref(), Some("\"v1\""));
    assert!(
        h.ranges.len() > 4,
        "split into small ranges: {:?}",
        h.ranges
    );
    assert!(h.ranges.iter().all(|r| r.end - r.start < 256 * 1024));
    let row = wait_for(&m, "paused", |d| {
        d.id == id && d.state != DownloadState::Downloading
    });
    assert!(
        row.background,
        "the row shows it continues in the background"
    );
    // Still wanted: a kill now would resume it later.
    assert_eq!(m.interrupted_count().unwrap(), 1);

    // The ranges cover exactly what is missing.
    let missing: u64 = h.ranges.iter().map(|r| r.end - r.start + 1).sum();
    assert_eq!(missing, content.len() as u64 - row.downloaded);

    // "Background transfers" finish every other range.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(&h.file_path)
        .unwrap();
    let mut done = Vec::new();
    for r in h.ranges.iter().step_by(2) {
        file.seek(SeekFrom::Start(r.start)).unwrap();
        file.write_all(&content[r.start as usize..=r.end as usize])
            .unwrap();
        done.push(r.segment_id);
    }
    file.sync_all().unwrap();
    let before = server.requests();

    // A segment id of nothing handed off is ignored.
    done.push(999_999);
    let back = m.take_back(&done, true).unwrap();
    assert_eq!(back.ids, vec![id]);
    let credited: u64 = h
        .ranges
        .iter()
        .step_by(2)
        .map(|r| r.end - r.start + 1)
        .sum();
    assert_eq!(back.bytes, credited);

    let row = wait_for(&m, "completion", |d| {
        d.id == id && d.state == DownloadState::Completed
    });
    assert!(!row.background);
    assert_eq!(std::fs::read(&h.file_path).unwrap(), content);
    // Only the ranges not done in the background were fetched again.
    let fetched = server.requests() - before;
    assert!(
        fetched <= (h.ranges.len() / 2 + 1) as u64,
        "{fetched} requests for {} ranges",
        h.ranges.len() / 2
    );
    m.shutdown();
}

#[test]
fn a_kill_in_the_background_keeps_the_handed_off_state() {
    let (_rt, server, content) = start(
        ServerConfig {
            rate: Some(512 * 1024),
            ..Default::default()
        },
        2 * 1024 * 1024,
    );
    let dir = tempfile::tempdir().unwrap();
    let plan = {
        let m = mobile(dir.path());
        let id = m.add(&server.url("files/a.bin")).unwrap();
        wait_for(&m, "progress", |d| d.id == id && d.downloaded > 0);
        let plan = m.hand_off(512 * 1024, true).unwrap();
        assert_eq!(plan.len(), 1);
        m.shutdown();
        plan
    };
    // iOS ended the process; every transfer finished meanwhile.
    let h = &plan[0];
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(&h.file_path)
        .unwrap();
    for r in &h.ranges {
        file.seek(SeekFrom::Start(r.start)).unwrap();
        file.write_all(&content[r.start as usize..=r.end as usize])
            .unwrap();
    }
    file.sync_all().unwrap();

    let m = mobile(dir.path());
    assert!(m.list().unwrap()[0].background);
    let done: Vec<i64> = h.ranges.iter().map(|r| r.segment_id).collect();
    // The app was relaunched in the background: credit, but do not start.
    let back = m.take_back(&done, false).unwrap();
    assert_eq!(back.ids, vec![h.id]);
    let row = &m.list().unwrap()[0];
    assert_eq!(row.downloaded, content.len() as u64);
    assert_eq!(
        row.state,
        DownloadState::Queued,
        "wanted, waits for the app"
    );
    let started = m.resume_interrupted().unwrap();
    assert_eq!(started, 1);
    wait_for(&m, "completion", |d| d.state == DownloadState::Completed);
    assert_eq!(std::fs::read(&h.file_path).unwrap(), content);
    m.shutdown();
}

#[test]
fn downloads_without_byte_ranges_stay_with_the_engine() {
    let (_rt, server, _content) = start(
        ServerConfig {
            rate: Some(256 * 1024),
            accept_ranges: false,
            ..Default::default()
        },
        1024 * 1024,
    );
    let dir = tempfile::tempdir().unwrap();
    let m = mobile(dir.path());
    let id = m.add(&server.url("files/b.bin")).unwrap();
    wait_for(&m, "progress", |d| d.id == id && d.downloaded > 0);
    assert!(m.hand_off(64 * 1024, true).unwrap().is_empty());
    let row = m.list().unwrap().into_iter().find(|d| d.id == id).unwrap();
    assert!(!row.background);
    assert_eq!(row.state, DownloadState::Downloading);
    m.shutdown();
}
