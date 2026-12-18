//! Sprint 12 spike (docs/torrent.md): librqbit, fully offline. One session
//! seeds a torrent it creates; a second downloads two of its three files over
//! localhost with a download limit, without DHT or trackers.

use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, CreateTorrentOptions, ListenerMode,
    ListenerOptions, Session, SessionOptions,
};

fn opts(port: u16) -> SessionOptions {
    SessionOptions {
        dht: None,
        disable_local_service_discovery: true,
        listen: Some(ListenerOptions {
            mode: ListenerMode::TcpOnly,
            listen_addr: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            enable_upnp_port_forwarding: false,
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn seeds_and_downloads_selected_files_with_a_limit() {
    let src = tempfile::tempdir().unwrap();
    let root = src.path().join("pack");
    std::fs::create_dir(&root).unwrap();
    let sizes = [
        ("a.bin", 1_500_000usize),
        ("b.bin", 700_000),
        ("c.bin", 2_000_000),
    ];
    for (i, (name, len)) in sizes.iter().enumerate() {
        let data: Vec<u8> = (0..*len).map(|x| (x * 31 + i * 7) as u8).collect();
        std::fs::write(root.join(name), data).unwrap();
    }

    let seeder = Session::new_with_opts(src.path().to_path_buf(), opts(0))
        .await
        .unwrap();
    let (created, _h) = seeder
        .create_and_serve_torrent(
            &root,
            CreateTorrentOptions {
                name: Some("pack"),
                piece_length: Some(256 * 1024),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let bytes = created.as_bytes().unwrap();
    let seed_addr = SocketAddr::from((
        Ipv4Addr::LOCALHOST,
        seeder.listen_addr().expect("listening").port(),
    ));

    let dst = tempfile::tempdir().unwrap();
    let leecher = Session::new_with_opts(dst.path().to_path_buf(), opts(0))
        .await
        .unwrap();

    // File list first (the user picks files before starting).
    let listed = leecher
        .add_torrent(
            AddTorrent::from_bytes(bytes.clone()),
            Some(AddTorrentOptions {
                list_only: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap();
    let AddTorrentResponse::ListOnly(list) = listed else {
        panic!("expected a file list")
    };
    let names: Vec<String> = list
        .info
        .iter_file_details()
        .map(|f| f.filename.to_pathbuf().to_string_lossy().into_owned())
        .collect();
    let pick: Vec<usize> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.ends_with("c.bin"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(pick.len(), 2, "{names:?}");

    // 1 MiB/s for this torrent.
    let start = Instant::now();
    let handle = leecher
        .add_torrent(
            AddTorrent::from_bytes(bytes),
            Some(AddTorrentOptions {
                only_files: Some(pick),
                initial_peers: Some(vec![seed_addr]),
                ratelimits: LimitsConfig {
                    download_bps: NonZeroU32::new(1024 * 1024),
                    upload_bps: None,
                },
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(60), handle.wait_until_completed())
        .await
        .expect("download timed out")
        .unwrap();
    let took = start.elapsed();

    let out = dst.path().join("pack");
    for (name, _) in &sizes[..2] {
        assert_eq!(
            std::fs::read(out.join(name)).unwrap(),
            std::fs::read(root.join(name)).unwrap(),
            "{name} differs"
        );
    }
    // Unselected file: absent or not complete (pieces shared with b.bin may exist).
    let c = std::fs::metadata(out.join("c.bin"))
        .map(|m| m.len())
        .unwrap_or(0);
    let c_same = std::fs::read(out.join("c.bin")).ok() == std::fs::read(root.join("c.bin")).ok();
    println!(
        "names {names:?}; c.bin identical to source: {c_same}; only_files in handle: {:?}",
        handle.only_files()
    );
    let stats = handle.stats();
    println!(
        "took {took:?}; c.bin on disk {c} B; stats: progress {} / total {}",
        stats.progress_bytes, stats.total_bytes
    );
    // librqbit's limiter allows about one second of burst.
    let expected = (stats.progress_bytes.saturating_sub(1024 * 1024)) as f64 / (1024.0 * 1024.0);
    assert!(
        took.as_secs_f64() >= expected * 0.9,
        "limit not applied: {took:?} < {expected:.2}s"
    );
    assert!(
        stats.progress_bytes < 4_200_000,
        "unselected file was downloaded"
    );
    assert!(!c_same, "c.bin was not selected but is complete");
}
