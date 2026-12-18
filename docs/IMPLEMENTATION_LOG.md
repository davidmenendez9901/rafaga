# Implementation log

> Read this first when resuming. `plan.md` is the spec; this file records where we are.
> Update it at the end of every work session and whenever a task is finished or blocked.

## Current position

- **Sprint:** 18 — Flutter app skeleton and bridge, **offline parts in progress** (2026-12-18). Sprints 14–16 (Telegram) wait on the user's MTProxy decision and `api_id`; Sprint 17 (Windows/Firefox) has its offline work done and waits on a Windows machine and store accounts. Sprints 5–13 are implemented, and their ACs wait only on the user (see "Waiting on the user").
- **Status:** Sprint 13 implemented (de3e3fb, e6388ae, 83711b4). Sprint 14 offline spike: 3e31979; 29a10ef verified it (libsql, `cargo deny`, one connection per DC), fixed the Sprint 13 review leftovers, and made the flaky dynamic-split test deterministic with the testkit `slow_from` option.
- **Next step:**
  - Plan gate: grammers has no MTProxy, so the user must choose between SOCKS5-only with grammers and evaluating TDLib (see "Waiting on the user"). Until then, build nothing on grammers APIs.
  - Done, library-independent, in `rafaga-telegram`:
    - `link`: `t.me`, `telegram.me`/`.dog` and `tg://` message links, public and `/c/` private, including topics.
    - `protect`: hard rule 1 on plain flags; a chat whose flags can't be read counts as protected.
    - `flood`: per-account `FloodGate` (hard rule 2; reports waits over 60 s) and `Pacer`.
    - `parts`: 512 KiB `upload.getFile` plan that meets Telegram's offset/limit rules for unaligned segments, plus `align` for split points.
    - 11 unit tests.
  - Done, core seam, library-independent:
    - `source::RangeSource` is the trait that segment downloads read from. HTTP is `HttpSource` (a `Range` GET); the multi-connection engine no longer depends on reqwest. `alignment()` makes splits land on part boundaries.
    - `telegram::TelegramProvider` turns a stored download into a source, checking protection first.
    - `Kind::Telegram`, with `Engine/Manager::add_telegram` (size required, ranges always on). Runs go through the same queue, resume, dynamic splits, limits and data saver as HTTP. Telegram downloads get Restart but not "new link".
    - New errors: `Error::Protected` (failure kind `protected`: native and in-app notice, no Retry), `NoTelegramSupport`, and a retryable `Network` for non-HTTP sources.
    - Tests in `tests/telegram_dispatch.rs`: aligned segments plus retry, resume without starting over, a protected file fails without writing anything, no provider / no new link / no size.
  - Done: `t.me`/`tg://` message links are no longer added as HTTP downloads, which would save Telegram's web page.
    - The Add dialog shows "not supported in this version yet".
    - The `add` command and the browser extension's IPC refuse them, using `rafaga_telegram::parse_link`; the desktop app now depends on `rafaga-telegram`, which has no MTProto library yet.
    - The TS `isTelegramLink` mirrors the Rust parser and has tests.
  - **Sprint 14 is paused on the user** (MTProxy decision, `api_id`); so are Sprints 15–16, which are also Telegram. Until then the loop moves to the parts of **Sprint 17** that can be done on this Mac without the user:
    - a Firefox build of the extension (MV3 background script, `browser_specific_settings.gecko.id`, `web-ext lint`);
    - the Firefox Native Messaging host manifest on macOS (registered by the app, like Chrome's);
    - the Windows registry registration code for Chrome/Edge/Firefox hosts, compiled with `cargo check --target x86_64-pc-windows-msvc -p rafaga-host` if that crate has no C dependencies.

    None of Sprint 17 can be marked passed without a Windows machine and store accounts.
  - **Sprint 17, done offline:**
    - Firefox build `extension/dist/firefox`: background script module, gecko ID `rafaga@davidmenendez.dev`, `data_collection_permissions: none`, options in a tab.
    - Firefox capture via `downloads.onCreated`: the download is paused, handed to Ráfaga, then erased or resumed. Firefox has no `onDeterminingFilename`.
    - The app writes the Firefox host manifest (`allowed_extensions`) to `~/Library/Application Support/Mozilla/NativeMessagingHosts` when Firefox is installed.
    - `rafaga-host` accepts Chromium (origin first) and Firefox (manifest path + add-on ID) callers.
    - Tests: a Rust test checks that the ID matches the extension build. Manual check in `TEST_PLAN_MAC.md` §4a.
    - **Not done:** `web-ext lint`. Its npm package would be a new dev dependency; run `npx web-ext lint -s extension/dist/firefox` when the AMO listing is prepared.
  - **Windows host registration (offline, type-checked only):**
    - `rafaga_ipc::host_manifest` now holds `manifest_json(host, Family)`, shared with macOS.
    - It writes `app.rafaga.host.chromium.json` and `.firefox.json` to `<app data>\native-host`, and points per-user registry keys (`HKCU\Software\{Google\Chrome, Microsoft\Edge, Chromium, BraveSoftware\Brave-Browser, Mozilla}\NativeMessagingHosts\app.rafaga.host`) at them on each launch, repairing them if the app moved. It uses `windows-registry` 0.101, already in the lockfile via Tauri.
    - `cargo clippy --target x86_64-pc-windows-msvc -p rafaga-ipc -p rafaga-host` passes. The desktop call site (`cfg(windows)` in `lib.rs`) cannot be compiled here.
    - **Pending, needs Windows:** a real run; the MSI uninstaller removing the keys and files.
  - **Windows IPC over a named pipe (offline, type-checked only):**
    - The server moved from the desktop app to `rafaga_ipc::server` (feature `server`, tokio), so it can be checked for Windows. Unix keeps `bind`/`serve`; Windows adds `bind_pipe` + `serve_pipe`.
    - Pipe name: random per launch (`new_pipe_endpoint`, 128 bits), published in `<app data>\ipc-pipe.txt` (`PIPE_FILE`, inside the user's profile) only after the first instance exists, and removed on exit. `rafaga-host` re-reads it on every send (`SocketApp.endpoint`), so "no file" = app closed → launch → retry. Reason (review): a fixed, guessable name could be created first by another local user, who would then receive links and cookies. `valid_pipe_name` ignores anything else in the file. `RAFAGA_IPC_SOCKET` still overrides. Options: `first_pipe_instance`, `reject_remote_clients`, 16 instances. The client opens with `security_qos_flags(SECURITY_IDENTIFICATION)` so the server cannot impersonate it.
    - Security: the default pipe ACL (write only for this user, administrators and SYSTEM; others read-only). No hand-written ACL, because that needs `unsafe` and the workspace denies it. Review on Windows whether that is enough.
    - Client: `client::exchange` is shared; on Windows `send` opens the pipe as a file and retries `ERROR_PIPE_BUSY` until the timeout. A pipe has no read timeout; the app answers within its own 10 s limit.
    - `rafaga-host` and the desktop handler now build on Windows. `cargo clippy --target x86_64-pc-windows-msvc -p rafaga-ipc -p rafaga-host --all-features --all-targets` passes; the macOS round-trip test still passes.
    - Launching a closed app on Windows (no longer a deviation): `rafaga-host` looks for the app's exe in its own folder, where Tauri installs the host, trying `WINDOWS_APP_EXES` = `Ráfaga.exe`, then `rafaga-desktop.exe`, because the exe name depends on the bundler. It starts the exe with `DETACHED_PROCESS | CREATE_BREAKAWAY_FROM_JOB` so the browser closing the host does not kill the app, and retries without breakaway if the browser's job forbids it.
    - **Pending, needs Windows:** confirm the installed exe name, and that the app survives Chrome closing the host. Also that the app does not inherit the host's stdin/stdout pipes (the extension's port must still disconnect when the host exits; `Stdio::null()` is set, but check with Chrome). Also decide whether a host- or login-started app should open hidden on Windows (macOS uses `open -g`).
    - **Fixed (review):** the pipe was created in Tauri's setup hook, which has no Tokio runtime, so creation would always fail and IPC would be off on Windows. Create → publish → serve now all run in the spawned task.
    - **Closed: stale pipe file / pipe squatting.** `ipc-pipe.txt` now holds the pipe name and a random 256-bit key (`getrandom`). Before sending anything, `client::send_to` sends a fresh nonce and requires HMAC-SHA256(key, nonce) back (`rafaga_ipc::auth`, HMAC over the existing `sha2`, checked against RFC 4231 vectors, constant-time compare). An impostor fails with `PermissionDenied`, so the host relaunches the app, which publishes a new name and key. The server drops clients that skip the challenge. The Unix socket is unchanged (no key; its 0600 permissions already exclude other users). Tested on macOS over a Unix socket: right key works, wrong key never sends the request, a client without the challenge is dropped.
    - **Known gap:** the Windows client has no read timeout, so a handler that hangs would hang the host (`SocketApp.timeout` only bounds the busy-wait). The app's own 10 s read limit covers the request side only.
    - **Pending, needs Windows:** a real round trip host → pipe → app, and a second user on the same machine being refused.
  - **Open at login on Windows (offline, type-checked only):**
    - New crate `rafaga-winsys`, pure Rust with `windows-registry` as a Windows-only dependency, so it can be checked from the Mac. `login`: `HKCU\…\CurrentVersion\Run` value `Ráfaga` = quoted exe path.
    - It is on when the value exists and Task Manager has not turned it off (`Explorer\StartupApproved\Run`, odd first byte = off).
    - Turning it on here also clears Task Manager's "off" record. "Open settings" opens `ms-settings:startupapps`.
    - `login_item.rs` has a Windows `imp`. `cargo clippy --target x86_64-pc-windows-msvc -p rafaga-winsys --all-targets` passes.
    - **Pending, needs Windows:** the toggle in Settings, and its agreement with Task Manager's Startup tab.
  - **Sleep / shut down when the queue finishes, Windows (offline, type-checked only):**
    - `rafaga_winsys::power`: shutdown `shutdown.exe /s /t 0` (the app's 60 s countdown already happened); sleep through PowerShell `SetSuspendState('Suspend', …)`, because `rundll32 powrprof.dll,SetSuspendState` hibernates when hibernation is on. No console window.
    - `power.rs` uses it on Windows; the macOS-only imports are behind cfg.
    - UI texts say "the computer" / "el equipo" instead of "the Mac", except the Automation-permission message, which only appears on macOS.
    - **Pending, needs Windows:** that sleep really sleeps (not hibernates), and that shutdown works without administrator rights.
  - **`magnet:` and `.torrent` on Windows (offline; the registry part type-checked only):**
    - `rafaga_winsys::assoc` registers ProgIDs `Rafaga.magnet`/`Rafaga.torrent`, `Capabilities` + `RegisteredApplications` (Settings › Default apps) and `.torrent\OpenWithProgids`, all under HKCU.
    - Like the macOS plist, it never replaces the user's handler. The bare `magnet` scheme is written only when `should_claim_magnet` says so: nothing handles it, or the handler is a Ráfaga exe (repairs it after the app moves). The `.torrent` default is never set.
    - Only installed builds register (when `rafaga-host` is bundled).
    - New `opened.rs` shared by every way things reach the app:
      - `Opened::from_urls` for macOS `RunEvent::Opened` (same behaviour as before);
      - `Opened::from_args` for the Windows command line, at launch and forwarded by the single-instance plugin (it ignores options, `-psn_…`, missing files and non-http schemes);
      - `deliver` queues torrents in `PENDING` and emits links.
    - **Limitation:** a web link passed at a cold start could be emitted before the webview listens. That cannot happen with the registered types (magnet and `.torrent` go through `PENDING`), only if someone runs the exe with an http URL.
    - **Pending, needs Windows:** clicking a magnet in Chrome with no torrent app installed / with qBittorrent installed (Ráfaga listed but not default); double-clicking a `.torrent` via "Open with"; the MSI uninstaller removing the keys.
  - **Desktop UI on Windows (offline):**
    - Tray: Tauri ignores "template" outside macOS, and the black glyph would vanish on a dark taskbar. Windows/Linux use the colour `icons/32x32.png`; on errors, `badged()` paints a red dot with a white ring. `badged` is cross-platform and tested on macOS, which caught that `Image::rgba` needs a non-`'static` borrow.
    - The tooltip shows the failed count, since Windows has no app badge (`set_badge_count` is macOS/Linux only).
    - The hint "it can stay in the menu bar" became "closing its window is enough" in both languages.
    - Checked and already fine: the Safari section only shows when the appex is in the bundle (`safari::embedded`), "Allow in System Settings" only when `requiresApproval` (never on Windows), and the Automation message only for the macOS `notAllowed` error.
    - **Pending, needs Windows:** how the icon looks at 100/150/200 % scaling (a 32 px source may look soft; a dedicated `.ico` with 16/20/24/32 px sizes can come with the MSI work).
  - **What "type-checked" covers (correction):** only the crates `rafaga-ipc`, `rafaga-host` and `rafaga-winsys` are compiled with `--target x86_64-pc-windows-msvc`. The desktop crate pulls in C code (SQLite, aws-lc) that does not cross-compile here, so **none of its Windows-only code has ever been compiled**:
    - `lib.rs`: the `#[cfg(windows)]` blocks in setup (startup arguments, `assoc::register`, `register_windows`), the Windows branch of `start_ipc`, and pipe-file removal on exit;
    - `login_item.rs` Windows `imp`; `power.rs` Windows `perform`;
    - `tray.rs` non-macOS `icon()` (its helper `badged` is compiled and tested on macOS);
    - every older `cfg(not(target_os = "macos"))` path in the app.
    The first Windows build (CI in January, or a Windows machine) may show compile errors there. See "Waiting on the user" for closing this earlier.
  - **Sprint 17 offline work is done.** What is left needs Windows, a Firefox profile or store accounts: build the MSI (`pnpm tauri build` on Windows), `web-ext lint` (new dev dependency), AMO and Edge Add-ons listings, and every "Pending, needs Windows" item above. Sprint 17 stays open.
  - **Sprint 18, done offline:**
    - `apps/mobile`: Flutter 3.50.3 app, Android only, feature-first (`lib/features/{downloads,settings}/{domain,data,application,presentation}`), Riverpod 3.5 with codegen (`@riverpod`), go_router 18, Freezed 4, l10n en/es (`lib/l10n/*.arb`, `flutter gen-l10n`). Generated `*.g.dart`, `*.freezed.dart` and `app_localizations*.dart` are committed so `flutter analyze` works without `build_runner`.
    - Flavors `github` (`dev.davidmenendez.rafaga.github`) and `play` (`dev.davidmenendez.rafaga`); `minSdk` 26; `INTERNET` permission in the main manifest. Both debug APKs build (`flutter build apk --debug --flavor github|play`, package names checked with `aapt2`).
    - Screens: download list (progress, speed, status, pause/resume, remove / remove and delete), add sheet (one http(s) link, same rule as the desktop), settings (theme, language, connections 1–16, downloads at once 1–10).
    - `DownloadsRepository` is the seam to the engine. Today `MemoryDownloadsRepository` (in memory, transfers nothing); next, the flutter_rust_bridge implementation.
    - Flutter 3.50 moved Material to `package:material_ui`; imports use it. Spanish needs `GlobalMaterialLocalizations.delegates` (plural, includes Cupertino).
    - 5 tests (link rule, sizes, progress, add/pause/resume/remove, language switch). `check.sh` runs `flutter analyze --fatal-infos` and `flutter test` when Flutter is installed.
    - Release builds are still signed with the debug key (Flutter's default); release signing comes with Sprint 20, key outside the repo.
  - **Sprint 18, findings for the bridge (from the review):**
    - Pin `flutter_rust_bridge` crate, Dart package and codegen to the same version, `=2.13.0` (crates.io's newest is a 2.14 beta).
    - Generated bridge code vs. workspace lints (`unsafe_code = "deny"`, edition 2024, `cargo fmt --check`, clippy `-D warnings`): give the bridge crate its own lint allowances or keep its generated file out of fmt; decide when generating.
    - TLS: reqwest 0.13's `rustls` uses `rustls-platform-verifier`, which on Android needs `rustls_platform_verifier::android::init_hosted(env, context)` once and its Kotlin component (Maven artifact); without it every HTTPS download fails.
    - The engine must be a process-wide singleton in Rust, not owned by the Flutter isolate (Sprint 19's background job will need it).
    - Storage: Kotlin opens the MediaStore/SAF target, calls `detachFd()`, and Rust takes ownership (one documented `unsafe` for `File::from_raw_fd`, like `login_item.rs`). Test positional writes on macOS with a temp-file fd; preallocation may be refused on these fds, so fall back to writing without it.
  - **Sprint 18, Rust side of the bridge (offline):**
    - New workspace member `apps/mobile/rust` (crate `rafaga-mobile`), plain Rust with no flutter_rust_bridge yet, so the crate, the Dart package and the codegen can later be pinned to the same version.
    - `Mobile` owns its own Tokio runtime (2 workers) and a `Manager`. The API is synchronous and callable from any thread: `list`, `add` (http(s) only, into `download_dir`), `pause`, `resume`, `remove(id, delete_file)`, `set_connections`, `set_max_concurrent`, `shutdown`.
    - `watch(sink)` sends the whole list now and after changes, coalesced to at most 4 updates a second, until the sink returns false (the bridge will pass a Dart `StreamSink`). Speeds come from `Event::Progress`.
    - `DownloadItem`/`DownloadState` mirror the Dart `Download`.
    - Process-wide engine: `init(MobileConfig)` (idempotent, behind a mutex) and `global()`. Rust owns it, not the Flutter isolate.
    - `fd` module: `FdOpener` (path → `OwnedFd`; Kotlin will `detachFd()` and hand it over), `FdBackend: StorageBackend`, and `FdStorage`, which tolerates a refused preallocation (growth) but not a refused shrink. The core gained `FileStorage::from_file`.
    - No `unsafe` yet: tests build `OwnedFd` from `File`. The raw-fd conversion comes with the Kotlin bridge.
    - `init` uses `FsBackend` (app-specific folder) until the Kotlin opener exists.
    - Tests:
      - `fd`: positional writes through a descriptor, reopen without truncation, remove; read-only fd refusing `ftruncate`;
      - `tests/end_to_end.rs`: real download from the testkit server through `FdBackend`: progress, pause (speed 0, size known), resume, completed content identical, watcher updates (empty list → downloading with speed → completed), remove with file. Stable 3/3, ~7 s.
  - **Next (Sprint 18):** with the Android tools ("Waiting on the user"): add `flutter_rust_bridge =2.13.0` with `cdylib`, generate the Dart API, the Dart `BridgeDownloadsRepository` replacing `MemoryDownloadsRepository`, `rustls-platform-verifier` init via JNI, and the Kotlin `FdOpener` (MediaStore Downloads).
  - **Loop paused 2026-12-18 ~06:30:** every remaining task needs the user: the Android tools (Sprint 18), the MTProxy decision and `api_id` (Sprints 14–16), or a Windows machine and store accounts (Sprint 17). What is left offline (Sprint 19 Dart-only settings) would be built blind on top of a bridge that does not exist yet, so it waits too. Resume with "continúa" after answering any item in "Waiting on the user".
  - Next, once a provider exists: the Telegram sidebar entry, the Settings section (`api_id` source, proxy), login, and the add flow that resolves the link (size, name, protection) before `add_telegram`. Nothing else is library-independent and worth doing before the decision.
  - The provider itself (grammers or TDLib) waits on the MTProxy decision and the user's `api_id`.
- **Process rule:** only commit when `./scripts/check.sh` exits 0 (chain with `&&`).

## Waiting on the user

(Things only the user can do or decide. The loop keeps working on everything else.)

- **Sprint 5 manual UI test (≈10 min).** Run `cd apps/desktop && pnpm tauri dev` (or open `target/release/bundle/macos/Ráfaga.app` after `pnpm tauri build --bundles app`). Check: Add a link → progress, speed, ETA and segment map move; Pause / Resume (row and toolbar); quit the app mid-download and reopen → it shows Paused and resumes; Remove and "Remove and delete file"; Settings → theme light/dark/system, language es/en, connections; a completed file opens and "Show in folder" works; a notification appears on completion; while downloading `pmset -g assertions` lists "Downloading files" (automated test already passes). Tell me what looks wrong or ugly; final look is decided after this testing (plan §6a).
- **Sprint 7 manual test (blocks the Sprint 7 AC, ≈10 min).**
  1. Build and open the app once so it registers the Native Messaging host: `cd apps/desktop && pnpm tauri build --bundles app`, then open `target/release/bundle/macos/Ráfaga.app` (or run `pnpm tauri dev`).
  2. Build the extension: `pnpm --dir extension build`. In Chrome open `chrome://extensions`, turn on Developer mode, "Load unpacked" → pick `extension/dist/chrome`. The ID must be `ainagiklncgpdkflibpglikofiggiean`.
  3. Click the Ráfaga toolbar icon: it should say "Connected to Ráfaga 0.1.0".
  4. **AC:** on a site where you are logged in, download a file bigger than 1 MB that needs the session (e.g. a private file from Google Drive/Dropbox, or an invoice PDF from an account). Chrome's copy should disappear, the download appears in Ráfaga with an in-app "Browser extension sent a download" notice, and it completes with the right content (not a login page).
  5. Also try: right-click a link → "Download with Ráfaga"; right-click a page → "Download all links with Ráfaga" (filter, select, send); quit Ráfaga and download again → Chrome keeps the download itself (popup says "not running"). Optional: Edge with `extension/dist/edge`.
- **Sprint 8 manual check (≈3 min, the rest of the AC is automated).** In Settings choose "When the queue finishes → Sleep the Mac", start one small download, and when it ends a 60 s countdown appears (Cancel works); let it run and the Mac sleeps. Optional: try "Shut down the Mac" once — macOS asks to let Ráfaga control "System Events"; if you deny it, Ráfaga shows how to allow it (that is the expected "explains why it can't"). Signed builds carry the `apple-events` entitlement (checked).
- **Sprint 10 — before the 1.0 release (blocks the Sprint 10 AC).** None of this can be done by me; do it in this order:
  1. ~~**GitHub repository.**~~ **Done 2026-12-18:** public `https://github.com/davidmenendez9901/rafaga` (created with `gh` at the user's request after a full-history gitleaks scan; secret scanning and push protection on). `OWNER` replaced in `tauri.conf.json`, `site/*.html`; `repository` set in `Cargo.toml`. Still to do by the user: protect `main` once CI runs in January. Push only when the user asks.
  2. **Updater signing key** (≈2 min, only on your Mac): `cd apps/desktop && pnpm tauri signer generate -w ~/.tauri/rafaga.key` with a strong password. Back up `~/.tauri/rafaga.key` and the password in your password manager: if they are lost, installed copies can never be updated again. Send me only the **public** key (the `.pub` file content); I put it in `tauri.conf.json` → `plugins.updater.pubkey`. Never commit or paste the private key.
  3. **Release secrets (January, when Actions works):** `TAURI_SIGNING_PRIVATE_KEY` (file content), `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, plus the Sprint 6 Mac certificate/notary secrets. Until then releases are built locally with `./scripts/release-mac.sh` (export `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` and `RELEASE_BASE_URL=https://github.com/<owner>/rafaga/releases/download/v<version>` in your shell only).
  4. **Chrome Web Store:** developer account (one-time US$5), then upload `pnpm --dir extension build` with `STORE=1` (zip of `extension/dist/chrome`), using the texts and permission justifications in `docs/store/chrome-web-store.md` and the privacy URL `https://<site>/privacy/`. Send me the store's extension ID: I add it to the native host's `allowed_origins`.
  5. **Site DNS:** pick the subdomain (suggestion: `rafaga.davidmenendez.dev`). With GitHub Pages: repo Settings → Pages → source "GitHub Actions" (workflow `site.yml`), custom domain = the subdomain, and a DNS `CNAME` record `rafaga` → `<owner>.github.io`. Any other static host works too: publish the `site/` folder as is.
  6. **Full manual pass:** `docs/TEST_PLAN_MAC.md` on a clean Mac or a new macOS user (it includes the AC: install 1.0 with no warnings, then receive 1.0.1 through the updater).
- **Team ID (confirm, 1 word).** Your Apple Development certificate says Team ID `QK8UL8V9R2` (Team IDs are public: they appear in every signed app). I am using it for the Safari App Group `QK8UL8V9R2.app.rafaga`. If your Developer ID certificate ends up under a different team, tell me. The spike left two empty sandbox folders that macOS protects (`~/Library/Containers/app.rafaga.spike.Extension`, `app.rafaga.spikeclient`); harmless, delete them from Finder if you like.
- **Safari: provisioning profiles (blocks the Sprint 11 AC; ≈10 min, after confirming the bundle ID).** The app can only open its socket for the Safari extension if Apple authorizes the App Group through a profile (tested, see `docs/safari.md` "Follow-up finding"). In developer.apple.com → Certificates, IDs & Profiles: (1) Identifiers → App IDs `app.rafaga.desktop` and `app.rafaga.desktop.safari`, capability **App Groups** on both; (2) Profiles → **Developer ID** profile for each App ID (macOS); download them to `~/Library/MobileDevice/Provisioning Profiles/` or tell me where they are. I embed them at build time (never committed: `.gitignore` already covers `*.provisionprofile`). Optionally also "macOS App Development" profiles so local builds work.
- **Sprint 11 manual test (later, after the implementation).** Needs Safari: enable the extension, then the AC in plan.md Sprint 11. Dev builds need Safari → Settings → Advanced → "Show features for web developers", then Develop → "Allow Unsigned Extensions" (resets when Safari quits); notarized builds do not.
- **Bundle identifier.** I used `app.rafaga.desktop`. Before Sprint 6 signing, confirm it or give the one you want (it should be a reverse domain you control, e.g. `com.<you>.rafaga`). Changing it later moves the app's data folder.
- **Sprint 6 signing (blocks the Sprint 6 AC).** Your keychain only has an "Apple Development" certificate; distribution outside the App Store needs **Developer ID Application**. Steps (≈10 min):
  1. Xcode → Settings → Accounts → your team → Manage Certificates → **+** → "Developer ID Application" (or developer.apple.com → Certificates). It lands in your login keychain.
  2. Notarization credentials, stored only in your keychain: create an app-specific password at appleid.apple.com, then run `xcrun notarytool store-credentials rafaga-notary --apple-id <your Apple ID> --team-id <TEAMID>` and paste the password when asked. (Or an App Store Connect API key — needed anyway for CI in January.)
  3. Tell me "listo": I run `./scripts/release-mac.sh`, then you test the `.dmg` on another Mac/user account (AC: installs and opens with no Gatekeeper warning).
  4. In January, for CI: add repository secrets `MACOS_CERT_P12_BASE64`, `MACOS_CERT_PASSWORD`, `NOTARY_KEY_P8_BASE64`, `NOTARY_KEY_ID`, `NOTARY_ISSUER` (see `.github/workflows/release.yml`). Never commit the .p12 or .p8.
- **Telegram: MTProxy decision (blocks Sprint 14 code on grammers; 1 word).** grammers 0.12 supports SOCKS5 proxies but not MTProxy. Options: (1) **SOCKS5 only for now, keep grammers (my recommendation)**, with MTProxy added later as our own transport; (2) evaluate TDLib now (has MTProxy and CDN, but is a large C++ library, harder to build for Android, and downloads on its own outside our queue and limits). Details in `docs/telegram.md`.
- **Telegram account for the spike and the Sprint 14 AC.** (a) Create your own `api_id`/`api_hash` at my.telegram.org → API development tools (app name "Ráfaga"), and put them only in the git-ignored `.env` at the repo root as `TELEGRAM_API_ID=…` and `TELEGRAM_API_HASH=…`. Don't paste them in chat or commit them. (b) Later, one login on your Mac (code or QR) when I ask; the session stays in your Keychain. (c) A public channel with a ~1 GB file, and a channel with "Restrict saving content" turned on, for the tests.
- **Android tools for Sprint 18 (1 word: "sí").** To build the Rust core for Android and generate the Dart bridge I need to install on this Mac: `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android` (Rust's Android targets, ~300 MB), `cargo install flutter_rust_bridge_codegen --version 2.13.0` and `cargo install cargo-ndk` (both open source, MIT/Apache). Flutter, the Android SDK and the NDK are already installed. Until then the app runs with an in-memory list that transfers nothing.
- **Sprint 18 AC (later):** an Android phone with USB debugging (Settings → About phone → tap "Build number" 7 times → Developer options → USB debugging), plugged into this Mac, to test real downloads end to end.
- **Windows compile coverage (optional, 1 word).** The desktop app's Windows code has never been compiled (see "What type-checked covers"). Options: (a) wait for CI in January; (b) let me install a cross toolchain on this Mac (`cargo install cargo-xwin`, which downloads the Microsoft CRT/SDK headers under their license, ~1 GB) to compile it here; (c) a Windows machine or VM. Without a choice I keep (a).
- **Sprint 13 manual test** (`docs/TEST_PLAN_MAC.md` §4d, after §4c): sharing until a 10 % ratio, quit and reopen while sharing (Sent continues), quit mid-download (progress does not drop to 0), Stop sharing holds after a restart, a moved file is not shared or recreated, sharing turned off, the word "torrent" everywhere.
- **Sprint 13 release 1.2 through the updater** (blocks the Sprint 13 AC): needs the Sprint 10 items (repo, updater key, Developer ID) and an installed 1.1; then I bump the version and run `./scripts/release-mac.sh`, and you check that 1.1 offers 1.2 and torrents keep their state.
- **Sprint 12 manual test** (`docs/TEST_PLAN_MAC.md` §4c): Ubuntu torrent via magnet in Chrome and Safari, `.torrent` via Open With, file selection, pause/resume/quit, shared limit with HTTP, cold start from a magnet link, delete with files, SHA256 of the ISO.

## Standing decisions

- 2026-12-18 — Delivery order: macOS first (Stage A, Sprints 1–13), then Stage B (see plan.md §1, §6a).
- 2026-12-18 — License: **GPL-3.0** (`GPL-3.0-or-later`).
- 2026-12-18 — Apple Developer Program account: confirmed available.
- 2026-12-18 — Default connections per download: **16** (user's request; was 8). Still adjustable 1–16 in Settings, CLI `-n` and the mobile app; saved settings keep their value (8c9685b).
- 2026-12-18 — GitHub Actions is unavailable until January 2027. Workflows are written but cannot run; CI-based ACs are verified locally (macOS) and marked "pending CI" below until the first real run.
- Security: nothing secret is committed. `.gitignore` covers `.env*` (except `.env.example`), keys, certificates, provisioning profiles; a gitleaks pre-commit hook blocks secrets. Never push without the user's explicit request.

## Pending CI verification

**2026-12-18: GitHub Actions runs** (repo public). First real runs: Windows builds (default + all features) pass, so the desktop `cfg(windows)` code now compiles; fmt + clippy, cargo-deny, gitleaks, pnpm and the netfault job (Sprint 4 AC) pass. Fixed from CI: macOS-only dead code on Linux/Windows, `rafaga-mobile` fd module Unix-only, two racy tests (queue order, Telegram resume with 16 connections), tray icon size per platform.
**Open, real (not a flaky test):** `rafaga-torrent/tests/runner.rs::http_gets_a_share_when_a_torrent_already_uses_the_limit` fails on macOS CI (HTTP 10.77 s vs torrent 10.0 s). Locally it passes with a thin margin: HTTP's 1 MiB takes ~7.4 s at a 512 KiB/s global limit, so it gets ~140 KiB/s instead of the intended half (256 KiB/s). Same with 8 connections, so it predates the 16-connection default. Likely cause: torrent bytes charged to the global bucket plus librqbit's fresh 1 s burst on every limit change keep the bucket in debt when HTTP starts. Next: measure the bucket debt when HTTP joins and fix the coordinator, not the test.

(ACs verified locally that still need a real GitHub Actions run.)

- Sprint 10: `release.yml` (signed + notarized `.dmg`, updater `.app.tar.gz` + `.sig`, `latest.json`, `SHA256SUMS`, draft release) and `site.yml` (Pages) have never run.

- Sprint 5 AC: "Windows compiles in CI" (desktop crate now in the workspace; Linux CI also needs the new apt step).
- Sprint 4 AC: CI job `netfault` (Toxiproxy + `tc netem`) has never run; verify in January.
- Sprint 3 1 GB AC test is `#[ignore]` (writes 1 GB). Decide in January whether CI runs it (e.g. nightly on macOS) or keeps it manual.
- Windows build: since Sprint 2 the local cross-check is impossible (SQLite and aws-lc are C code that cannot be cross-built for MSVC from macOS). Only the CI `windows-build` job can verify it.
- Sprint 1 AC: run `.github/workflows/ci.yml` for real (macOS + Linux tests, Windows build, cargo-deny, gitleaks, pnpm). Locally `./scripts/check.sh` passes and `cargo check --target x86_64-pc-windows-msvc` passes; workflows validated with actionlint.

## Sprint history

(Newest first. For each sprint: tasks done, AC result, deviations from plan, follow-ups.)

### Sprint 13 — Torrent polish, 1.2 (implemented 2026-12-18; AC waits on the user: manual §4d and the 1.2 updater release)

- Seeding (de3e3fb): migration 8 (`torrents.uploaded`, `seeded_secs`, `seed_done`), `Event::Seeding {uploaded, speed, peers, active}`, `SeedReporter` in `TorrentRun` (saves the state, emits the event). When a torrent completes the run returns `Completed` (frees the queue slot) and, unless the policy is reached, a seeder task keeps it shared: every `seed_tick` (5 s) it adds sent bytes to the data saver and the state, and stops at the ratio, the time, a data cap (not done: seeds again at the next launch), the user's "Stop sharing" or the policy being turned off. `SeedPolicy {enabled, ratio, time}` (default on, ratio 1.0, 2 h); desktop Settings → Torrents (ratio in %, minutes). `DownloadView.uploaded/seeding`; list shows "Sharing"; Inspector shows Sent, Ratio, upload speed and peers and a **Stop sharing** button. App exit stops seeders without recording anything.
- Restarts: `resume_seeding` at launch for `torrents_to_seed()` (completed, not done): skips when a cap is over; if any selected file is missing or resized it records done without adding the torrent (never recreates files); otherwise adds it paused, re-checks, and unpauses only if complete. The seeder is registered before the re-check, so "Stop sharing" meanwhile holds (e6388ae, after an advisor review). Downloads resume after a restart over the same DB (pieces re-checked); progress is not reported while librqbit re-checks, so it does not drop to 0.
- Wording: "Torrent file" in `Info.plist`, the open-file filter and the magnet error; the UTI identifier `org.bittorrent.torrent` stays (system ID, not shown). Privacy policy (en/es + site) covers seeding and the stored sharing totals.
- Tests: `crates/rafaga-torrent/tests/seeding.rs` (offline; a second local session downloads from Ráfaga): seeds until ratio 1.0 (data saver counts both directions), time limit, seeding off, user stop, resume after restart up to the ratio, download continues after restart without dropping to 0, deleted file not recreated, stop during the launch check. Shared helpers moved to `tests/common`. Unit tests for `SeedPolicy::reached` and the DB state. Notification center gets an in-app "Stopped sharing" notice (plan §6b: off for system notifications).
- **Deviation:** the ratio counts only what is sent after completion (uploads while downloading go to the data saver but not to the ratio). A torrent stopped by a data cap seeds again only at the next launch (not when the cap resets mid-session). Every launch re-checks each completed torrent still sharing (cost: reading its files once). Turning sharing off ends running seeders for good (they are marked done).
- **Pending:** release 1.2 via the updater (needs the Sprint 10 user items).

### Sprint 12 — Torrents (implemented 2026-12-18; AC waits for the manual test §4c)

- Spike (2633d09): librqbit 9.1 with `default-features = false, features = ["rust-tls"]`; offline test `crates/rafaga-torrent/tests/spike.rs` (seed + download 2 of 3 files at 1 MiB/s over localhost, compares bytes). Findings: file listing via `list_only`; shared-piece data of unselected files lands in full-size sparse files; librqbit limits are live-changeable token buckets with ~1 s burst; no per-read hook (sync storage), so the shared limit is a coordinator (charge debt + split budget). RUSTSEC-2026-0293 ignored in `deny.toml` (unreachable, reason recorded).
- Core seam (dd3216a): migration 7 (`downloads.kind`, `torrents` table: info hash, metainfo bytes, magnet, selected files; cascade delete). `rafaga_core::torrent::TorrentRunner` (`run` until complete/paused, `remove`); `Engine::run` dispatches by kind, so torrents share queue slots, statuses, events, data-cap stop and pause with HTTP; progress lives in the download's single segment. `Engine/Manager::add_torrent` (same info hash → existing download). No runner → `Failed` "does not include torrent support". Restart/new link refused for torrents. 6 tests with a fake runner (`tests/torrent_dispatch.rs`).
- Runner (7a24bae): `rafaga_torrent::LibrqbitRunner` — session created on first use (DHT table in `<data>/dht.json`, UPnP off, LSD off, librqbit persistence/fastresume off: our DB keeps metainfo + selection, resume re-checks pieces with `overwrite`); magnets: metadata via `list_only` (cancellable), stored with the real root path and selected size; progress = sum of `file_progress` of selected files (piece counts overshoot into unselected files); data saver gets fetched+uploaded deltas; remove loads an unknown torrent paused so librqbit deletes exactly its files. `parse_torrent`, `parse_magnet`, `inspect_magnet`. Offline tests (`tests/runner.rs`): selected files of a .torrent, magnet metadata from a peer, pause/resume/remove after restart; 3 extra runs stable.
- Coordinator (1b6a44e): `RateLimiter::consumed()` counts every reserved byte; torrents charge received bytes to the global bucket (debt slows HTTP); a session task sets librqbit's session download limit each second to `leftover_budget(global, others)` = global − measured non-torrent rate, ≥ ¼ global, only on >20 % changes (librqbit builds a new limiter with a fresh 1 s burst on every set; found by test) and synchronously before the first torrent starts (race found by test: a localhost peer delivered 4 MB before the task's first tick). Changed own limit → torrent re-added (librqbit fixes it at add). Stored magnets keep their trackers. Tests: shared limit with a parallel HTTP download (torrent 3.2 s vs 1.0 s unlimited), own limit lifted mid-run; 4 runs stable.
- Desktop (eeaff3f): default feature `torrent` installs `LibrqbitRunner` (`<app data>/torrent`, nothing touches the network before the first torrent); `magnet:` URL scheme and `.torrent` document type (rank Alternate, `org.bittorrent.torrent` imported UTI) in `Info.plist`; magnets from the extension's context menu, paste, drop and the Add dialog, `.torrent` via Open With/Dock and an "Open .torrent file…" button → torrent dialog (file list with sizes and select all/none, folder, start now; a magnet can be added before its list arrives). Commands `torrent_support`, `inspect_torrent` (magnet: 90 s timeout, metadata cached by info hash for the add), `add_torrent`, `take_pending_torrents`. Torrents sidebar filter. Runner shut down on exit.
- Privacy (1399b33): PRIVACY.md en/es + site: torrent data stored, IP visible to peers/trackers/DHT, pieces shared while active, no UPnP/LSD; the dialog states it every time (instead of a one-time notice). TEST_PLAN_MAC §4c.
- Review fixes (c835a08, after an advisor review): HTTP started after a torrent was starved (bucket debt kept HTTP's measured rate ~0) → torrents get half the global limit while others are active (`leftover_budget(global, others_active)`), torrent-first test; cold-start magnets queued (`torrents::offer` + `take_pending_torrents`, UI drains on mount); `Completed` carries the metadata root; extension sends only the link for magnets (no cookies/UA/referer); multi-file torrent named `..` → folder named after the info hash, traversal rejected by librqbit's validate (tested); Inspector hides Restart/New link for torrents, shows peers; data saver upper bound test.
- **Deviation:** the plan's one-time torrent notice is a line shown in every torrent dialog. Window drops of `.torrent` files are not supported (webview drag-drop is off; Dock/Open With work).
- **Deviation:** while HTTP and torrents run together the torrent gets a fixed half of the global limit, so part of it can go unused when the HTTP server is slow. HTTP started after a torrent first pays the debt of librqbit's initial 1 s burst (test: 1 MiB at 0.5 MiB/s global took 7.4 s, before the torrent finished).
- **Deviation:** (until Sprint 13) a finished torrent was paused. A magnet's stored metainfo is rebuilt from the info dict (same info hash, no trackers list); trackers come from the magnet only on first resolution.
- **Deviation:** shared rate limiting is approximate (global limit + librqbit's 1 s burst) instead of per-read enforcement; data saver also counts torrent uploads.

### Sprint 11 — Safari extension (implemented 2026-12-18; AC waits for provisioning profiles and the manual Safari test)

- Spike results in `docs/safari.md`. Evidence: Safari's converter on our manifest warns only about `downloads` (unsupported in Safari 27.3); Apple forums: no HttpOnly cookies; Developer ID distribution supported from Safari 18.4. Experiment with two signed Swift binaries (no provisioning profile): sandboxed client → socket in the App Group container works; → socket in Application Support is denied ("Operation not permitted").
- Group socket (bd77357): signed release builds also listen on `~/Library/Group Containers/QK8UL8V9R2.app.rafaga/rafaga.sock` (dev builds skip it: an unsigned app touching a group container would make macOS ask). Launched from Finder the app gets EPERM without a provisioning profile; from a terminal it works (the terminal is the responsible process). Sandbox file exceptions do not allow the extension to reach the Application Support socket (tested), so profiles are required.
- Extension (0133e7c): `dist/safari` (no `downloads`, no Chrome keys, `strict_min_version` 18.4, converter shows no warnings); runtime detection hides capture settings and explains the context menus; a refused link opens in a tab so Safari downloads it.
- `apps/safari` (d226464): Xcode 27 `project.xcproj` (text format; CI needs Xcode 27), extension target only, `app.rafaga.desktop.safari`, warnings as errors; `Bridge.swift` forwards JSON lines to the group socket and launches the app (`NSWorkspace`) like `rafaga-host`. `release-mac.sh` builds it unsigned, checks the resource list against `dist/safari`, embeds it in `Contents/PlugIns`, adds `APP_PROFILE`/`SAFARI_PROFILE` when given, signs inside-out. Signed build verified (`codesign --verify --deep --strict`).
- Core (4002aac): probe records `Content-Type`; `add` refuses HTML where the name says a file (`Error::WebPageInsteadOfFile`), so the browser keeps logged-in downloads Ráfaga cannot do (Safari HttpOnly cookies). Unit + integration test.
- Onboarding (67f609b): one-time sheet + Settings "Set up…" when the appex is embedded; button calls `SFSafariApplication.showPreferencesForExtension` (`objc2-safari-services`, second `unsafe` block, documented). `docs/TEST_PLAN_MAC.md` §4b.
- **Deviation (plan adjusted):** no automatic interception in Safari, and logged-in downloads only work when the session cookies are not HttpOnly; otherwise a clear "download it in Safari" error. Sprint 11 AC rewritten accordingly in plan.md.

### Sprint 10 — Mac release (implemented 2026-12-18; AC waits for the user, see "Waiting on the user")

- Updater (b1d3bdc): `tauri-plugin-updater` behind desktop feature `self-update` (default on, also enables `rafaga-core/self-update`); check 20 s after launch then every 24 h when "Check for updates automatically" is on; §6b notification + banner "Install and restart" (pauses downloads via `manager.shutdown`, installs, restarts); Settings → Check now. Refuses to check while `plugins.updater.pubkey` is empty. `release-mac.sh` builds `Rafaga_<v>_aarch64.app.tar.gz` + `.sig` + `latest.json` when `TAURI_SIGNING_PRIVATE_KEY` is set (tested with a throwaway key, deleted), then `SHA256SUMS`; `release.yml` uploads them to a draft release with `CHANGELOG.md` notes.
- Data-cap fix (e074284): the run's stop token is now a child of the cap token (cancelled synchronously inside `Usage::add`) and read loops `select!` with `biased;`, so stopped readers take no further chunk. The flaky `queue_stops_at_the_data_cap` (3.1 MB overshoot under full-suite load) passed 16 parallel + 3 full-suite runs.
- **Process slip:** b1d3bdc was committed although `check.sh` had failed (the `&&` chain was after `tail`). Fixed by e074284; from now on the commit is chained directly on `./scripts/check.sh > log &&`.
- Privacy (a401c09): `docs/PRIVACY.md` (en/es), verified against the code (cookies erased on completion, data dir, 7 days of logs, update check is the only other connection, extension prefs in `chrome.storage.sync`). Logs now record only scheme/host/path of download URLs (query strings and user:password dropped; tested).
- Site (70d4c58): `site/` plain HTML/CSS (en, `es/`), strict CSP, no third-party requests; `site/privacy/` generated from `docs/PRIVACY.md` by `scripts/build-privacy.mjs` (`check.sh` fails when stale); `.github/workflows/site.yml` deploys to GitHub Pages. Links contain `OWNER` placeholders until the repo exists.
- `docs/TEST_PLAN_MAC.md`: full manual pass of Stage A (install, downloads, desktop integration, extension, queue, schedules/limits/data saver, updates, privacy, site).
- **Deviation:** "Protected main branch" and "publish on the Chrome Web Store" are user actions (no repo, no store account yet); listed under "Waiting on the user".
- Pending CI: release workflow with updater assets, `site.yml`.

### Sprint 9 — Schedules, speed limits and data saver (done 2026-12-18)

- Speed limits (a46c615, 46d3058): `ratelimit::RateLimiter` token bucket (burst 250 ms, min 16 KiB, debt-based fair queueing), `Limits {global, own, usage}`; readers wait after every received chunk (the last one too — otherwise each connection's final chunk escaped the limit). Per-download limit stored (migration 5) and changeable while running. `single`/`multi` take a `RunCtx` (clippy arg count). UI: global KiB/s in Settings, per-download field in the inspector.
- Schedules (c91797a): pure `schedule::due(entries, last, now)` on minute-of-week; catches up after sleep but never replays more than one day; `Manager::apply_schedule` (Start = queue every paused download, Pause = pause all). Desktop 15 s ticker (nothing fires for the launch minute); editor in Settings (action, time, weekdays). Ráfaga must be running (menu bar is enough).
- Desktop data saver (544c650): settings (caps in MiB, "ask before downloads over N MB", one-at-a-time on slow links), usage shown in Settings, Add dialog probes the link and warns when it is large or bigger than what is left of the cap (frontend test), `SlowDetector` with hysteresis (< 64 KiB/s for 10 s → `Manager::set_low_bandwidth(true)`, > 128 KiB/s for 10 s → off; tested), "data cap reached" notification + notice, scheduler tick calls `pump()` so cap-held downloads resume after midnight/new month.
- Data saver core (d3b10ed): `datasaver::Usage` counts bytes per local day (migration 6, `jiff` date, injectable clock for tests), flushes every 1 MiB and at run end; caps cancel a shared stop token, so every running transfer stops at once and goes back to `Queued` with error "data cap reached"; `pump` starts nothing while over the cap; `DataCapReached` emitted once per crossing. Overshoot is bounded by one read chunk per connection (localhost chunks are large; measured < 4 MiB with 8 connections).

### Sprint 8 — Queue control (implemented 2026-12-18; AC waits for the manual "sleep on finish" check)

- AC automated in `crates/rafaga-core/tests/queue.rs`: max 2 of 6 in priority order with a reorder taking effect immediately; files land in category folders; `QueueFinished` sent once per batch and never after a user pause.
- Categories (c331cca): `Category` (video, music, programs, documents, archives) by extension; `AddOptions.category_dirs` routes new downloads. Desktop setting "Sort downloads into folders by type" (default on, `<download dir>/<Type>` or a custom folder per type); not applied when the user picks another folder in the Add dialog. Extension downloads are sorted too.
- On queue finish (fad56d2): §6b "Queue finished" notification (Open folder action) + in-app notice with counts. Setting nothing/sleep/shut down, one-shot, after a cancelable 60 s countdown dialog. **Deviation:** sleep uses `pmset sleepnow` (needs no permission) instead of AppleEvents; shut down uses AppleEvents to System Events (`NSAppleEventsUsageDescription` + `com.apple.security.automation.apple-events` entitlement); error -1743/-1744 shows "not allowed" with a button to Privacy & Security → Automation.

- Queue (50b0930): `queue::pick` is a pure, protocol-agnostic policy over `Candidate {id, priority, position}` (§2a) — highest priority, then user order, up to `max_concurrent` (0 = no limit). `Manager::start` now means "queue it" (`Queued`); `pump()` runs after every start/finish/limit/priority/reorder change. `pause_all` dequeues waiting items before pausing running ones (so freed slots do not start them); `shutdown` sets a closing flag so nothing new starts. Running-task map uses a generation counter so a stale task end cannot remove a restarted task. Migration 4: `priority`, `position` (list ordered by position). `add(start=false)` leaves the download `Paused`.
- Desktop: setting "Downloads at the same time" (default 3, 1–10), priority select in the inspector, drag-to-reorder rows (custom drag type so the window's link drop ignores it), Pause button also dequeues queued items.
- **Deviation:** on startup `Queued` rows are reset to `Paused` like `Downloading` ones (nothing starts without the user or, from Sprint 9, a schedule).
- Note: drag-to-reorder sends the order of the *shown* rows; hidden (filtered) ones move after them.

### Sprint 7 — Chrome extension + Native Messaging (implemented 2026-12-18; AC waits for the user's manual Chrome test)

- Extension (`extension/`, TypeScript + Vite, pnpm workspace): MV3 service worker intercepts in `downloads.onDeterminingFilename` using rules in `src/rules.ts` (enabled, min size 1 MB default — unknown size is captured, file types, site allow/deny lists incl. subdomains); sends `add` with cookies from `chrome.cookies.getAll` (includes HttpOnly), referer (only http/https) and UA; cancels and erases Chrome's copy **only after** Ráfaga answers ok, otherwise the browser keeps it (fallback). Fallback re-downloads from the context menu are tracked in a bypass set so they are not captured again. Context menus: "Download with Ráfaga" (link/video/audio/image) and "Download all links" (collects anchors with `scripting.executeScript`, opens `links.html` with text/type filter and selection). Popup: status via `ping` (connected / not running → "Open Ráfaga" / not installed), enable toggle. Options page. `_locales` en/es. `scripts/manifest.mjs` writes `dist/chrome` and `dist/edge` (same code); `STORE=1` drops the dev `key`. 11 vitest tests (rules + native classification).
- Desktop: IPC `add` emits `rafaga://captured`; the notification center shows "Browser extension sent a download" (in-app only, §6b).
- Store listing draft with permission justifications: `docs/store/chrome-web-store.md`.
- Gitleaks: `.gitleaks.toml` allowlists the DER prefix shared by RSA public keys (the manifest `key`); private keys still fail.

- `rafaga-host`: Native Messaging framing (u32 native-endian length + JSON; 1 MiB in/out cap), forwards `rafaga-ipc` requests over the socket; actions (`add`, `show`) start the app with `open -g -b app.rafaga.desktop` and wait ≤ 10 s, `ping` never starts it; replies `error: "appNotRunning: …"` so the extension can fall back. Refuses callers not in `rafaga_ipc::ALLOWED_EXTENSION_ORIGINS` (exit 2). Tests: unit + real binary against a fake socket.
- Extension ID: dev key pair generated; only the public key is kept (goes in `extension/manifest.json` `key`), private key deleted — not needed for unpacked loading; the Web Store assigns the store ID (add it to the allowed origins in Sprint 10).
- Bundling: Tauri `externalBin` sidecar `binaries/rafaga-host` (gitignored); `pnpm build:host` builds it (hooked into beforeDev/BuildCommand); `build.rs` writes an empty placeholder so cargo/clippy/CI work; `release-mac.sh` refuses an empty host. App registers/repairs manifests for installed Chrome/Beta/Canary/Chromium/Edge/Brave on each launch. Verified: built app wrote `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/app.rafaga.host.json` and a framed ping through the bundled host returned `{"ok":true,"version":"0.1.0"}`.
- Note: that manifest currently points into `target/release/...`; it is repaired automatically whenever the app is launched from elsewhere.

### Sprint 6 — macOS integration and signed builds (implemented 2026-12-18; AC waits for the Developer ID certificate)

- Menu bar icon (template PNGs `icons/tray.png`, `tray-error.png` from SVG in the scratchpad), menu Show / Pause all / Resume all / Quit in es/en (follows the app language, `sys-locale` for "system"). Dock badge = number of failed downloads. Closing the window hides it; Dock click shows it again; Quit saves progress.
- Notifications: `NotifyPrefs` in settings (serde defaults keep old JSON loadable): per §6b row, network (off by default), only in background, group completions (4 s window → one summary), quiet hours (HH:MM, wraps midnight). Action buttons via tauri-plugin-notification action types (desktop supports them; macOS shows 2+ actions in an "Options" menu). A click emits `rafaga://focus` so the UI selects the download (and opens "paste new link" when asked). The in-app center shows the same actions.
- Core: `Engine::restart` / `Manager::restart` (re-probe, reset progress, delete partial file) for "file changed on server"; test `restart_after_file_changed_on_server`.
- Deviation: chrono rejected by cargo-deny (RUSTSEC-2026-0543 unmaintained) → `jiff` 1.x.
- Open at login: `SMAppService.mainAppService` via `objc2-service-management` in `login_item.rs` — the only `unsafe` in the workspace (`#![allow(unsafe_code)]` on that module, SAFETY comments). Standing decision: unsafe is allowed only for OS bindings that have no safe wrapper, isolated in one module each.
- Clipboard: read in Rust (`tauri-plugin-clipboard-manager`, no JS permission) on window focus; only text that is exactly one http(s) link; offered once per session; setting "Offer links I copy". Add dialog prefills from it.
- Drag and drop: window `dragDropEnabled: false` so HTML5 drops get `text/uri-list` (revisit for `.torrent` files in Sprint 12). Dock: `Info.plist` declares `public.url` and `com.apple.web-internet-location` (rank Alternate); `RunEvent::Opened` → http(s) links or `.webloc` (XML/binary plist) → Add dialog (several links are added directly).
- IPC: crate `rafaga-ipc` (JSON lines, `v`=1, ping/show/add, 256 KiB limit, blocking client for rafaga-host). App listens on `~/Library/Application Support/app.rafaga.desktop/rafaga.sock` (0600; stale socket removed; removed on exit). Verified with `nc -U` against the built app. Follow-up: move into the App Group container (needs Team ID) in the Sprint 11 Safari spike; Windows named pipe in Sprint 17.
- Release: `scripts/release-mac.sh` (build with `APPLE_SIGNING_IDENTITY` → Tauri signs with hardened runtime; verify; notarize zip of the app → staple; dmg via `hdiutil` with /Applications link; sign, notarize, staple dmg; `stapler validate` + `spctl`). Notary creds: keychain profile `rafaga-notary` locally, API key env in CI. Dry run with the Apple Development identity and `SKIP_NOTARIZE=1` passes. `.github/workflows/release.yml` (v* tags / manual; throwaway keychain; secrets only) passes actionlint. Notes: `hdiutil create` prints a deprecation warning (switch to `diskutil image create` later); no custom entitlements needed so far (not sandboxed).
- Sprint 6 AC pending: user certificate + notarization (local), then CI in January.
- Manual check for the user (add to the Sprint 5 walk-through): native notification buttons and quiet hours; Settings → "Open Ráfaga at login" (from the built `.app`; it may show "Allow in System Settings"); copy a link then focus the window → banner; drag a link from Chrome/Safari onto the window and onto the Dock icon.

### Sprint 5 — Tauri shell and core UI (done 2026-12-18 except manual UI check; Windows build pending CI)

- Core: `Event` enum (serde, `type` tag, camelCase) with `FailureKind` mapping errors to §6b rows; engine broadcasts events (1024-slot channel; progress is periodic so lag is harmless). `WaitingForNetwork`/`NetworkRestored` come from connection errors (single: retry loop; multi: tick with errors and no bytes).
- `Manager`: background tasks per download, `pause` waits for saved progress, `resume_all`/`pause_all`/`shutdown`, `DownloadView` with segment map for the inspector; resets stale `downloading` rows to `paused` (Sprint 2 follow-up done).
- Desktop app `apps/desktop` (Tauri 2.13, React 19, Vite 8, TypeScript 7.0, i18next): commands list/add/start/pause/remove/refresh_url/pause_all/resume_all/open_file/show_in_folder/get_settings/set_settings; events forwarded on `rafaga://event`; data in `~/Library/Application Support/app.rafaga.desktop/` (separate from the CLI's DB). Single instance plugin. Open/reveal done in Rust (no opener scopes given to the webview).
- UI: tokens in `src/tokens.css` (light/dark/system), sidebar (All/Active/Completed/Failed), list with progress/speed/ETA, inspector with segment map and actions, notification center (history in localStorage, max 200), settings dialog, es/en. Vitest for formatters.
- Platform: `keepawake` idle-sleep assertion while any download is `downloading` (test checks `pmset -g assertions`); `com.apple.quarantine` = `0081;<hex time>;Ráfaga;` on completion (xattr test); native notifications for completed + failure kinds (toggle in settings). Per-event settings, quiet hours and action buttons are Sprint 6.
- Engine: `Engine::set_connections` changes the limit for downloads started afterwards.
- Verified: `./scripts/check.sh` passes; release `.app` builds (12.7 MiB) and launches with a clean log. Visual check impossible here (screen locked) → manual test for the user.
- CI: Linux jobs install WebKitGTK and friends for Tauri (untested until January).
- Supply chain: pnpm's minimumReleaseAge rejected packages published < 1 day ago; instead of adding exclusions I pinned TypeScript 7.0.2 and lucide-react 1.92.0.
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
