# Chrome Web Store / Edge Add-ons listing (draft)

Publishing happens in Sprint 10. Build the upload with `STORE=1 pnpm --dir extension build`
(removes the development `key`), then zip `extension/dist/chrome` (Edge: `dist/edge`).
After the first upload, add the store's extension ID to
`rafaga_ipc::ALLOWED_EXTENSION_ORIGINS` so `rafaga-host` accepts it.

## Single purpose

Send the user's downloads to the Ráfaga desktop download manager installed on the same computer.

## Permission justifications

| Permission | Why |
|---|---|
| `downloads` | Notice downloads the user starts, hand matching ones to Ráfaga and cancel the browser copy only after Ráfaga accepted it; start a normal browser download as a fallback. |
| `cookies` + host permissions (`http://*/*`, `https://*/*`) | Downloads behind a login need the site's cookies (including HttpOnly ones, which page scripts cannot read). Cookies are read only for the URL being downloaded, sent only to the local Ráfaga app, never to a server of ours, and Ráfaga erases them when the download finishes. |
| `nativeMessaging` | The only channel to the local Ráfaga app (through `rafaga-host`). |
| `contextMenus` | "Download with Ráfaga" and "Download all links with Ráfaga". |
| `scripting` + `activeTab` | "Download all links": reads the links of the current page, only when the user picks that menu item. |
| `storage` | The user's settings (size and type rules, site lists). |

## Data use

No data leaves the computer. No analytics, no remote code, no account.

Privacy policy URL for the listing: `https://<site subdomain>/privacy/` (generated
from `docs/PRIVACY.md` into `site/privacy/`).

## Store text (en / es)

- Short: "Send downloads to the Ráfaga download manager." / "Envía las descargas al gestor de descargas Ráfaga."
