# Telegram — Sprint 14 spike

Library under review: **grammers 0.12.0** (`grammers-client`, `-session`, `-mtsender`, `-tl-types`; TL layer 233), from crates.io, source at codeberg.org/Lonami/grammers. Plan B is TDLib (plan.md §8).

Status: **offline part done** (source review, 2026-12-18). The parts that need a real Telegram account are listed at the end and wait on the user.

## License and build

- All grammers crates are `MIT OR Apache-2.0`, edition 2024: compatible with Ráfaga's GPL-3.0-or-later.
- `grammers-session`'s default feature `sqlite-storage` pulls in `libsql` (C code). We do not need it: Ráfaga keeps its own session store (see "Session storage"). `grammers-client` and `grammers-mtsender` already depend on it with `default-features = false`, so libsql is gone once our own dependency also turns them off (checked with `cargo tree -i libsql`).
- `cargo deny check licenses bans advisories` with Ráfaga's `deny.toml`, over grammers with the `proxy` feature (`tokio-socks`, `hickory-resolver`, `url`): **all ok**, only duplicate-version warnings (`syn`, `thiserror`).

## Findings

| Question (plan Sprint 14) | grammers 0.12 | What Ráfaga does |
| --- | --- | --- |
| Parallel part downloads | `download_media` uses 4 workers with 512 KiB parts for files > 10 MiB. It writes straight to a path, though: no progress, no per-block resume and no pause. The sender pool keeps **one connection per DC** (`sender_pool.rs`, `ConnectionInfo { dc_id, … }`), so those workers pipeline requests on a single socket, not separate connections. | We write our own downloader on top of `Client::invoke_in_dc(upload.getFile)`. It uses N workers (several requests in flight on that one socket; whether that reaches the account's speed limit, or whether more sockets are needed, is measured in the real test) over fixed 512 KiB parts (offsets are multiples of the part size, as Telegram requires). Blocks are recorded in the existing segment table, so resume, the queue, limits and the data saver work as they do for HTTP. |
| Other DCs (`FILE_MIGRATE_x`) | `invoke_in_dc` exports and imports the authorization to the file's DC by itself (`auth.exportAuthorization`). | We send requests to the DC in the document's `dc_id`. On `FILE_MIGRATE_x` we retry in DC x. |
| CDN DCs | Not supported: the client always sends `cdn_supported: false` and panics on `CdnRedirect`. | We also send `cdn_supported: false`, which is a valid request: Telegram then serves the file from its main DCs. Possible cost: lower speed for popular files. To measure in the real test. |
| `file_reference` refresh on long downloads | Not handled: `FILE_REFERENCE_EXPIRED` surfaces as an RPC error. | On that error we fetch the message again (`channels.getMessages` / `messages.getMessages`), take the new `file_reference` and retry the same block. The link (chat + message id) is stored with the download, so this also works after a restart. |
| `noforwards` (protected content) | No helper, and grammers builds its own messages with `noforwards: false`. Raw TL is public, though: `Message.raw` (`message.noforwards`), `Channel.raw` / `Group.raw` (`channel.noforwards`, `chat.noforwards`). | A file is protected when the message **or** its chat has `noforwards`. It is checked when the link is resolved and before every (re)start; a protected file is shown as protected and never downloaded (hard rule 1). This is checked in our code, with unit tests on raw TL values. |
| SOCKS5 proxy | Yes, behind the `proxy` feature: `socks5://user:pass@host:port` in the connection parameters. | Settings → Telegram → proxy URL. |
| MTProxy | **Not supported** (only the `socks5` scheme; MTProxy needs Telegram's obfuscated transport and a secret). | **Gap:** see "Decision needed". |
| HTTP proxy | Not supported. | Not planned; SOCKS5 covers it. |
| FLOOD_WAIT | An RPC error carrying the seconds. The default retry policy (`retry_policy.rs`) sleeps by itself only when the wait is at most its threshold, a limited number of times, and also treats I/O errors as a 1 s flood. | Our own policy (hard rule 2): pause only the affected account for the given seconds, notify when the wait is over 60 s (§6b), and keep our own request rate below Telegram's. |
| Login | Phone + code + 2FA password are built in (`Client::request_login_code`, `sign_in`, `check_password` in `client/auth.rs`). There is no QR helper, but `auth.exportLoginToken` / `auth.importLoginToken` are in the TL (`api.tl`). | QR via raw TL calls (the token shown as a `tg://login?token=…` QR code, polled). |
| "Ráfaga" in Telegram → Devices | `device_model`, `system_version` and `app_version` are public connection parameters (default: OS name and the grammers version). | We set them to "Ráfaga" / the macOS version / Ráfaga's version. |
| Logout ends the server session | `sign_out()` sends `auth.logOut`. | Logout sends it, then deletes the local session. |
| Session storage | `Session` is a public trait; `MemorySession` keeps everything in memory. | Ráfaga implements `Session` over an encrypted blob in the macOS Keychain (hard rule 6), so it never touches disk in clear and is excluded from exports. |
| Real throughput, non-Premium | Unknown offline. | Measured in the real test below. |

## Decision needed (user)

**MTProxy.** grammers only speaks SOCKS5. The plan says to open an issue and evaluate TDLib if proxies fall short. Options:

1. **SOCKS5 only for now (recommended):** keep grammers. MTProxy (obfuscated transport with a secret) can be added later as our own transport, or proposed upstream.
2. Evaluate TDLib now. It has everything (MTProxy, CDN, `file_reference`), but it is a large C++ library: harder to build on all three platforms and Android, with heavier binaries. It also does its own downloading, which would bypass our queue and limit model.

Until the user decides, no code is built on grammers APIs (login, session store, downloader). Only library-independent parts move forward: `t.me` link parsing, the protected-content rule on plain data, the per-account FLOOD_WAIT pause, the 512 KiB block plan over the segment table, and a runner seam in core like `TorrentRunner`.

## Needs a real account (waits on the user)

1. An `api_id` / `api_hash` from my.telegram.org (the user's own; put them in the git-ignored `.env` as `RAFAGA_TG_API_ID` / `RAFAGA_TG_API_HASH`, never committed).
2. One login with the user's account on their Mac (phone code or QR). The session stays in their Keychain.
3. Then the remaining spike measurements:
   - real throughput with 1, 4 and 8 workers on a ~1 GB channel file (non-Premium);
   - a `file_reference` expiry on a long download;
   - a protected channel (detected and refused);
   - SOCKS5 through a local proxy;
   - the Sprint 14 AC (1 GB from a channel, resumes after cutting the network).
