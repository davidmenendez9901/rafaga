//! Sprint 12: the librqbit runner behind the manager, fully offline. A local
//! session seeds a 3-file torrent; Ráfaga downloads it through the queue.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use librqbit::{CreateTorrentOptions, ListenerMode, ListenerOptions, Session, SessionOptions};
use rafaga_core::db::{Db, NewTorrent, Status};
use rafaga_core::storage::FsBackend;
use rafaga_core::{AddOptions, Engine, Event, Manager};
use rafaga_testkit::{Content, ServerConfig, TestServer};
use rafaga_torrent::{Config, LibrqbitRunner, parse_magnet, parse_torrent};
use tokio::sync::broadcast::Receiver;

const FILES: [(&str, usize); 3] = [
    ("a.bin", 1_500_000),
    ("b.bin", 700_000),
    ("c.bin", 2_000_000),
];

struct Seed {
    _src: tempfile::TempDir,
    root: PathBuf,
    bytes: Vec<u8>,
    addr: SocketAddr,
    _session: Arc<Session>,
}

async fn seed() -> Seed {
    let src = tempfile::tempdir().unwrap();
    let root = src.path().join("pack");
    std::fs::create_dir(&root).unwrap();
    for (i, (name, len)) in FILES.iter().enumerate() {
        let data: Vec<u8> = (0..*len).map(|x| (x * 31 + i * 7) as u8).collect();
        std::fs::write(root.join(name), data).unwrap();
    }
    let session = Session::new_with_opts(
        src.path().to_path_buf(),
        SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
                enable_upnp_port_forwarding: false,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let (created, _) = session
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
    let bytes = created.as_bytes().unwrap().to_vec();
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, session.listen_addr().unwrap().port()));
    Seed {
        _src: src,
        root,
        bytes,
        addr,
        _session: session,
    }
}

fn runner(data: &Path, seed: &Seed) -> LibrqbitRunner {
    LibrqbitRunner::new(Config {
        data_dir: data.to_path_buf(),
        dht: false,
        localhost_only: true,
        extra_peers: vec![seed.addr],
    })
}

fn manager(runner: LibrqbitRunner) -> Arc<Manager> {
    let engine = Engine::new(Arc::new(Db::open_in_memory().unwrap()), Arc::new(FsBackend)).unwrap();
    engine.set_torrent_runner(Arc::new(runner));
    Manager::new(engine).unwrap()
}

async fn wait_for(rx: &mut Receiver<Event>, pred: impl Fn(&Event) -> bool) {
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            match rx.recv().await {
                Ok(e) if pred(&e) => return,
                Ok(Event::Failed { message, .. }) => panic!("failed: {message}"),
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(e) => panic!("{e}"),
            }
        }
    })
    .await
    .expect("event not received");
}

