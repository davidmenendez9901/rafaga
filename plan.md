# Ráfaga — Implementation Plan

> Open-source advanced download manager. One Rust engine shared by a Tauri desktop app (macOS, Windows), a Flutter Android app and browser extensions (Chrome, Safari, later Firefox/Edge).
> This file is the source of truth for Claude Code. Work phase by phase, sprint by sprint. Do not start a sprint until the previous sprint's acceptance criteria pass.

---

## 1. Goals

- **Speed:** up to 16 connections per file with IDM-style dynamic segment splitting.
- **Never lose progress:** pause/resume across app restarts, network drops and reboots, including on slow, unstable connections.
- **Protocols:** HTTP/HTTPS, magnet links, `.torrent` files and Telegram files.
- **Control:** queue with priorities, schedules, global and per-download speed limits, data caps.
- **Capture:** browser extensions on desktop (Chrome and Safari first); "Share → Ráfaga" and magnet links on Android; a Share extension on iOS.
- **Users:** the author (daily desktop use on macOS) first; later a group of friends who mainly download from Telegram.
- **Delivery in two stages:**
  - **Stage A — macOS:** HTTP engine, desktop app, Chrome extension, queue and limits → **Ráfaga 1.0 for macOS**. Then Safari extension and torrents as 1.x updates.
  - **Stage B — everything else:** Telegram, Windows, Android, Google Play, iOS, YouTube.
- **Out of scope for v1:** FTP. YouTube is a later optional module (GitHub/desktop builds only).

## 2. Architecture

```
Chrome extension ──Native Messaging──► rafaga-host ──local IPC──┐
Safari extension ──sendNativeMessage──► Safari appex (Swift) ────┤
                                                                 ▼
                                               Desktop app (Tauri 2 + React)
                                                                 │ Tauri commands
Android app (Flutter) ──flutter_rust_bridge──────────────────────┤
                                                                 ▼
                              rafaga-core (Rust): HTTP engine, queue, scheduler,
                              rate limiter, SHA-256 verify, SQLite state
                                 │                    │                 │
                          rafaga-torrent      rafaga-telegram      Storage backend
                            (librqbit)          (grammers)        (file path or fd)
```

- All download logic lives in Rust. UIs are thin.
- Extensions never talk to the app directly. Chrome (and later Firefox/Edge) launch `rafaga-host`, which forwards links to the running desktop app. Safari talks to an app extension (`.appex`) embedded in the app bundle, which forwards to the same local IPC endpoint. `rafaga-host` is not used for Safari.
- The local IPC endpoint must be reachable from the sandboxed Safari appex (e.g. a socket inside a shared App Group container); confirm in the Safari spike (Sprint 11).
- On Android there is no extension; links arrive via the Share sheet or magnet intents.

### 2a. Engine design rules

- **Real parallel connections:** segment requests use HTTP/1.1 (`http1_only`) and one TCP connection per segment. HTTP/2 would multiplex all ranges over a single connection and remove the speed gain.
- **Crash-safe ordering:** segment progress is written to SQLite only after the corresponding data has been flushed (`fsync`/`sync_data`) to the target file.
- **Storage abstraction:** the engine writes through a `Storage` trait (positional write, flush, preallocate, free space). Desktop uses file paths; Android later passes file descriptors from Kotlin (MediaStore/SAF). No direct `std::fs` calls outside the desktop storage backend.
- **Protocol-agnostic queue and limits:** queue, scheduler, rate limiter and data saver work on a generic "transfer" so torrents and Telegram plug in later without rewrites.

## 3. Tech stack

