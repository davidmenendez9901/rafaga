# Torrents: spike results (Sprint 12)

*Spike: 2026-12-18, librqbit 9.1.0 (Apache-2.0), toolchain 1.99.1 / MSRV 1.94.*

## What was checked

`crates/rafaga-torrent/tests/spike.rs` runs fully offline: one librqbit
session creates and seeds a three-file torrent; a second session (no DHT, no
trackers, TCP on localhost, seeder given as an initial peer) lists the files,
downloads two of them with a 1 MiB/s limit, and the test compares the bytes.
It passes repeatedly in about 1.5 s.

| Question | Answer |
| --- | --- |
| Builds with our stack | Yes, with `default-features = false, features = ["rust-tls"]` (rustls like the rest; no OpenSSL). About 350 crates in the tree, ~25 s extra on a clean build, only when the `torrent` feature is on. |
| Licenses | `cargo deny` licenses OK (Apache-2.0, MIT, BSD, …). |
| Advisories | One: RUSTSEC-2026-0293 in `ringbuf` 0.4 (double free if an element's `Drop` panics), pulled by `librqbit-utp` 0.7, which pins 0.4. uTP stores `u8` in the ring buffer, whose `Drop` cannot panic, so it is unreachable. Ignored in `deny.toml` with this reason; remove when librqbit-utp moves to ringbuf ≥ 0.5.2. |
| File selection before start | Yes: `add_torrent(.., list_only: true)` returns names and sizes without downloading; then `only_files: Some(ids)`. Pieces shared with unselected files are downloaded too, and librqbit creates unselected files at full size (sparse) with those shared pieces in them. The UI should say "partially" for them, or delete them on completion. |
| Rate limit | librqbit has its own token buckets: session `ratelimits` and per torrent `AddTorrentOptions.ratelimits`, changeable live (`Limits::set_download_bps`). The burst is about one second of traffic. There is no hook to await our `RateLimiter` per read: `TorrentStorage::pwrite_all` is synchronous, so blocking there would stall librqbit's tasks. |
| Counters for the data saver | Session counters (`fetched_bytes`, uploaded) and per torrent `stats().live.snapshot.fetched_bytes` / `uploaded_bytes`. |
| Magnet, DHT, trackers | Supported (`AddTorrent::from_url("magnet:…")`, DHT on by default with its own persistence). Not exercised offline; the AC's Ubuntu magnet is a manual/network test. |
| Persistence | librqbit has JSON session persistence and fastresume; Ráfaga keeps its own list instead (below). |

## Design for the `rafaga-torrent` crate

- **One librqbit `Session` per app**, owned by `rafaga-torrent`, created lazily
  the first time a torrent is added or resumed. DHT on, listening on a random
  port, UPnP **off** by default (opening router ports is a setting), local
  service discovery off.
- **Ráfaga's database is the source of truth.** A torrent is a row in
  `downloads` with `kind = torrent`, plus a `torrents` table with the info
  hash, the `.torrent` bytes (or the magnet until metadata arrives) and the
  selected file ids. On start Ráfaga adds it to the session with `paused`
  as needed; librqbit's own persistence stays off, and fastresume is used
  only to skip rehashing.
- **Queue:** the manager's queue already works on protocol-agnostic
  `Candidate`s. `Manager` gets a `TorrentRunner` trait object (defined in
  `rafaga-core`, implemented in `rafaga-torrent`, injected by the desktop app
  when the feature is on), and `spawn` dispatches by kind: HTTP runs the engine
  as today, torrents call `runner.start/pause`. Torrents count toward
  "downloads at the same time" until they finish downloading; seeding does
  not take a slot.
- **Shared speed limit:** one budget. A coordinator task (every 500 ms)
  reads the torrent session's fetched bytes and charges the delta to the
  global `RateLimiter` (debt-based, so HTTP readers wait for it), and sets
  librqbit's session `download_bps` to the global limit minus the HTTP rate
  of the last second (at least a quarter of the limit, so neither side
  starves). Upload has its own setting (default: 80 % of the download limit
  when one is set). Total stays within the limit plus librqbit's one-second
  burst.
- **Data saver:** the same coordinator adds downloaded **and uploaded** torrent
  bytes to `datasaver::Usage` (on a metered link both cost money); when the
  cap token fires, all torrents pause and go back to `Queued` like HTTP.
- **Privacy:** torrents reveal the user's IP address to peers and trackers.
  `docs/PRIVACY.md` and the site gain a section when torrents ship (1.2), and
  the first torrent shows a one-time notice.

## Adjusted Sprint 12 tasks

Unchanged in scope; the shared limiter is the coordinator above (budget
split + debt charging) rather than a per-read hook, which librqbit does not
offer.

## Changing the selection later (2026-12-29)

The user can skip or include files after adding a torrent (per-file view in
the desktop list). The torrent is paused, `FilePool::relocate` moves each
changed file between the download folder and `parts/<info hash>/<index>`
(keeping its bytes; librqbit's verified pieces stay valid because the bytes
move with the file), librqbit's `update_only_files` gets the new set, and the
torrent resumes. "Download in order" is not a librqbit feature: the runner
passes only the next two missing selected files (by name) as `only_files` and
advances as they complete; completion is judged on the user's whole
selection, not on librqbit's `finished`.

