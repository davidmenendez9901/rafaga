# Implementation log

> Read this first when resuming. `plan.md` is the spec; this file records where we are.
> Update it at the end of every work session and whenever a task is finished or blocked.

## Current position

- **Sprint:** 1 — Monorepo and CI
- **Status:** not started
- **Next step:** create the git repo, `.gitignore`, secret scanning, Cargo workspace stubs.

## Standing decisions

- 2026-12-18 — Delivery order: macOS first (Stage A, Sprints 1–13), then Stage B (see plan.md §1, §6a).
- 2026-12-18 — License: **GPL-3.0** (`GPL-3.0-or-later`).
- 2026-12-18 — Apple Developer Program account: confirmed available.
- 2026-12-18 — GitHub Actions is unavailable until January 2027. Workflows are written but cannot run; CI-based ACs are verified locally (macOS) and marked "pending CI" below until the first real run.
- Security: nothing secret is committed. `.gitignore` covers `.env*` (except `.env.example`), keys, certificates, provisioning profiles; a gitleaks pre-commit hook blocks secrets. Never push without the user's explicit request.

## Pending CI verification

(ACs verified locally that still need a real GitHub Actions run.)

## Sprint history

(Newest first. For each sprint: tasks done, AC result, deviations from plan, follow-ups.)