| Layer | Technology |
| --- | --- |
| Engine | Rust, tokio, reqwest (rustls, HTTP/1.1 for segments) |
| Torrents | librqbit |
| Telegram | grammers (MTProto client in Rust); TDLib is plan B |
| Persistence | SQLite via rusqlite (owned by the core) |
| Desktop | Tauri 2 + React + Vite + TypeScript |
| Mobile (Android, iOS) | Flutter + flutter_rust_bridge 2; Riverpod 3 (codegen), feature-first clean architecture, go_router, Freezed |
| Extension bridge | Chrome/Firefox/Edge: Native Messaging + `rafaga-host`. Safari: Safari Web Extension + Swift appex |
| Extension | WebExtension Manifest V3, TypeScript (shared code for Chrome, Safari, Firefox, Edge) |
| Access server | Supabase (table + edge function) for Telegram invite codes |
| CI/CD | GitHub Actions + tauri-action |

## 4. Repository layout

```
rafaga/
├── crates/
│   ├── rafaga-core/       # HTTP engine, queue, scheduler, limits, SQLite, Storage trait
│   ├── rafaga-torrent/    # librqbit integration
│   ├── rafaga-telegram/   # grammers integration (MTProto)
│   ├── rafaga-host/       # Native Messaging host (Chrome, later Firefox/Edge)
│   └── rafaga-cli/        # CLI to exercise the engine without a UI
├── apps/
│   ├── desktop/           # Tauri 2 (src-tauri/) + React (src/)
│   │   └── safari/        # Xcode project for the Safari Web Extension appex
│   └── mobile/            # Flutter + rust/ (flutter_rust_bridge API)
├── extension/             # WebExtension MV3 (shared sources, per-browser manifests)
├── server/                # Supabase migrations + edge function (Telegram access)
├── docs/                  # architecture, contributing, privacy policy
└── .github/workflows/     # CI, tests, releases
```

## 5. Conventions for Claude Code

- Code, comments, commits and docs in **English**. UI strings localized (es, en).
- Conventional commits (`feat:`, `fix:`, `chore:` …). One logical change per commit.
- Every engine feature ships with tests. `cargo test`, `cargo clippy -- -D warnings` and `cargo fmt --check` must pass before a sprint is closed.
- Optional modules are Cargo features from day one: `torrent`, `telegram`, `self-update`, `youtube`. Flutter uses flavors `github` and `play`.
- No secrets in the repo. Signing keys and Telegram credentials come from CI secrets, a local `.env` (git-ignored), the access server or user settings.
- Never write code that bypasses Telegram's protected-content flag, YouTube terms, or DRM.
- Logging: structured logs (`tracing`) with a rotating log file and an "Export logs" action in settings.

## 6. Hard rules (non-negotiable)

1. Respect Telegram's "Restrict saving content" (`noforwards`) flag in every build and with any `api_id`: show the file as protected and do not download it.
2. Respect `FLOOD_WAIT`: pause only the affected account for the requested seconds; keep an internal request limit below Telegram's.
3. Ráfaga only downloads. No mass messaging, auto-joining groups or member scraping.
4. The author's `api_id` is never in the source code or in any binary. It is delivered only to authorized users (see Sprint 16).
5. Users can always use their own `api_id`/`api_hash` from settings.
6. Telegram sessions are stored encrypted in the OS secure store and never leave the device.
7. Play flavor: no YouTube, no self-updater, no executable code downloads.

## 6a. Platform priority and UI design

- **macOS first, then everything else.** Stage A (Sprints 1–13) is developed, accepted and released on macOS only. During Stage A, Windows must only **compile** in CI; no Windows-specific work, testing or installers until the Windows sprint (Sprint 17). Android starts after Windows.
- **Mac builds:** Apple Silicon (arm64) only during Stage A; the universal binary is added in the Windows/Stage B transition if needed.
- **Visual design: to be decided during testing.** Build a clean, modern, functional UI first; the final look (materials, effects, styling) is chosen after hands-on testing on macOS.
  - Keep all styling in design tokens (colors, radii, spacing, effects) in one CSS file, so the look can change later without touching components.
  - Typography `system-ui`; follow system light/dark mode.
  - Icons: an open-source set (e.g. Lucide).
  - Working layout: sidebar (All, Active, Completed, categories; Torrents from Sprint 12; Telegram from Sprint 14), main list, inspector panel with segment map, toolbar with Add / Pause all / Resume all.

## 6b. Notifications

