# Manual test plan — Ráfaga 1.0 for macOS

Run before every 1.0.x release, on the signed and notarized build (not
`pnpm tauri dev`). Tick each box; write the build, macOS version and any
failure in the record at the end. Automated tests cover the engine; this pass
covers what only a person on a real Mac can see.

**Setup:** a Mac (or a fresh macOS user account) that has never had Ráfaga,
Chrome installed, about 2 GB free, and a link to a large file (≥ 500 MB) on a
server that supports ranges, plus one small file (≤ 5 MB).

## 1. Install (Sprint 6, Sprint 10 AC)

- [ ] Download the `.dmg` from GitHub Releases with Safari or Chrome.
- [ ] `shasum -a 256` of the `.dmg` matches `SHA256SUMS` in the release.
- [ ] Open the `.dmg`, drag Ráfaga to Applications, open it: **no Gatekeeper
      warning** (no "unidentified developer", no "damaged").
- [ ] `spctl -a -vv /Applications/Ráfaga.app` says "accepted, source=Notarized Developer ID".
- [ ] The app opens in light or dark mode following the system, in the
      system language (Spanish or English).

## 2. Downloads (Sprints 2–4)

- [ ] Add the large link: size, speed, ETA and the segment map move; several
      segments run at once.
- [ ] Pause and resume from the row and from the toolbar.
- [ ] Turn Wi-Fi off for 30 s mid-download, then on: it retries by itself and
      completes.
