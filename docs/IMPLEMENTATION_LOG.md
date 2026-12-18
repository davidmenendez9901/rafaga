# Implementation log

> Read this first when resuming. `plan.md` is the spec; this file records where we are.
> Update it at the end of every work session and whenever a task is finished or blocked.

## Current position

- **Sprint:** 4 — Slow and unstable networks
- **Status:** in progress. Done: retries/backoff/Retry-After, stall detection, testkit faults (drops, stalls, failing responses, global link rate, forbidden path, header recording), per-download referer/UA/cookies (cookies erased on completion), link refresh (`Engine::refresh_url`, CLI `refresh`), slow preset (256 KB blocks), adaptive connections (AIMD, sheds workers), CLI flags.
- **Next step:** proxy support (HTTP + SOCKS5: reqwest `socks` feature, `EngineConfig.proxy`, testkit SOCKS5 server for tests), then the AC test (50 KB/s link, forced drop every minute; `#[ignore]` long version + short always-on version) and the CI fault harness (Linux job: Toxiproxy bandwidth/reset toxics + `tc netem`, script in `scripts/`).
- **Process rule:** only commit when `./scripts/check.sh` exits 0 (chain with `&&`).

## Waiting on the user

(Things only the user can do or decide. The loop keeps working on everything else.)

- Nothing yet.

## Standing decisions

- 2026-12-18 — Delivery order: macOS first (Stage A, Sprints 1–13), then Stage B (see plan.md §1, §6a).
- 2026-12-18 — License: **GPL-3.0** (`GPL-3.0-or-later`).
- 2026-12-18 — Apple Developer Program account: confirmed available.
- 2026-12-18 — GitHub Actions is unavailable until January 2027. Workflows are written but cannot run; CI-based ACs are verified locally (macOS) and marked "pending CI" below until the first real run.
- Security: nothing secret is committed. `.gitignore` covers `.env*` (except `.env.example`), keys, certificates, provisioning profiles; a gitleaks pre-commit hook blocks secrets. Never push without the user's explicit request.

## Pending CI verification

(ACs verified locally that still need a real GitHub Actions run.)

- Sprint 3 1 GB AC test is `#[ignore]` (writes 1 GB). Decide in January whether CI runs it (e.g. nightly on macOS) or keeps it manual.
- Windows build: since Sprint 2 the local cross-check is impossible (SQLite and aws-lc are C code that cannot be cross-built for MSVC from macOS). Only the CI `windows-build` job can verify it.
- Sprint 1 AC: run `.github/workflows/ci.yml` for real (macOS + Linux tests, Windows build, cargo-deny, gitleaks, pnpm). Locally `./scripts/check.sh` passes and `cargo check --target x86_64-pc-windows-msvc` passes; workflows validated with actionlint.

## Sprint history

(Newest first. For each sprint: tasks done, AC result, deviations from plan, follow-ups.)

### Sprint 3 — Multi-connection and dynamic splitting (done 2026-12-18)

- `engine.rs` split into: `engine.rs` (config, add/run dispatch, checksum step, `blocking` helper), `single.rs` (one-connection fallback: no ranges or unknown size), `multi.rs` (coordinator + workers), `verify.rs` (SHA-256/MD5).
- `EngineConfig { connections: 8 (1..=16), min_split: 1 MiB }`; `Progress` now reports open connections.
- Multi-connection: file preallocated with `set_len`; one worker per segment, each on its own HTTP/1.1 connection with `Range: bytes=a-b`; dynamic splitting: when a worker ends, the largest remaining segment is split in half (never below `min_split`) and the new half gets a worker; splits are persisted immediately. Overlapping writes after a split are harmless (same validated file).
- Crash-safe persist: snapshot each segment's written bytes → `fsync` → one SQLite transaction. Workers flush their buffer every 0.5 s or 1 MiB.
- Server limits: if a connection gets 429/503 while others work, the engine lowers its connection count and requeues that segment (full retries/backoff are Sprint 4).
- DB migration 2: `checksum_algo`, `checksum_hex`; new `split_segment`, `persist_progress`; `reset_progress` collapses to one segment. `Storage::read_at` added for verification.
- CLI: `-n/--connections`, `--sha256`, `--md5`.
- testkit: on-the-fly generated content (1 GB without RAM), peak simultaneous connections, `max_connections` (answers 429).
- AC: `crates/rafaga-core/tests/multi.rs::one_gigabyte_eight_connections_interrupted_twice` (ignored by default because it writes 1 GB; run with `cargo test -p rafaga-core --release --test multi -- --ignored`): 8 simultaneous sockets verified, paused twice, SHA-256 matches. Passed locally in 7.3 s. Always-on tests cover 8 sockets, dynamic splits tiling the file, multi-segment resume, 429 degradation and checksums; CLI test SIGKILLs an 8-connection download twice.
- Real world: 8 connections on proof.ovh.net 100 MB + `kill -9` twice: SHA-256 matches. On the 1 GB file the server answered 429, the engine went from 8 to 5 connections and kept going; later runs were IP-rate-limited (429 on the probe, connection timeouts) → Sprint 4 retries.
- Mistake: three commits went in while clippy failed (command chain did not stop); fixed in `2477e30`. Rule added above.

