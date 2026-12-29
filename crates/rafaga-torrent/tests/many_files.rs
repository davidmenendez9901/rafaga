//! A torrent with more files than the process may have open at once (a
//! season pack on macOS, where apps opened from the Dock get 256) still
//! downloads: Ráfaga opens its files on demand, a few at a time. Its own
//! test binary, because it lowers the open-file limit of the whole process.
#![cfg(unix)]
// getrlimit/setrlimit have no safe std wrapper.
#![allow(unsafe_code)]

mod common;

use common::*;
use rafaga_core::Event;

const FILES: usize = 300;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_torrent_with_hundreds_of_files_downloads_under_a_low_open_file_limit() {
    // The local seeder (librqbit's own storage) keeps all 300 open; the
    // rest of the budget is ours. Opening every file too, as Ráfaga used
    // to, would need about 600.
    let limit = libc::rlimit {
        rlim_cur: 450,
        rlim_max: libc::RLIM_INFINITY,
    };
    let mut old = limit;
    // SAFETY: plain calls with valid pointers to stack values.
    unsafe {
        assert_eq!(libc::getrlimit(libc::RLIMIT_NOFILE, &mut old), 0);
        let limit = libc::rlimit {
            rlim_max: old.rlim_max,
            ..limit
        };
        assert_eq!(libc::setrlimit(libc::RLIMIT_NOFILE, &limit), 0);
    }

    let files: Vec<(String, usize)> = (0..FILES)
        .map(|i| (format!("Season {:02}/E{i:03}.mp4", i / 20 + 1), 3_000 + i))
        .collect();
    let seed = seed_files(&files).await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let m = manager(runner(data.path(), &seed));
    let mut rx = m.engine().subscribe();

    let id = m
        .add_torrent(&whole_torrent(&seed, out.path()), true)
        .unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;

    let got = out.path().join("pack");
    for (name, _) in &files {
        assert!(
            same(&got.join(name), &seed.root.join(name)),
            "{name} differs"
        );
    }
}