fn same(a: &Path, b: &Path) -> bool {
    std::fs::read(a).ok() == std::fs::read(b).ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn downloads_selected_files_of_a_torrent_file() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let m = manager(runner(data.path(), &seed));
    let mut rx = m.engine().subscribe();

    let info = parse_torrent(&seed.bytes).unwrap();
    assert_eq!(info.name, "pack");
    assert_eq!(info.files.len(), 3);
    let pick: Vec<usize> = (0..3)
        .filter(|&i| !info.files[i].0.ends_with("c.bin"))
        .collect();
    let id = m
        .add_torrent(
            &NewTorrent {
                url: "pack.torrent".into(),
                file_path: out.path().join(&info.name),
                info_hash: info.info_hash.clone(),
                metainfo: Some(seed.bytes.clone()),
                magnet: None,
                total_size: Some(info.selected_size(Some(&pick))),
                only_files: Some(pick),
            },
            true,
        )
        .unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;

    let got = out.path().join("pack");
    assert!(same(&got.join("a.bin"), &seed.root.join("a.bin")));
    assert!(same(&got.join("b.bin"), &seed.root.join("b.bin")));
    assert!(!same(&got.join("c.bin"), &seed.root.join("c.bin")));
    let v = m.get(id).unwrap();
    assert_eq!(v.status, Status::Completed);
    assert_eq!(v.total_size, Some(2_200_000));
    assert_eq!(v.downloaded, 2_200_000);
    assert_eq!(v.file_path, got);
    assert!(m.engine().usage().view().today >= 2_200_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_magnet_fetches_its_metadata_from_peers() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let m = manager(runner(data.path(), &seed));
    let mut rx = m.engine().subscribe();

    let hash = parse_torrent(&seed.bytes).unwrap().info_hash;
    let magnet = format!("magnet:?xt=urn:btih:{hash}&dn=pack");
    let (parsed, name) = parse_magnet(&magnet).unwrap();
    assert_eq!(parsed, hash);
    let id = m
        .add_torrent(
            &NewTorrent {
                url: magnet.clone(),
                file_path: out.path().join(name.unwrap()),
                info_hash: hash,
                metainfo: None,
                magnet: Some(magnet),
                total_size: None,
                only_files: None,
            },
            true,
        )
        .unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;
    for (name, _) in FILES {
        assert!(
            same(&out.path().join("pack").join(name), &seed.root.join(name)),
            "{name}"
        );
    }
    let t = m.engine().db().torrent(id).unwrap().unwrap();
    // Rebuilt from the info dictionary: same torrent, not the same bytes.
    let stored = parse_torrent(t.metainfo.as_deref().unwrap()).unwrap();
    assert_eq!(stored.info_hash, t.info_hash);
    assert_eq!(stored.files.len(), 3);
    assert_eq!(m.get(id).unwrap().total_size, Some(4_200_000));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_resume_and_remove_with_files() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let m = manager(runner(data.path(), &seed));
    let mut rx = m.engine().subscribe();

    let info = parse_torrent(&seed.bytes).unwrap();
    let id = m
        .add_torrent(
            &NewTorrent {
                url: "pack.torrent".into(),
                file_path: out.path().join("pack"),
                info_hash: info.info_hash.clone(),
                metainfo: Some(seed.bytes.clone()),
                magnet: None,
                total_size: Some(info.selected_size(None)),
                only_files: None,
            },
            false,
        )
        .unwrap();
    // Slow enough to pause half-way (4.2 MB at 1 MiB/s).
    m.engine().set_download_limit(id, 1024 * 1024).unwrap();
    m.start(id).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Progress { id: i, downloaded, .. } if *i == id && *downloaded > 0),
    )
    .await;
    m.pause(id).await.unwrap();
    let v = m.get(id).unwrap();
    assert_eq!(v.status, Status::Paused);
    assert!(v.downloaded < 4_200_000, "finished before the pause");

    m.start(id).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;
    for (name, _) in FILES {
        assert!(
            same(&out.path().join("pack").join(name), &seed.root.join(name)),
            "{name}"
        );
    }

    // Counted once: the live counters restart after a pause, the runner
    // does not count them twice (a few re-requested blocks at most).
    let used = m.engine().usage().view().today;
    assert!(
        (4_200_000..5_000_000).contains(&used),
        "data saver counted {used}"
    );

    // A fresh runner (app restarted) still deletes exactly the torrent's files.
    m.shutdown().await;
    let m2 = {
        let engine = Engine::new(m.engine().db_arc(), Arc::new(FsBackend)).unwrap();
        engine.set_torrent_runner(Arc::new(runner(data.path(), &seed)));
        Manager::new(engine).unwrap()
    };
    std::fs::write(out.path().join("keep.txt"), b"not ours").unwrap();
    m2.remove(id, true).await.unwrap();
    for (name, _) in FILES {
        assert!(
            !out.path().join("pack").join(name).exists(),
            "{name} left behind"
        );
    }
    assert!(out.path().join("keep.txt").exists());
}