### Sprint 2 — Single-connection downloads and state (done 2026-12-18)

- `rafaga-core`:
  - `storage.rs`: `Storage` trait (`write_at`, `sync`, `set_len`, `len`) and `StorageBackend` (`open`, `available_space`, `exists`, `remove`); `FsBackend` with `write_all_at` (Unix) and `seek_write` (Windows); free space via `fs4`.
  - `db.rs`: SQLite (WAL, `synchronous=FULL`, foreign keys) with forward-only migrations on `user_version`; tables `downloads`, `segments`, `settings`.
  - `probe.rs`: `Range: bytes=0-0` probe (size, range support, ETag, Last-Modified), file name from `Content-Disposition` (`filename*` first) or the URL, cross-platform sanitizing (incl. Windows reserved names).
  - `engine.rs`: `Engine::{add, run, pause, remove}`; single connection; 1 MiB write buffer; crash-safe persist every 1 s (write → `sync_data` → DB row); pause through a `CancellationToken` or through the DB status (works across processes); restart from zero when the server ignores `Range`; free-space checks; unique file names (`name (n).ext`); HTTP/1.1-only reqwest client with rustls.
  - Safe resume pulled forward from Sprint 3: resume is blocked (status `failed`) if size, ETag or Last-Modified changed.
- `rafaga-testkit` (new, test-only crate): HTTP/1.1 server with `Range`, throttling, switchable validators, request/connection counters, deterministic content.
- `rafaga-cli`: `rafaga [--data-dir] add|resume|pause|list|rm`; Ctrl-C pauses; default data dir `~/Library/Application Support/Rafaga`.
- AC: `crates/rafaga-cli/tests/kill_resume.rs` kills the CLI twice (SIGKILL), resumes, and the 8 MiB file matches byte for byte. Also checked by hand against a real 100 MB file (proof.ovh.net) with `kill -9`: SHA-256 matches.
- Deviations: `logging::init` now takes a default filter (CLI uses `warn`).
- Follow-ups: after a kill the row stays `downloading` until resumed; the desktop app (Sprint 5, single instance) must reset stale `downloading` rows to `paused` at startup.

### Sprint 1 — Monorepo and CI (done 2026-12-18, AC pending CI)

- Git repo (`main`), strict `.gitignore`, gitleaks config with Telegram rules, `.githooks/pre-commit` (gitleaks + forbidden file types). Verified the hook blocks a `.env` and an inline `api_hash`.
- Cargo workspace (edition 2024, MSRV 1.90, `unsafe_code = deny`): `rafaga-core`, `rafaga-torrent`, `rafaga-telegram`, `rafaga-host`, `rafaga-cli` (binary `rafaga`).
- Features: `rafaga-cli` is the composition root with `torrent`, `telegram`, `self-update`, `youtube`; `self-update`/`youtube` are empty modules in `rafaga-core`; `torrent`/`telegram` pull the optional crates (avoids a core → module dependency cycle).
- Logging: `rafaga_core::logging::init` (tracing, stderr + daily rotating file, 7 files kept), with test.
- `deny.toml`: license allowlist limited to GPL-3.0-compatible licenses; advisories, bans, sources.
- pnpm workspace (`apps/desktop`, `extension`) with placeholder packages; pnpm pinned to 12.18.0.
- `.github/workflows/ci.yml` (lint, test matrix macOS/Linux × default/all features, Windows build, cargo-deny, gitleaks, pnpm) and Dependabot.
- README, CONTRIBUTING, LICENSE (official GPL-3.0 text), `.env.example`, `scripts/check.sh` (local CI equivalent).
- Deviations: MSRV raised from 1.85 to 1.90 to get `time` ≥ 0.3.47 (RUSTSEC-2026-0009). `repository` field omitted until the GitHub repo exists.
- License check: all planned dependencies (tokio, reqwest, rustls, aws-lc, ring, rusqlite, librqbit, grammers, tauri, flutter_rust_bridge, tracing…) are MIT/Apache-2.0/ISC/BSD — compatible with GPL-3.0.
- Follow-ups: set `repository` in `Cargo.toml` once the GitHub repo exists.