- [ ] Quit Ráfaga mid-download (⌘Q), reopen: the download is Paused, resumes,
      and the file matches the source (`shasum` or the site's checksum).
- [ ] Add a link to a file that already exists in the folder: the new file
      gets a numbered name, nothing is overwritten.
- [ ] Add a link that returns 404: a clear error, Retry offered.
- [ ] Remove, and "Remove and delete file".
- [ ] A completed file opens; "Show in folder" selects it in Finder.

## 3. Desktop integration (Sprint 5)

- [ ] Completion notification appears; clicking it shows the download.
- [ ] While downloading, `pmset -g assertions` lists "Downloading files"
      (the Mac does not sleep); after completion the assertion is gone.
- [ ] Menu bar icon: shows activity; quitting the window keeps downloads
      running; the error icon appears after a failed download.
- [ ] Settings → "Open Ráfaga at login": log out and in, Ráfaga starts.
- [ ] Copy a download link while "Offer links I copy" is on: Ráfaga offers it.
- [ ] Settings: theme, language and connection count apply immediately.

## 4. Chrome extension (Sprint 7)

- [ ] Install from the Chrome Web Store (or "Load unpacked" `extension/dist/chrome`).
- [ ] Popup says "Connected to Ráfaga <version>".
- [ ] A normal download over 1 MB is taken over: Chrome's copy disappears and
      Ráfaga shows "Browser extension sent a download".
- [ ] **Logged-in download:** a private file (Google Drive, Dropbox, an
      invoice behind a login) completes with the real content, not a login page.
- [ ] Right-click a link → "Download with Ráfaga".
- [ ] Right-click a page → "Download all links with Ráfaga": filter, select, send.
- [ ] Options: minimum size, file types, allowed and blocked sites are respected.
- [ ] Quit Ráfaga, download again: Chrome keeps the download; popup says Ráfaga is not running.

## 4a. Firefox extension (Sprint 17, optional on Mac)

- [ ] Open Ráfaga once (it registers the host for Firefox when `~/Library/Application Support/Firefox` exists). Build with `pnpm --dir extension build`, then in Firefox open `about:debugging` → This Firefox → Load Temporary Add-on → `extension/dist/firefox/manifest.json`.
- [ ] The toolbar popup says it is connected to Ráfaga.
- [ ] Download a file bigger than the minimum size: Firefox's download disappears (it was paused, then removed) and Ráfaga gets it. Quit Ráfaga and download again: Firefox keeps and finishes it.
- [ ] Right-click a link → Download with Ráfaga.

## 4b. Safari extension (Sprint 11, Safari 18.4+)

- [ ] On first launch a sheet "Use Ráfaga in Safari" appears; "Open Safari
      settings" opens Safari › Settings › Extensions on Ráfaga. It does not
      appear again (Settings → Safari extension → "Set up…" reopens it).
- [ ] Turn the extension on and choose "Always allow on every website".
- [ ] The toolbar popup says "Connected to Ráfaga <version>" and explains
      that Safari only offers the context menus.
- [ ] Right-click a link → "Download with Ráfaga": it completes in Ráfaga.
- [ ] Right-click a page → "Download all links with Ráfaga": filter, select, send.
- [ ] Quit Ráfaga, then "Download with Ráfaga": Ráfaga starts by itself and
      takes the download.
- [ ] A file behind a login whose session cookie is HttpOnly (most sites):
      Ráfaga refuses it ("the server sent a web page…") and Safari opens the
      link and downloads it itself. Note which sites work fully.
- [ ] Console.app, process "Rafaga Safari": no errors about the App Group.

## 4c. Torrents (Sprint 12 AC)

Use the official Ubuntu Desktop torrent (ubuntu.com → Download → the torrent link); it is legal and well seeded.

- [ ] In Chrome, right-click the magnet link (or the `.torrent` link's magnet) → **Download with Ráfaga**: Ráfaga comes forward with the torrent dialog. The file list appears within a minute ("Getting the file list…" before that); the privacy line is shown.
- [ ] Same in Safari (context menu) — and clicking a `magnet:` link in either browser offers to open Ráfaga.
- [ ] Quit Ráfaga (menu bar → Quit), then click a `magnet:` link: Ráfaga starts **and** shows the torrent dialog (cold start).
- [ ] With a torrent downloading under a 1 MB/s global limit, start an HTTP download: it gets a fair share (about half) instead of waiting for the torrent.
- [ ] Download the `.torrent` file instead, then Finder → right-click → Open With → Ráfaga: the dialog lists the files without waiting.
- [ ] Untick a file (multi-file torrent) or keep the single ISO; pick a folder; Add. It shows under **Torrents** with progress, speed and peers; only the chosen files complete.
- [ ] Pause and resume: it continues where it was (no restart from 0). Quit Ráfaga mid-download, reopen, resume: it re-checks and continues.
- [ ] Set a global limit of 2 MB/s while an HTTP download also runs: together they stay around 2 MB/s.
- [ ] Set the torrent's own limit, then remove it: the speed follows within a few seconds.
- [ ] Data saver: today's usage grows with the torrent's traffic.
- [ ] Remove the torrent with "delete file": its files are gone, other files in the folder stay.
- [ ] The finished ISO's SHA256 matches the one published by Ubuntu.

## 4d. Seeding and restarts (Sprint 13 AC)

With the Ubuntu torrent from §4c (about 6 GB; "Sent" grows slowly, so a ratio of 10 % is enough to check):

- [ ] Settings → Torrents: sharing on, ratio 10 %, no time limit. When the download completes the row says **Sharing**; the inspector shows Sent, Ratio, Sending at and Peers.
- [ ] Quit Ráfaga while it shares, reopen: after the files are re-checked it shares again, and Sent continues from where it was (not from 0).
- [ ] At ratio 0.10 it stops on its own: the row shows Completed and the inspector no longer offers **Stop sharing**.
- [ ] Add another torrent, quit mid-download, reopen and resume: the progress does not drop to 0 while it re-checks, and it completes.
- [ ] **Stop sharing** on a sharing torrent: it stops at once and does not start again after a restart.
- [ ] Move a shared torrent's file to another folder, restart: it does not share and the file is not created again.
- [ ] Settings → Torrents: turn sharing off; a torrent that completes afterwards shows Completed and sends nothing.
- [ ] The text says "torrent" everywhere (dialogs, Settings, Finder's "Kind" column for a `.torrent`), never "BitTorrent".
- [ ] Release 1.2 through the updater: an installed 1.1 offers it, and torrents keep their state after the update.

## 5. Queue (Sprint 8)

- [ ] Settings → max downloads at once = 2; add 6 small/medium links: only 2
      run, the rest wait.
- [ ] Priorities (High/Low) and drag-to-reorder change what starts next.
- [ ] "Sort downloads into folders by type": a `.zip` lands in Archives, a
      `.pdf` in Documents, a `.mp4` in Video.
- [ ] "When the queue finishes → Sleep the Mac": a 60 s countdown appears,
      Cancel works; letting it run puts the Mac to sleep.
- [ ] "Shut down the Mac": macOS asks to let Ráfaga control System Events; if
      denied, Ráfaga explains how to allow it.

## 6. Schedules, limits, data saver (Sprint 9)

- [ ] A schedule "Start at <now + 2 min>" on today's weekday starts the paused
      downloads on time; a "Pause" entry pauses them.
- [ ] Global speed limit 500 KiB/s: total speed stays around 500 KiB/s.
- [ ] Per-download limit in the inspector applies while running.
- [ ] Data saver with a daily cap of 50 MB: downloads stop at the cap with
      "data cap reached", a notification appears, and Settings shows usage.
- [ ] "Ask before downloads over N MB": the Add dialog warns for the large link.

## 7. Updates (Sprint 10 AC)

- [ ] With 1.0.0 installed, publish 1.0.1 (signed `latest.json`): within a
      minute of launch (or Settings → "Check now") the banner and the
      "App update available" notification appear.
- [ ] "Install and restart": downloads pause, the app restarts as 1.0.1, and
      paused downloads resume.
- [ ] Turning off "Check for updates automatically" stops the daily check.

## 8. Privacy (Sprint 10)

- [ ] After a logged-in download completes, its cookies are gone:
      `sqlite3 ~/Library/Application\ Support/app.rafaga.desktop/rafaga.db "select count(*) from downloads where cookies is not null and status='completed'"` returns 0.
- [ ] `~/Library/Application Support/app.rafaga.desktop/logs/` holds no query
      strings or cookies (`grep -r '?' logs/` finds no download links with tokens).
- [ ] Little Snitch or `nettop` during idle shows no connections besides the
      update check.

## 9. Site

- [ ] The project site loads over HTTPS on its subdomain, in English and
      Spanish, and the privacy page matches `docs/PRIVACY.md`.
- [ ] "Download for Mac" and "Chrome extension" links reach the right pages.

## Record

| Date | Build | macOS | Mac | Result / failures |
| --- | --- | --- | --- | --- |
| | | | | |
