//! The bridge API against the local test server, with storage through file
//! descriptors the way Kotlin will hand them over.

#![cfg(unix)]

use std::fs::OpenOptions;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rafaga_mobile::fd::{FdBackend, FdOpener};
use rafaga_mobile::{DownloadItem, DownloadState, Mobile, MobileConfig};
use rafaga_testkit::{ServerConfig, TestServer, test_content};

struct Files;

impl FdOpener for Files {
    fn open(&self, path: &Path) -> io::Result<OwnedFd> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        Ok(OwnedFd::from(f))
    }
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path).or_else(|e| match e.kind() {
            io::ErrorKind::NotFound => Ok(()),
            _ => Err(e),
        })
    }
    fn available_space(&self, _dir: &Path) -> io::Result<u64> {
        Ok(u64::MAX)
    }
}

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

#[test]
fn downloads_pauses_resumes_and_removes_through_descriptors() {
    let server_rt = tokio::runtime::Runtime::new().unwrap();
    let content = test_content(3 * 1024 * 1024, 7);
    let server = server_rt.block_on(TestServer::start(
        content.clone(),
        ServerConfig {
            rate: Some(256 * 1024),
            ..Default::default()
        },
    ));
    let dir = tempfile::tempdir().unwrap();
    let config = MobileConfig {
        data_dir: dir.path().join("data").to_string_lossy().into_owned(),
        download_dir: dir.path().join("Download").to_string_lossy().into_owned(),
        connections: 4,
        max_concurrent: 3,
    };
    let mobile = Mobile::new(&config, Arc::new(FdBackend::new(Arc::new(Files)))).unwrap();

    let updates: Arc<Mutex<Vec<Vec<DownloadItem>>>> = Arc::default();
    let seen = Arc::clone(&updates);
    mobile.watch(move |list| {
        seen.lock().unwrap().push(list);
        true
    });

    assert!(mobile.add("ftp://example.com/x").is_err());
    let id = mobile.add(&server.url("files/data.bin")).unwrap();

    wait_for(&mobile, "progress", |d| d.id == id && d.downloaded > 0);
    mobile.pause(id).unwrap();
    let paused = wait_for(&mobile, "pause", |d| {
        d.id == id && d.state == DownloadState::Paused
    });
    assert_eq!(paused.speed, 0);
    assert_eq!(paused.total_size, Some(content.len() as u64));
    // Paused part-way: several ranges, none past full.
    assert!(paused.segments.len() > 1, "{:?}", paused.segments);
    assert!(paused.segments.iter().all(|f| (0.0..=1.0).contains(f)));

    mobile.resume(id).unwrap();
    let done = wait_for(&mobile, "completion", |d| {
        d.id == id && d.state == DownloadState::Completed
    });
    assert_eq!(done.file_name, "data.bin");
    assert!(
        done.segments.iter().all(|f| *f == 1.0),
        "{:?}",
        done.segments
    );
    let file = dir.path().join("Download").join("data.bin");
    assert_eq!(std::fs::read(&file).unwrap(), content);

    // The watcher saw the download appear, run and finish.
    std::thread::sleep(Duration::from_millis(400));
    let updates = updates.lock().unwrap().clone();
    assert!(
        updates.first().is_some_and(|l| l.is_empty()),
        "first update is the empty list"
    );
    assert!(updates.iter().any(|l| {
        l.iter()
            .any(|d| d.state == DownloadState::Downloading && d.speed > 0)
    }));
    assert!(
        updates
            .last()
            .unwrap()
            .iter()
            .any(|d| d.state == DownloadState::Completed)
    );

    mobile.remove(id, true).unwrap();
    assert!(mobile.list().unwrap().is_empty());
    assert!(!file.exists());
    mobile.shutdown();
}

/// The background job ends (or the process dies) mid-download: the next
/// start resumes what was running, not what the user paused, and keeps the
/// settings.
#[test]
fn restarts_resume_interrupted_downloads_only() {
    let server_rt = tokio::runtime::Runtime::new().unwrap();
    let content = test_content(2 * 1024 * 1024, 9);
    let server = server_rt.block_on(TestServer::start(
        content.clone(),
        ServerConfig {
            rate: Some(256 * 1024),
            ..Default::default()
        },
    ));
    let dir = tempfile::tempdir().unwrap();
    let config = MobileConfig {
        data_dir: dir.path().join("data").to_string_lossy().into_owned(),
        download_dir: dir.path().join("Download").to_string_lossy().into_owned(),
        connections: 4,
        max_concurrent: 3,
    };
    let backend = || Arc::new(FdBackend::new(Arc::new(Files)));

    let mobile = Mobile::new(&config, backend()).unwrap();
    mobile.set_ui_setting("theme", "dark");
    mobile.set_connections(2);
    mobile.set_max_concurrent(5);
    let running = mobile.add(&server.url("files/a.bin")).unwrap();
    let paused = mobile.add(&server.url("files/b.bin")).unwrap();
    wait_for(&mobile, "progress", |d| d.id == running && d.downloaded > 0);
    mobile.pause(paused).unwrap();
    let s = mobile.summary().unwrap();
    assert_eq!(s.active, 1);
    assert_eq!(s.first_name.as_deref(), Some("a.bin"));
    // Graceful stop: both rows end up `paused` in the database.
    mobile.shutdown();
    drop(mobile);

    let mobile = Mobile::new(&config, backend()).unwrap();
    assert_eq!(mobile.connections(), 2);
    assert_eq!(mobile.max_concurrent(), 5);
    assert_eq!(mobile.ui_setting("theme").as_deref(), Some("dark"));
    assert_eq!(mobile.ui_setting("locale"), None);
    // Paused in the database; the interrupted one shows as waiting.
    let state = |m: &Mobile, id| {
        m.list()
            .unwrap()
            .into_iter()
            .find(|d| d.id == id)
            .unwrap()
            .state
    };
    assert_eq!(state(&mobile, running), DownloadState::Queued);
    assert_eq!(state(&mobile, paused), DownloadState::Paused);
    assert_eq!(mobile.interrupted_count().unwrap(), 1);
    assert_eq!(mobile.resume_interrupted().unwrap(), 1);
    wait_for(&mobile, "completion", |d| {
        d.id == running && d.state == DownloadState::Completed
    });
    assert_eq!(state(&mobile, paused), DownloadState::Paused);
    // The system stops the job: the user-paused one stays paused, a running
    // one comes back.
    let c = mobile.add(&server.url("files/c.bin")).unwrap();
    wait_for(&mobile, "progress", |d| d.id == c && d.downloaded > 0);
    mobile.suspend();
    wait_for(&mobile, "suspend", |d| {
        d.id == c && d.state == DownloadState::Queued
    });
    assert_eq!(mobile.interrupted_count().unwrap(), 1);
    assert_eq!(mobile.resume_interrupted().unwrap(), 1);
    wait_for(&mobile, "c completes", |d| {
        d.id == c && d.state == DownloadState::Completed
    });
    // Finished downloads are not resumed again.
    mobile.shutdown();
    drop(mobile);
    let mobile = Mobile::new(&config, backend()).unwrap();
    assert_eq!(mobile.resume_interrupted().unwrap(), 0);
    mobile.shutdown();
}
