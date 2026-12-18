# Implementation log

> Read this first when resuming. `plan.md` is the spec; this file records where we are.
> Update it at the end of every work session and whenever a task is finished or blocked.

## Current position

- **Sprint:** 2 — Single-connection downloads and state
- **Status:** not started
- **Next step:** `Storage` trait + desktop file backend in `rafaga-core`, then the HTTP probe (`Range: bytes=0-0`) with reqwest (rustls, `http1_only`).

## Standing decisions

- 2026-12-18 — Delivery order: macOS first (Stage A, Sprints 1–13), then Stage B (see plan.md §1, §6a).
- 2026-12-18 — License: **GPL-3.0** (`GPL-3.0-or-later`).
- 2026-12-18 — Apple Developer Program account: confirmed available.
- 2026-12-18 — GitHub Actions is unavailable until January 2027. Workflows are written but cannot run; CI-based ACs are verified locally (macOS) and marked "pending CI" below until the first real run.
- Security: nothing secret is committed. `.gitignore` covers `.env*` (except `.env.example`), keys, certificates, provisioning profiles; a gitleaks pre-commit hook blocks secrets. Never push without the user's explicit request.

## Pending CI verification

(ACs verified locally that still need a real GitHub Actions run.)

- Sprint 1 AC: run `.github/workflows/ci.yml` for real (macOS + Linux tests, Windows build, cargo-deny, gitleaks, pnpm). Locally `./scripts/check.sh` passes and `cargo check --target x86_64-pc-windows-msvc` passes; workflows validated with actionlint.

## Sprint history

(Newest first. For each sprint: tasks done, AC result, deviations from plan, follow-ups.)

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