The core emits typed events on an event bus; each UI (desktop, Android) turns them into native notifications plus an in-app notification center with history. Nothing is hard-coded per platform. Rows are implemented when their module lands.

| Event | Default | Actions | Lands in |
| --- | --- | --- | --- |
| Download completed | On | Open file, Show in folder | Sprint 5 |
| Download failed (retries exhausted) | On | Retry, Details | Sprint 5 |
| Waiting for network / network restored, downloads resumed | Off (in-app only) | — | Sprint 5 |
| Link expired, needs a new URL | On | Paste new link | Sprint 5 |
| File changed on server (resume blocked) | On | Restart, Delete | Sprint 5 |
| Checksum mismatch | On | Retry, Details | Sprint 5 |
| Low disk space (download paused) | On | Show in folder | Sprint 5 |
| Extension captured a download | Off (in-app only) | Open app | Sprint 7 |
| Queue finished | On | Open folder | Sprint 8 |
| Schedule started / paused the queue | Off (in-app only) | — | Sprint 9 |
| Data cap reached | On | Raise cap, Details | Sprint 9 |
| App update available | On | Update | Sprint 10 |
| Torrent finished / seeding stopped | On / Off | Open file | Sprint 12 |
| Telegram: long FLOOD_WAIT (> 60 s) | On | — | Sprint 14 |
| Telegram: session expired or logged out | On | Log in | Sprint 14 |
| Telegram: protected files skipped in a batch | On | Details | Sprint 15 |
| Telegram: credentials revoked or rotated | On | Settings | Sprint 16 |

- **Settings:** toggle and sound per event, quiet hours, "only when the app is in the background", group several completions into one summary notification.
- **Android:** one notification channel per event group (Progress, Completed, Errors, Telegram, Updates) so users can tune them in system settings; the progress notification stays separate.
- **Desktop:** native notifications via the Tauri notification plugin with action buttons; tray icon badge for errors.
- **Errors are actionable:** every error notification says what happened in plain words and offers the next step.

---

## 7. Phases and sprints

Sprints are 2 weeks. Each sprint lists tasks and acceptance criteria (AC).

# Stage A — macOS

### Phase 0 — Foundation

**Sprint 1 — Monorepo and CI**
- [ ] Cargo workspace with all crates as stubs; pnpm workspace for desktop UI and extension.
- [ ] Cargo features `torrent`, `telegram`, `self-update`, `youtube` wired (empty modules).
- [ ] GitHub Actions: build + test on macOS and Linux, with and without optional features; Windows job is compile-only (`cargo check`/`cargo build`, no tests required).
- [ ] `cargo-deny` for licenses and advisories; Dependabot.
- [ ] README, CONTRIBUTING, LICENSE (GPL-3.0-or-later), `.env.example`.
- [ ] Logging setup (`tracing`, rotating file).
- **AC:** CI green on macOS and Linux (build + tests) and Windows (compile), with and without optional features.

### Phase 1 — HTTP engine + CLI

**Sprint 2 — Single-connection downloads and state**
- [ ] `Storage` trait and desktop file backend (§2a).
- [ ] Probe with `Range: bytes=0-0`: size, range support, ETag, Last-Modified, filename from `Content-Disposition`.
- [ ] SQLite schema: downloads, segments, settings. Versioned migrations from day one (forward-only, tested on upgrade).
- [ ] Single-connection download with resume from last persisted byte; flush before persisting progress (§2a).
- [ ] Free-disk-space check before starting.
- [ ] `rafaga-cli add|pause|resume|list|rm`.
- **AC:** kill the process (`SIGKILL`) mid-download, resume, file matches the original byte for byte.