fn whole_torrent(seed: &Seed, out: &Path) -> NewTorrent {
    let info = parse_torrent(&seed.bytes).unwrap();
    NewTorrent {
        url: "pack.torrent".into(),
        file_path: out.join("pack"),
        info_hash: info.info_hash.clone(),
        metainfo: Some(seed.bytes.clone()),
        magnet: None,
        total_size: Some(info.selected_size(None)),
        only_files: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn shares_the_global_limit_with_http() {
    let seed = seed().await;
    let http = TestServer::start(
        Content::Generated {
            len: 2 * 1024 * 1024,
            seed: 9,
        },
        ServerConfig::default(),
    )
    .await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let m = manager(runner(data.path(), &seed));
    m.engine().set_global_limit(1024 * 1024);
    let mut rx = m.engine().subscribe();

    let start = Instant::now();
    let h = m
        .add(
            &http.url("x.bin"),
            &AddOptions {
                dir: out.path().to_path_buf(),
                ..Default::default()
            },
            true,
        )
        .await
        .unwrap();
    let t = m
        .add_torrent(&whole_torrent(&seed, out.path()), true)
        .unwrap();

    let (mut h_done, mut t_done) = (None, None);
    tokio::time::timeout(Duration::from_secs(60), async {
        while h_done.is_none() || t_done.is_none() {
            match rx.recv().await {
                Ok(Event::Completed { id, .. }) if id == h => h_done = Some(start.elapsed()),
                Ok(Event::Completed { id, .. }) if id == t => t_done = Some(start.elapsed()),
                Ok(Event::Failed { message, .. }) => panic!("{message}"),
                _ => {}
            }
        }
    })
    .await
    .expect("downloads did not finish");
    let (h_done, t_done) = (h_done.unwrap(), t_done.unwrap());
    let all = h_done.max(t_done).as_secs_f64();
    println!("http {h_done:?}, torrent {t_done:?}");
    for (name, _) in FILES {
        assert!(
            same(&out.path().join("pack").join(name), &seed.root.join(name)),
            "{name}"
        );
    }
    // ~6 MiB through one 1 MiB/s limit. Approximate by design: librqbit
    // allows a 1 s burst and the last HTTP chunk does not wait out the
    // debt torrents left. Unlimited, the torrent takes ~1 s over localhost.
    assert!(all >= 3.0, "limit exceeded: everything in {all:.2}s");
    assert!(
        t_done.as_secs_f64() >= 2.5,
        "torrent ignored the global limit: {t_done:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_own_limit_applies_while_running() {
    let seed = seed().await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let m = manager(runner(data.path(), &seed));
    let mut rx = m.engine().subscribe();
    let id = m
        .add_torrent(&whole_torrent(&seed, out.path()), false)
        .unwrap();
    // 4.2 MB at 256 KiB/s would take ~16 s.
    m.engine().set_download_limit(id, 256 * 1024).unwrap();
    m.start(id).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Progress { id: i, downloaded, .. } if *i == id && *downloaded > 0),
    )
    .await;
    let lifted = Instant::now();
    m.engine().set_download_limit(id, 0).unwrap();
    wait_for(
        &mut rx,
        |e| matches!(e, Event::Completed { id: i, .. } if *i == id),
    )
    .await;
    assert!(
        lifted.elapsed() < Duration::from_secs(8),
        "{:?}",
        lifted.elapsed()
    );
    for (name, _) in FILES {
        assert!(
            same(&out.path().join("pack").join(name), &seed.root.join(name)),
            "{name}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_gets_a_share_when_a_torrent_already_uses_the_limit() {
    let seed = seed().await;
    let http = TestServer::start(
        Content::Generated {
            len: 1024 * 1024,
            seed: 5,
        },
        ServerConfig::default(),
    )
    .await;
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let m = manager(runner(data.path(), &seed));
    m.engine().set_global_limit(512 * 1024);
    let mut rx = m.engine().subscribe();

    let start = Instant::now();
    let t = m
        .add_torrent(&whole_torrent(&seed, out.path()), true)
        .unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let h = m
        .add(
            &http.url("y.bin"),
            &AddOptions {
                dir: out.path().to_path_buf(),
                ..Default::default()
            },
            true,
        )
        .await
        .unwrap();

    let (mut h_done, mut t_done) = (None, None);
    tokio::time::timeout(Duration::from_secs(90), async {
        while h_done.is_none() || t_done.is_none() {
            match rx.recv().await {
                Ok(Event::Completed { id, .. }) if id == h => h_done = Some(start.elapsed()),
                Ok(Event::Completed { id, .. }) if id == t => t_done = Some(start.elapsed()),
                Ok(Event::Failed { message, .. }) => panic!("{message}"),
                _ => {}
            }
        }
    })
    .await
    .expect("downloads did not finish");
    let (h_done, t_done) = (h_done.unwrap(), t_done.unwrap());
    println!("torrent-first: http {h_done:?}, torrent {t_done:?}");
    // 4.2 MB + 1 MiB at 0.5 MiB/s ≈ 10 s; bursts allow ~1.5 s less.
    assert!(h_done.max(t_done).as_secs_f64() >= 7.5, "limit exceeded");
    // Not starved: HTTP (1 MiB, started at 3 s) ends before the torrent.
    assert!(
        h_done < t_done,
        "HTTP waited for the torrent: {h_done:?} vs {t_done:?}"
    );
}
