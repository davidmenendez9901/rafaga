//! The per-file view: skipping a file while the torrent downloads, including
//! it again after it completed, and downloading the files in order. Fully
//! offline (a local seeder).

mod common;

use std::time::Duration;

use common::*;
use rafaga_core::Event;
use rafaga_core::db::Status;
use rafaga_torrent::parse_torrent;

const EPISODE: usize = 800_000;

fn episodes() -> Vec<(String, usize)> {
    (1..=5)
        .map(|i| (format!("Season 01/E{i}.mkv"), EPISODE))
        .collect()
}

/// Index of `name` in the torrent.
fn index_of(bytes: &[u8], name: &str) -> usize {
    parse_torrent(bytes)
        .unwrap()
        .files
        .iter()
        .position(|(p, _)| p.ends_with(name))
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_skipped_file_leaves_the_folder_and_comes_back_when_included() {
    let files = episodes();
    let seed = seed_files(&files).await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    let m = manager(r.clone());
    let db = m.engine().db_arc();
    let mut rx = m.engine().subscribe();

    let id = m
        .add_torrent(&whole_torrent(&seed, out.path()), false)
        .unwrap();
    m.engine().set_download_limit(id, 1024 * 1024).unwrap();
    m.start(id).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Progress { id: i, downloaded, .. } if *i == id && *downloaded > 0),
    )
    .await;
    m.pause(id).await.unwrap();

    // Skip E4 half-way through.
    let e4 = index_of(&seed.bytes, "E4.mkv");
    let keep: Vec<usize> = (0..5).filter(|&i| i != e4).collect();
    let record = db.torrent(id).unwrap().unwrap();
    let path = m.get(id).unwrap().file_path;
    let sel = r.select_files(&record, &path, Some(&keep)).await.unwrap();
    assert_eq!(sel.total, 4 * EPISODE as u64);
    db.set_torrent_selection(id, Some(&keep), sel.total, sel.downloaded)
        .unwrap();
    let shown = out.path().join("pack/Season 01/E4.mkv");
    assert!(!shown.exists(), "skipped file still in the download folder");

    m.start(id).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;
    for (name, _) in &files {
        let got = out.path().join("pack").join(name);
        if name.ends_with("E4.mkv") {
            assert!(!got.exists(), "skipped file downloaded");
        } else {
            assert!(same(&got, &seed.root.join(name)), "{name} differs");
        }
    }
    assert_eq!(m.get(id).unwrap().total_size, Some(4 * EPISODE as u64));

    // Include it again after completion: it is fetched and lands in the
    // download folder, with the bytes kept in the parts folder reused.
    r.stop_seeding_and_wait(&record.info_hash).await;
    // Paused for the change, not stopped by the user: it may share again.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let record = db.torrent(id).unwrap().unwrap();
    assert!(!record.seed.done, "sharing marked as finished");
    let sel = r.select_files(&record, &path, None).await.unwrap();
    assert_eq!(sel.total, 5 * EPISODE as u64);
    assert!(sel.downloaded >= 4 * EPISODE as u64);
    db.set_torrent_selection(id, None, sel.total, sel.downloaded)
        .unwrap();
    m.requeue(id).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;
    for (name, _) in &files {
        assert!(
            same(&out.path().join("pack").join(name), &seed.root.join(name)),
            "{name} differs"
        );
    }
    let parts = data.path().join("parts").join(&record.info_hash);
    assert!(!parts.join(e4.to_string()).exists(), "part left behind");
    assert_eq!(m.get(id).unwrap().status, Status::Completed);
    let progress = r.file_progress(&record.info_hash).unwrap();
    assert!(progress.iter().all(|&b| b == EPISODE as u64));
    assert!(r.stop_seeding(&record.info_hash), "not sharing again");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn in_order_completes_the_files_one_after_another() {
    // Names whose byte order (E1, E10, E11, E2 …) differs from the order
    // people read them in, so the torrent's own order is not name order
    // (APFS lists a folder in byte order; ext4 in hash order).
    const SIZE: usize = 6 * 256 * 1024;
    let files: Vec<(String, usize)> = (1..=11).map(|i| (format!("E{i}.mkv"), SIZE)).collect();
    let seed = seed_files(&files).await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let r = runner(data.path(), &seed);
    let m = manager(r.clone());
    let db = m.engine().db_arc();
    let mut rx = m.engine().subscribe();

    let t = whole_torrent(&seed, out.path());
    let hash = t.info_hash.clone();
    let id = m.add_torrent(&t, false).unwrap();
    db.set_torrent_sequential(id, true).unwrap();
    m.engine().set_download_limit(id, 4 * 1024 * 1024).unwrap();
    m.start(id).unwrap();

    // Positions in name order: E1 … E11.
    let order: Vec<usize> = (1..=11)
        .map(|i| index_of(&seed.bytes, &format!("E{i}.mkv")))
        .collect();
    let mut completed: Vec<usize> = Vec::new();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        tokio::select! {
            e = rx.recv() => {
                if matches!(e, Ok(Event::Completed { id: i, .. }) if i == id) {
                    break;
                }
            }
            _ = tick.tick() => {
                assert!(tokio::time::Instant::now() < deadline, "not completed");
                let Some(p) = r.file_progress(&hash) else { continue };
                for (pos, &i) in order.iter().enumerate() {
                    if p[i] == SIZE as u64 && !completed.contains(&pos) {
                        // Only the next two files are fetched at a time.
                        for earlier in 0..pos.saturating_sub(1) {
                            assert!(
                                completed.contains(&earlier),
                                "E{} done before E{}",
                                pos + 1,
                                earlier + 1
                            );
                        }
                        if completed.is_empty() {
                            // At most the pieces E11 shares with its
                            // neighbours in the torrent.
                            assert!(
                                p[order[10]] <= 2 * 256 * 1024,
                                "E11 fetched while E1 was downloading"
                            );
                        }
                        completed.push(pos);
                    }
                }
            }
        }
    }
    for (name, _) in &files {
        assert!(
            same(&out.path().join("pack").join(name), &seed.root.join(name)),
            "{name} differs"
        );
    }
}