**Sprint 3 — Multi-connection and dynamic splitting**
- [ ] Preallocated file, positional writes through `Storage`.
- [ ] HTTP/1.1 client for segments, one TCP connection per segment (§2a).
- [ ] N segments (default 8, max 16); per-segment progress persisted periodically.
- [ ] Dynamic splitting: when a connection finishes, split the largest remaining segment in half and take the second half (with a minimum segment size).
- [ ] Fallback to one connection when ranges are unsupported.
- [ ] Safe resume: if ETag/Last-Modified/size changed, stop and warn instead of mixing data.
- [ ] Optional SHA-256/MD5 verification.
- **AC:** 1 GB file, 8 connections (verified as 8 distinct TCP sockets to the server), process killed twice, resumes and SHA-256 matches.

**Sprint 4 — Slow and unstable networks**
- [ ] Slow mode: 256 KB blocks, quick resume after drops.
- [ ] Adaptive connection count (increase with bandwidth, decrease on errors/timeouts).
- [ ] Retries with exponential backoff; optional infinite retries; auto-resume when the network returns.
- [ ] Stall detection (zero bytes for N seconds → reconnect).
- [ ] Proxy support: HTTP and SOCKS5.
- [ ] Refresh expired link: accept a new URL and continue if size matches.
- [ ] Cookies, referer and user-agent per download.
- [ ] Network-fault test harness with Toxiproxy and `tc netem` (Linux CI runner only; Toxiproxy-based tests also run locally on macOS).
- **AC:** a download completes at 50 KB/s with a forced drop every minute, reproducible in CI.

### Phase 2 — Desktop MVP (macOS)

**Sprint 5 — Tauri shell and core UI**
- [ ] Tauri 2 app embedding `rafaga-core`; commands + event stream for progress.
- [ ] Design tokens file and light/dark mode per §6a.
- [ ] Layout per §6a: sidebar, list, inspector, toolbar.
- [ ] Core event bus with typed events for every §6b row available so far; modules add theirs as they land.
- [ ] In-app notification center with history.
- [ ] Download list: progress, speed, ETA, segment map; add/pause/resume/delete.
- [ ] Settings: download folder, max connections, theme (light/dark), language (es/en). i18n library chosen and wired.
- [ ] Prevent system sleep while downloads are active (`IOPMAssertion`); release it when idle.
- [ ] Set the `com.apple.quarantine` extended attribute on completed files, as browsers do.
- **AC:** full download lifecycle works from the UI on macOS; the Mac does not idle-sleep during an active download; Windows compiles in CI.

**Sprint 6 — macOS integration and signed builds**
- **Prerequisite:** paid Apple Developer Program account (see §8).
- [ ] Menu bar / tray icon (error badge); launch at login via `SMAppService`.
- [ ] Native notifications with action buttons for the §6b events available so far; per-event settings, quiet hours, grouping.
- [ ] Clipboard URL detection; drag and drop of links onto the window and the Dock icon.
- [ ] Single-instance + local IPC endpoint (used by `rafaga-host` and later the Safari appex; place it where a sandboxed appex can reach it, see §2).
- [ ] CI builds an arm64 `.dmg` signed with Developer ID and notarized (stapled).
- **AC:** CI produces a signed, notarized `.dmg` that installs and opens on a clean Mac with no Gatekeeper warning.

### Phase 3 — Chrome extension

**Sprint 7 — Chrome extension + Native Messaging**
- [ ] `rafaga-host` binary, shipped inside the app bundle. The app writes the Native Messaging host manifest (`~/Library/Application Support/Google/Chrome/NativeMessagingHosts/`) on first launch and repairs it if missing.
- [ ] MV3 extension (shared sources, per-browser manifest): intercept downloads by min size and file types; context menu "Download with Ráfaga" and "Download all links" with filter; forward cookies (including HttpOnly via the `cookies` API), referer, UA.
- [ ] Fallback to the browser's own download if the app is not running or not installed.
- [ ] Popup with connection status.
- [ ] Edge manifest/build (same code; nearly free). Not part of the AC.
- [ ] Prepare Chrome Web Store listing (permission justifications for `downloads`, `cookies`, `nativeMessaging`, host permissions). Publishing happens in Sprint 10.
- **AC:** a download behind a logged-in session is captured in Chrome on macOS and completes in Ráfaga.

### Phase 4 — Queue, scheduling and limits

