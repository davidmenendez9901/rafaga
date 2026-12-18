# Implementation log

> Read this first when resuming. `plan.md` is the spec; this file records where we are.
> Update it at the end of every work session and whenever a task is finished or blocked.

## Current position

- **Sprint:** 3 — Multi-connection and dynamic splitting
- **Status:** not started
- **Next step:** preallocate the file and generalize `engine.rs` from one segment to N workers (default 8, max 16), each with its own HTTP/1.1 connection; testkit already counts TCP connections (`TestServer::connections`).

## Standing decisions

- 2026-12-18 — Delivery order: macOS first (Stage A, Sprints 1–13), then Stage B (see plan.md §1, §6a).
- 2026-12-18 — License: **GPL-3.0** (`GPL-3.0-or-later`).
- 2026-12-18 — Apple Developer Program account: confirmed available.
- 2026-12-18 — GitHub Actions is unavailable until January 2027. Workflows are written but cannot run; CI-based ACs are verified locally (macOS) and marked "pending CI" below until the first real run.
- Security: nothing secret is committed. `.gitignore` covers `.env*` (except `.env.example`), keys, certificates, provisioning profiles; a gitleaks pre-commit hook blocks secrets. Never push without the user's explicit request.

## Pending CI verification

(ACs verified locally that still need a real GitHub Actions run.)

- Windows build: since Sprint 2 the local cross-check is impossible (SQLite and aws-lc are C code that cannot be cross-built for MSVC from macOS). Only the CI `windows-build` job can verify it.
- Sprint 1 AC: run `.github/workflows/ci.yml` for real (macOS + Linux tests, Windows build, cargo-deny, gitleaks, pnpm). Locally `./scripts/check.sh` passes and `cargo check --target x86_64-pc-windows-msvc` passes; workflows validated with actionlint.

## Sprint history

(Newest first. For each sprint: tasks done, AC result, deviations from plan, follow-ups.)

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
