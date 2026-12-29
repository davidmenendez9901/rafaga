//! Shared by the torrent integration tests: a local seeder and helpers.
#![allow(dead_code)]

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use librqbit::{CreateTorrentOptions, ListenerMode, ListenerOptions, Session, SessionOptions};
use rafaga_core::db::{Db, NewTorrent};
use rafaga_core::storage::FsBackend;
use rafaga_core::{Engine, Event, Manager};
use rafaga_torrent::{Config, LibrqbitRunner, parse_torrent};
use tokio::sync::broadcast::Receiver;

pub const FILES: [(&str, usize); 3] = [
    ("a.bin", 1_500_000),
    ("b.bin", 700_000),
    ("c.bin", 2_000_000),
];

pub struct Seed {
    pub _src: tempfile::TempDir,
    pub root: PathBuf,
    pub bytes: Vec<u8>,
    pub addr: SocketAddr,
    pub _session: Arc<Session>,
}

pub async fn seed() -> Seed {
    let files: Vec<(String, usize)> = FILES.iter().map(|(n, l)| (n.to_string(), *l)).collect();
    seed_files(&files).await
}

/// A local seeder for a torrent named "pack" with these files (paths may
/// have folders).
pub async fn seed_files(files: &[(String, usize)]) -> Seed {
    let src = tempfile::tempdir().unwrap();
    let root = src.path().join("pack");
    std::fs::create_dir(&root).unwrap();
    for (i, (name, len)) in files.iter().enumerate() {
        let data: Vec<u8> = (0..*len).map(|x| (x * 31 + i * 7) as u8).collect();
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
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

pub fn runner(data: &Path, seed: &Seed) -> LibrqbitRunner {
    LibrqbitRunner::new(Config {
        seed_tick: Duration::from_millis(200),
        data_dir: data.to_path_buf(),
        dht: false,
        localhost_only: true,
        extra_peers: vec![seed.addr],
    })
}

pub fn manager(runner: LibrqbitRunner) -> Arc<Manager> {
    let engine = Engine::new(Arc::new(Db::open_in_memory().unwrap()), Arc::new(FsBackend)).unwrap();
    engine.set_torrent_runner(Arc::new(runner));
    Manager::new(engine).unwrap()
}

pub async fn wait_for(rx: &mut Receiver<Event>, pred: impl Fn(&Event) -> bool) {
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

pub fn same(a: &Path, b: &Path) -> bool {
    std::fs::read(a).ok() == std::fs::read(b).ok()
}

pub fn whole_torrent(seed: &Seed, out: &Path) -> NewTorrent {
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