**Sprint 8 — Queue control**
- [ ] Queue, scheduler and limits built on a protocol-agnostic transfer abstraction (§2a).
- [ ] Max concurrent downloads, priorities, drag-to-reorder.
- [ ] Categories by extension (Video, Programs, Documents, Archives) with target folders.
- [ ] On queue finish: notify, sleep or shut down. Sleep/shut down uses AppleEvents; request the permission and handle denial with a clear message.
- **AC:** with max concurrent = 2, a queue of 6 downloads runs in priority order, reordering takes effect immediately, files land in their category folders, and "sleep on finish" works (or explains why it can't).

**Sprint 9 — Schedules, speed limits and data saver**
- [ ] Schedules: start/pause by time and weekday.
- [ ] Token-bucket speed limit, global and per download.
- [ ] Data saver: daily/monthly MB cap; warn before large downloads; single active download in very low bandwidth.
- **AC:** a scheduled queue starts and pauses on time, respects the global speed limit, and stops when the MB cap is reached.

### Phase 5 — Ráfaga 1.0 for macOS

**Sprint 10 — Mac release**
- [ ] Tauri updater with signed updates (feature `self-update`); "App update available" notification.
- [ ] Release pipeline: tagged release → signed, notarized `.dmg` + update manifest + checksums on GitHub Releases.
- [ ] Publish the Chrome extension on the Chrome Web Store.
- [ ] Privacy policy (what is stored, telemetry opt-in, no data leaves the device).
- [ ] Project site on a subdomain of davidmenendez.dev.
- [ ] Protected `main` branch; signing keys and secrets only in GitHub Actions.
- [ ] Full manual test pass of every Stage A feature on macOS.
- **AC:** a new user on a clean Mac installs Ráfaga 1.0 and the Chrome extension, downloads with no OS warnings, and receives a later 1.0.x update through the updater.

### Phase 6 — macOS 1.x updates

**Sprint 11 — Safari extension (1.1)**
- [ ] **Spike first (max 3 days), document results in `docs/safari.md` and adjust this sprint's tasks and AC before continuing.** Verify:
  - whether Safari supports the WebExtension `downloads` API (download interception) or only context menus and content-script link capture;
  - whether the `cookies` API is available and returns HttpOnly cookies;
  - how to build the `.appex` with Xcode and embed and sign it inside the Tauri `.app` bundle in CI;
  - that a Developer ID–signed, notarized app (outside the Mac App Store) can ship a Safari Web Extension that users enable in Safari settings;
  - how the sandboxed appex reaches the app's local IPC endpoint (e.g. App Group container socket).
- [x] Spike done 2026-12-18, see `docs/safari.md`: no `downloads` API (no interception), no HttpOnly cookies, Developer ID distribution works from Safari 18.4, IPC through a socket in the App Group container `QK8UL8V9R2.app.rafaga`.
- [ ] Safari build of the shared extension sources (context menu, "download all links", popup; no `downloads` permission); `sendNativeMessage`.
- [ ] Swift `SafariWebExtensionHandler` (Xcode project in `apps/safari/`) forwards each request to the app's group-container socket, launching the app if needed.
- [ ] Desktop app: App Group entitlement and a second IPC socket in the group container; HTML-instead-of-file detection with the "download it in Safari" message.
- [ ] `release-mac.sh` builds, embeds and signs the `.appex` inside `Ráfaga.app` before notarizing.
- [ ] Onboarding screen in the app explaining how to enable the extension in Safari.
- **AC (adjusted by the spike):** in Safari 18.4+, from a notarized build, "Download with Ráfaga" on a link and "Download all links with Ráfaga" send downloads that complete; a download needing only non-HttpOnly cookies completes; one needing an HttpOnly session fails with the "download it in Safari" message instead of saving a login page. No automatic interception.

**Sprint 12 — Torrents: librqbit integration (1.2)**
- [ ] Spike (max 2 days): confirm librqbit lets Ráfaga enforce the shared rate limiter and queue (hooks, or wrapping its session limits). Document in `docs/torrent.md`.
- [ ] `rafaga-torrent` behind the `torrent` feature: magnet and `.torrent`, file selection before start, DHT.
- [ ] Shares the global rate limiter, queue and data saver with HTTP.
- [ ] `magnet:` protocol association; drag and drop of `.torrent` files; Torrents sidebar entry.
- **AC:** a public magnet (e.g. an Ubuntu ISO) downloads and verifies; clicking a magnet link in Chrome and Safari opens it in Ráfaga.

**Sprint 13 — Torrent polish (1.2)**
- [ ] Seeding limits by ratio or time; per-torrent peers/speed view.
- [ ] Persist and resume torrents across restarts.
- [ ] UI wording uses "torrent", never "BitTorrent".
- [ ] Release 1.2 through the updater.
- **AC:** torrent survives app restart and stops seeding at the configured ratio; 1.2 reaches an installed 1.1 via the updater.

# Stage B — Telegram, Windows, Android

### Phase 7 — Telegram (desktop)

**Sprint 14 — Login and single-file downloads**
- [ ] **Spike first (max 3 days), document in `docs/telegram.md`:** grammers support for parallel part downloads (including CDN DCs and `file_reference` refresh on long downloads), `noforwards` detection, MTProxy and SOCKS5, and real throughput for non-Premium accounts. If proxies or protected-content handling fall short, open an issue to evaluate TDLib before continuing.
- [ ] `rafaga-telegram` behind the `telegram` feature using grammers.
- [ ] Login: phone + code (+ 2FA password) and QR login.
- [ ] Session encrypted in OS secure store (Keychain, Credential Manager, Android Keystore). App appears as "Ráfaga" in Telegram → Devices. Logout also terminates the session server-side.
- [ ] Paste a `t.me/...` message link → download the file with parallel parts and per-block resume.
- [ ] Protected-content flag respected (hard rule 1). FLOOD_WAIT handling (hard rule 2).
- [ ] Credentials source: user's own `api_id` from settings or `.env` (for now).
- [ ] Telegram sidebar entry.
- **AC:** a 1 GB file from a channel downloads on desktop and resumes after cutting the network; a protected file is shown as protected and cannot be downloaded.

**Sprint 15 — Batch downloads and proxies**
- [ ] Browse a chat or channel; batch download with type filter (video, document, audio); queued sequentially.
- [ ] MTProxy/SOCKS5 connection (or documented decision).
- [ ] Telegram downloads share queue, limits and data saver.
- **AC:** batch of 20 files from a channel completes without FLOOD_WAIT errors surfacing to the user.

**Sprint 16 — Access control for the author's api_id**
- [ ] Revisit the approach before starting (see §8, "Telegram credential distribution").
- [ ] `server/`: Supabase tables `invites`, `devices`; edge function that validates an invite code and returns an Ed25519-signed token bound to the device, plus `api_id`/`api_hash`.
- [ ] Signed remote config at a subdomain of davidmenendez.dev; app rejects unsigned/invalid config.
- [ ] Settings screen: "Use David's credentials" (enter invite code) vs "Use my own api_id" (with guide link to my.telegram.org).
- [ ] Revocation: revoked tokens stop working at next config check; device limit per invite.
- [ ] Rotation: changing the remote config switches authorized users to a backup `api_id` without a new release.
- [ ] If the server is down, already-authorized users keep working with cached config.
- [ ] Optional anonymous telemetry: only Telegram credential errors.
- **AC:** invite → activation → download works; revoking blocks that device; rotating the api_id works without a new build.

### Phase 8 — Windows

**Sprint 17 — Windows release**
- [ ] Windows pass: manual test of every desktop feature on Windows 11 (sleep prevention, quarantine equivalent via Mark-of-the-Web, launch at login, notifications, tray).
- [ ] CI builds `.msi`; Windows code signing (evaluate Azure Trusted Signing); submit builds to Microsoft for false-positive review. **Decided 2026-12-30: the first releases ship unsigned (no paid certificate for now); signing comes later.** The updater signature (minisign, free) still protects updates.
- [ ] `rafaga-host` registration for Chrome and Edge on Windows (registry keys).
- [ ] Firefox extension: Native Messaging host manifest on macOS and Windows; AMO signing and listing.
- [ ] Edge Add-ons listing.
- [ ] Universal macOS binary if needed.
- [ ] Updater and release pipeline extended to Windows.
- **AC:** a new user installs on Windows 11 and downloads with no blocking OS warnings (an initial SmartScreen reputation notice is acceptable and documented); a download is captured from Chrome and Firefox on Windows.

### Phase 9 — Android

**Sprint 18 — Flutter app skeleton and bridge**
- [ ] Flutter app (Riverpod 3 codegen, feature-first clean architecture, go_router, Freezed); flavors `github` and `play`.
- [ ] flutter_rust_bridge 2 API over `rafaga-core`; progress stream. The engine runs in the app process independently of the UI.
- [ ] Android `Storage` backend: Kotlin opens the target (MediaStore or SAF) and passes a file descriptor to Rust for positional writes; verify preallocation behavior.
- [ ] Download list, add/pause/resume/delete, settings.
- **AC:** HTTP downloads work end to end on a physical device.

**Sprint 19 — Background and system integration**
- [ ] Background execution via user-initiated data transfer jobs (`JobScheduler.setUserInitiated`, Android 14+); `dataSync` foreground service only as fallback on older versions (Android 15 caps `dataSync` at ~6 h per 24 h). Validate multi-hour downloads on Android 15 and 16.
- [ ] Share sheet and `magnet:` intents.
- [ ] Storage via MediaStore (Downloads) or folder picker (SAF); no all-files access.
- [x] Battery-optimization exclusion guide (Xiaomi, Samsung, Huawei).
- [ ] Wi-Fi-only and charging-only options.
- [x] Notifications per §6b: channels by event group, actions (Open, Retry, Show in folder), notification center.
- **AC:** a 1 GB download continues with the screen off and resumes after a phone reboot; a download longer than 6 hours is not killed; completion and error notifications fire with working actions.

**Sprint 20 — Telegram, updates and APK release on Android**
- [ ] Telegram login (phone/QR), link sharing from the Telegram app, batch downloads, access control from Sprint 16.
- [ ] `github` flavor: self-update via GitHub Releases (requires install-unknown-apps permission). `play` flavor: no self-update.
- [ ] Export/import settings and queue (Telegram session excluded).
- [ ] Signed APK on GitHub Releases (`dev.davidmenendez.rafaga.github`).
- **AC:** a 1 GB Telegram download continues with the screen off and resumes after reboot; a friend installs the APK and receives an update.

### Phase 10 — Google Play

**Sprint 21 — Play release**
- [ ] `play` flavor (`dev.davidmenendez.rafaga`): no YouTube, no self-update.
- [ ] Neutral listing (no promises of movies/music), data safety form, background-transfer justification, current target SDK.
- [ ] Closed testing track with at least 12 testers for 14 consecutive days (required for new personal developer accounts before production).
- **AC:** Play approves the app and a friend installs and updates it from the store.

### Phase 11 — iOS (decided 2026-12-29, after Android)

Same Flutter app and Rust engine as Android; iPhone only (iPad runs the iPhone layout). Designs: the "iOS" page of the redesign canvas.

Platform limits that shape the design:
- **Background:** iOS gives an app no open-ended background execution. While the app is open, the Rust engine runs with up to 16 connections. When it goes to the background, active downloads are handed to a background `URLSession` (one connection per file, scheduled by the system, may wait for Wi-Fi or power); when the app returns, the engine takes them back from the bytes already written. The UI says which mode each download is in.
- **Files:** saved in the app's Documents folder, shown in the Files app under "On My iPhone › Ráfaga" (`UIFileSharingEnabled`, `LSSupportsOpeningDocumentsInPlace`). No shared Downloads folder.
- **Capture:** a Share extension ("Download with Ráfaga") hands the link to the app through an App Group; no `magnet:` handling.
- **Scope:** HTTP(S) downloads (and Telegram if it ships on Android). No torrents and no YouTube in the iOS build (App Review guidelines 5.2.3 and 2.5.x).
- **Charging-only:** not offered (no reliable API); Wi-Fi-only maps to `allowsCellularAccess = false`.

**Sprint 22 — iOS app and engine**
- [ ] Build `rafaga-core` for `aarch64-apple-ios` and the simulator targets; flutter_rust_bridge on iOS; Storage backend over plain files in Documents.
- [ ] iOS look from the design canvas: large titles, "+" in the navigation bar, swipe actions on rows, grouped settings, SF Symbols-style icons; same tokens as Android and desktop.
- [ ] Files app visibility; "Show in Files" and the share sheet for completed files.
- [ ] Layout by available width, not device: one pane below 600 px, list + detail side by side above it (iPhone Duo open, iPad, Android foldables); tabletop posture puts the active download above the fold and controls below; selection survives folding. Asymmetric safe areas. Designs: "iPhone Duo" page of the canvas.
- [ ] First-run "Ráfaga en iPhone" screen (what changes vs Android/desktop), a local notification when leaving the app with active downloads, and a banner on return naming what downloaded slowly.
- **AC:** HTTP downloads with 16 connections work end to end on a physical iPhone and the file opens from the Files app.

**Sprint 23 — Background transfers, Share extension and notifications**
- [ ] Hand-off to a background `URLSession` on `sceneDidEnterBackground`, Range requests from the bytes on disk; take back on return; relaunch handling (`handleEventsForBackgroundURLSession`).
- [ ] Per-row state "Continúa en segundo plano" and a one-time explanation sheet.
- [ ] Share extension with the compact add sheet; App Group handoff.
- [ ] Local notifications for completed and failed downloads (actions Open, Retry).
- **AC:** a 1 GB download started in the app finishes with the app in the background and the phone locked; it resumes at full speed when the app returns; a link shared from Safari starts a download.

**Sprint 24 — TestFlight and App Store**
- [ ] Bundle `dev.davidmenendez.rafaga`, App Group, signing with the existing team (Apple IDs and profiles registered only with the author's OK).
- [ ] TestFlight for friends first (external testing, no App Store review of the listing yet).
- [ ] Neutral App Store listing (a file download manager; no promises of media from third-party services), privacy labels, review notes explaining background transfers.
- **AC:** a friend installs it from TestFlight; the App Store either approves it or the rejection reason is documented and TestFlight stays the distribution channel.

### Phase 12 — YouTube (post v1)

**Sprint 25+ — Optional module**
- [ ] `youtube` feature with yt-dlp, GitHub and desktop builds only.
- [ ] yt-dlp updatable without a new app release.

---

## 8. Open decisions

- **License:** decided 2026-12-18: GPL-3.0-or-later (compatible with librqbit Apache-2.0 and grammers MIT/Apache-2.0).
- **Name:** confirm "Ráfaga" is free as app name and domain.
- **Apple Developer Program:** confirmed 2026-12-18 (account available).
- **Telegram library:** grammers by default; TDLib if the Sprint 14 spike finds gaps in proxies, protected content or parallel downloads.
- **Telegram credential distribution (Sprint 16):** any `api_id`/`api_hash` delivered to a device can be extracted, so the access server limits who gets it but cannot keep it secret. Rotating to a backup `api_id` after a ban could be read by Telegram as ban evasion and put both accounts at risk. Before Sprint 16, compare the full design with the simpler option of injecting the `api_id` in CI into official builds only (kept out of the source), plus "use my own api_id". Choosing that option would require changing hard rule 4.
- **Backup api_id:** requires a second Telegram account with a different phone number.

## 9. Not planned

- Mac App Store (sandbox limits). macOS ships as a notarized `.dmg`. iOS moved into the plan on 2026-12-29 (Phase 11); its background limits are handled there.
- Routing Telegram traffic through the author's server.
- Any option to bypass Telegram's protected content.
