# Implementation log

> Read this first when resuming. `plan.md` is the spec; this file records where we are.
> Update it at the end of every work session and whenever a task is finished or blocked.

## Current position

- **Sprint:** 5 — Tauri shell and core UI (macOS)
- **Status:** in progress — core side done (commit e5e4071: `events.rs` typed event bus, `manager.rs` Manager with stale-row reset, tests/manager.rs).
- **Next step:** scaffold `apps/desktop` (Tauri 2.13 + React 19 + Vite 8 + TS, pnpm) with `src-tauri` as a workspace member embedding `rafaga_core::Manager`; Tauri commands add/start/pause/remove/list/refresh/pause_all/resume_all; forward `Manager::subscribe()` events to the webview; then design tokens CSS, layout, settings, i18n, keepawake, quarantine xattr.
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

- Sprint 4 AC: CI job `netfault` (Toxiproxy + `tc netem`) has never run; verify in January.
- Sprint 3 1 GB AC test is `#[ignore]` (writes 1 GB). Decide in January whether CI runs it (e.g. nightly on macOS) or keeps it manual.
- Windows build: since Sprint 2 the local cross-check is impossible (SQLite and aws-lc are C code that cannot be cross-built for MSVC from macOS). Only the CI `windows-build` job can verify it.
- Sprint 1 AC: run `.github/workflows/ci.yml` for real (macOS + Linux tests, Windows build, cargo-deny, gitleaks, pnpm). Locally `./scripts/check.sh` passes and `cargo check --target x86_64-pc-windows-msvc` passes; workflows validated with actionlint.

## Sprint history

(Newest first. For each sprint: tasks done, AC result, deviations from plan, follow-ups.)

### Sprint 5 — Tauri shell and core UI (in progress)

- Core: `Event` enum (serde, `type` tag, camelCase) with `FailureKind` mapping errors to §6b rows; engine broadcasts events (1024-slot channel; progress is periodic so lag is harmless). `WaitingForNetwork`/`NetworkRestored` come from connection errors (single: retry loop; multi: tick with errors and no bytes).
- `Manager`: background tasks per download, `pause` waits for saved progress, `resume_all`/`pause_all`/`shutdown`, `DownloadView` with segment map for the inspector; resets stale `downloading` rows to `paused` (Sprint 2 follow-up done).
- Deviation: MSRV raised 1.90 → **1.94** (tauri 2.13 needs 1.92, tauri-plugin-dialog 2.9 needs 1.94). Local toolchain is 1.99.1.

### Sprint 4 — Slow and unstable networks (done 2026-12-18, AC pending CI)

- `retry.rs`: `RetryPolicy { max_retries (None = forever), base_delay, max_delay }`, exponential backoff with ±20 % jitter, `Retry-After` (seconds) honored, retryable-error classification. The consecutive-failure count resets whenever an attempt made progress, so a long download with periodic drops never runs out of retries.
- Multi-connection workers retry their own segment (from the last written byte); 429/503 → `Error::Throttled`, handled by the coordinator (fewer connections; if even the last one is refused, wait and retry with one). Single-connection path and the resume probe are wrapped in the same retry loop. Pausing during a backoff is immediate.
- Stall detection: `EngineConfig.stall_timeout` (30 s; 20 s in slow mode) → `Error::Stalled` → reconnect.
- Adaptive connections (`EngineConfig.adaptive`): AIMD-style — one connection fewer per second with errors (a worker is actively stopped and its segment requeued), one more after 10 quiet seconds, up to the configured maximum. Bandwidth-based growth beyond that is not attempted.
- Slow mode: `EngineConfig::slow()` — 4 connections, 256 KB blocks and splits, infinite retries, 0.5–10 s backoff.
- Expired links: 401/403/404/410 during a download → `Error::LinkExpired`; `Engine::refresh_url` accepts a new URL if the size matches (validators updated), keeps progress and sets the download back to `paused`. CLI `rafaga refresh <id> <url>`.
- Per-download headers: DB migration 3 (`referer`, `user_agent`, `cookies`); `RequestOptions` sent on every request; cookies are erased from the DB when the download completes.
- Proxies: `EngineConfig.proxy` (`http`, `https`, `socks5`, `socks5h`, with optional `user:pass@`); environment proxies are ignored (`no_proxy()`), so behavior is explicit. reqwest `socks` feature (built in, no new crates).
- CLI: `--slow`, `--infinite-retries`, `--proxy` (or `RAFAGA_PROXY`), `--referer`, `--user-agent`, `--cookie`, `--cookie-file`, `refresh`.
- testkit: forced drops (`drop_every`), stalls (`stall_after`), `fail_next(n, status)` with `Retry-After: 1`, global link rate, `forbidden_path`, request-header recording, a SOCKS5 proxy, and the `rafaga-testserver` binary.
- Fault harness: `scripts/netfault.sh` (Toxiproxy bandwidth toxic + link toggled down for 3 s every 60 s; `NETEM=1` adds `tc netem` 50±10 ms delay and 0.5 % loss on Linux) and a new CI job `netfault`.
- AC: in-process `tests/unstable.rs::ac_real_50kbps_drop_every_minute` (ignored by default; 4 MiB at 50 KB/s with a drop at 60 s) passed locally in 82.7 s; a time-compressed version runs always. Toxiproxy harness `scripts/netfault.sh` with real parameters passed locally: 4 MiB in 99 s through a 50 KB/s link down 3 s every 60 s, SHA-256 matches. `tc netem` only runs in CI (Linux).
- Not done / deferred: "system proxy" setting (use macOS proxy settings) → decide in Sprint 5 settings; network-change detection (we rely on retries; the UI event "waiting for network" lands with the event bus in Sprint 5).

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
