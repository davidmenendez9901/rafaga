//! Standalone test server for fault-injection scripts (Toxiproxy / tc netem).
//!
//! `rafaga-testserver --size 4194304 --seed 7 [--port 18080]` serves generated
//! content at any path and prints `READY <port> <sha256>` once listening.

use std::time::Duration;

use rafaga_testkit::{Content, ServerConfig, TestServer, generated_chunk};
use sha2::{Digest, Sha256};

#[tokio::main]
async fn main() {
    let mut size: u64 = 4 * 1024 * 1024;
    let mut seed: u64 = 7;
    let mut port: Option<u16> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let v = args.next().unwrap_or_default();
        match a.as_str() {
            "--size" => size = v.parse().expect("--size"),
            "--seed" => seed = v.parse().expect("--seed"),
            "--port" => port = Some(v.parse().expect("--port")),
            other => panic!("unknown argument {other}"),
        }
    }
    let mut h = Sha256::new();
    let mut off = 0;
    while off < size {
        let n = (size - off).min(4 * 1024 * 1024);
        h.update(generated_chunk(seed, off, n as usize));
        off += n;
    }
    let sha: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let server = TestServer::start_on(
        port.unwrap_or(0),
        Content::Generated { len: size, seed },
        ServerConfig::default(),
    )
    .await;
    println!("READY {} {sha}", server.port());
    loop {
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}
