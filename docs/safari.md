# Safari extension: spike results (Sprint 11)

*Spike: 2026-12-18. Tested on macOS 27.3, Safari 27.3, Xcode 27.3.*

## Summary

| Question | Answer | How we know |
| --- | --- | --- |
| `downloads` API (interception) | **Not supported.** No automatic capture in Safari. | `safari-web-extension-converter` on `extension/dist/chrome` warns: "keys … not supported by your current version of Safari: downloads". Apple forum threads and other extension authors report the same. |
| `cookies` API, HttpOnly cookies | **Available, but HttpOnly cookies are not returned.** Session cookies are often HttpOnly, so many logged-in downloads cannot be handed over. | Apple engineer on the developer forums: "does not support getting or setting HTTPOnly/network-only cookies". Reports of `cookies.getAll()` returning `[]` in Safari 18 unless the extension's inspector is open (to be checked on 27 in the manual test). |
| `contextMenus`, `scripting`, `activeTab`, `storage`, `nativeMessaging` | Supported (no converter warning). | Converter output. |
| Build the `.appex` and embed it in the Tauri app | Works: the converter generates an Xcode project; `xcodebuild` builds a sandboxed `.appex`. Its bundle ID must start with the containing app's (`app.rafaga.desktop.safari`). | Built locally (signed with the Apple Development identity). |
| Developer ID + notarized app outside the Mac App Store | Supported **since Safari 18.4**: users enable it in Safari → Settings → Extensions with no "Allow unsigned extensions". Older Safari needs the developer setting. Safari 18.4+ runs on macOS 13+, our minimum. | Apple documentation "Distributing your Safari web extension" and forum threads 782005 / 675233. To confirm with the first notarized build. |
| Sandboxed `.appex` → app IPC | The current socket in `~/Library/Application Support/app.rafaga.desktop/` is **denied** ("Operation not permitted"). A socket in the **App Group container** `~/Library/Group Containers/QK8UL8V9R2.app.rafaga/` **works**, with no prompt. | Experiment: a sandboxed client and a non-sandboxed server, both with `com.apple.security.application-groups = [QK8UL8V9R2.app.rafaga]`, signed without a provisioning profile. The client connected, sent and received through the group socket; the same client was refused on the Application Support socket. |

## Follow-up finding (same day): the app needs a provisioning profile

With the real app signed (Apple Development identity, hardened runtime,
`com.apple.security.application-groups = [QK8UL8V9R2.app.rafaga]`, no
provisioning profile):

- launched from a terminal, it binds `<group container>/rafaga.sock` and a
  sandboxed client talks to it (the terminal is the "responsible" process);
- launched normally (Finder, `open`), `bind` fails with "Operation not
  permitted": macOS does not trust the App Group claim on its own. The spike's
  server only worked because it, too, ran from a terminal.
- Sandbox exceptions do not help the other way round: a sandboxed client with
  `temporary-exception.files.home-relative-path` / `absolute-path` (with or
  without `network.client`) is still refused on the Application Support
  socket. The group container is the only socket location the extension can
  reach.

So the app and the `.appex` need **Developer ID provisioning profiles** with
the App Groups capability (Apple adds `TEAMID.*` groups to Mac profiles),
embedded as `Contents/embedded.provisionprofile`. Creating them registers the
bundle IDs in the developer account, so it waits for the user (and for the
bundle ID confirmation). Until then the group socket fails with a logged
warning and everything else works as before.

## Design for Sprint 11

- **Message path:** `extension (Safari)` → `browser.runtime.sendNativeMessage` →
  `SafariWebExtensionHandler` (Swift, in the `.appex`) → Unix socket in the App
  Group container → desktop app. The handler is as thin as `rafaga-host`: the
  extension already sends IPC `Request` JSON, so the handler writes it as one
  line, reads one line back, and returns it. If the app is not running it
  launches it (`NSWorkspace.openApplication` with bundle ID
  `app.rafaga.desktop`) and retries for a few seconds, as `rafaga-host` does.
- **The app listens on two sockets:** the existing one (CLI, `rafaga-host`) and
  `<group container>/rafaga.sock` for Safari. Moving everything to the group
  container would make the non-sandboxed `rafaga-host` and CLI touch another
  app's group container, which can trigger macOS's "would like to access data
  from other apps" prompt.
- **App Group:** `QK8UL8V9R2.app.rafaga` (Team ID prefix; required for
  Developer ID apps on macOS 15+, no provisioning profile needed). Added to
  the app's `Entitlements.plist` and to the `.appex` entitlements (with
  `app-sandbox`; the Unix socket needs no `network.client`, as the
  experiment showed). The path is
  `~/Library/Group Containers/QK8UL8V9R2.app.rafaga/rafaga.sock`; Unix socket
  paths are limited to 104 bytes, so the app checks the length and logs a
  clear error for very long home paths.
- **Shared sources:** the Safari build reuses `extension/src`. A build target
  `safari` (Vite env) drops the `downloads` permission and the interception
  code, keeps the context menu "Download with Ráfaga", "Download all links
  with Ráfaga" and the popup; native messaging uses `sendNativeMessage`
  (one request per call) instead of `connectNative`.
- **Cookies:** send what `cookies.getAll({url})` returns (non-HttpOnly) plus
  referer and user agent. When the server answers with an HTML page where a
  file was expected (typical login redirect), Ráfaga fails the download with
  "This site needs your Safari session. Download it in Safari instead." rather
  than saving a login page.
- **Packaging:** `apps/safari/` holds the Xcode project (extension target
  only; the Tauri app is the container). `scripts/release-mac.sh` builds the
  `.appex`, copies it to `Ráfaga.app/Contents/PlugIns/`, signs the `.appex`
  with its sandbox entitlements, then re-signs the app, then notarizes. CI uses
  the same script on a macOS runner (Xcode is preinstalled).
- **Onboarding:** a sheet in the app, opened from Settings and once after the
  first launch on a Mac with Safari, with a button that calls
  `SFSafariApplication.showPreferencesForExtension` (via the `.appex`'s
  bundle ID) and short steps: Safari → Settings → Extensions → turn on Ráfaga
  → "Allow on every website" (needed to read the links and cookies of a page).

## Adjusted Sprint 11 AC

In Safari 18.4 or later, with the extension enabled from a notarized build:
"Download with Ráfaga" on a link sends it to Ráfaga and the download
completes; "Download all links with Ráfaga" works; a download that needs only
non-HttpOnly cookies completes; one that needs an HttpOnly session fails with
the "download it in Safari" message instead of saving a login page. No
automatic interception (no `downloads` API in Safari).

## Sources

- [Safari web extensions](https://developer.apple.com/documentation/safariservices/safari-web-extensions)
- [Distributing your Safari web extension](https://developer.apple.com/documentation/safariservices/distributing-your-safari-web-extension)
- [browser.downloads API for Safari Web Extensions (forum)](https://developer.apple.com/forums/thread/660046)
- [HttpOnly cookie in browser.cookies API (forum)](https://developer.apple.com/forums/thread/657931)
- [cookies.getAll() empty in Safari 18 (forum)](https://developer.apple.com/forums/thread/766396)
- [Developer ID-signed extension without "Allow unsigned extensions" (forum)](https://developer.apple.com/forums/thread/782005)
- [App group containers on macOS 15 (forum)](https://developer.apple.com/forums/thread/758375)
