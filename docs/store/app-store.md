# App Store / TestFlight listing (Sprint 24)

Build and upload with `scripts/release-ios.sh --upload` (team from the
git-ignored `apps/mobile/ios/Flutter/Team.xcconfig`). Raise the `+N` build
number in `apps/mobile/pubspec.yaml` before every upload.

## App record (App Store Connect › My Apps › +)

| Field | Value |
| --- | --- |
| Platform | iOS |
| Name | Ráfaga — if taken: "Ráfaga Downloads" |
| Primary language | Spanish (Spain); English (U.S.) as a second localization |
| Bundle ID | `dev.davidmenendez.rafaga` |
| SKU | `rafaga-ios` |
| Category | Utilities (secondary: Productivity) |
| Price | Free, no in-app purchases |
| Privacy policy URL | https://davidmenendez9901.github.io/rafaga/privacy/ |
| Support URL | https://github.com/davidmenendez9901/rafaga/issues |
| Marketing URL | https://davidmenendez9901.github.io/rafaga/ |
| Copyright | 2026 David Menendez |
| Contact for review | hello@davidmenendez.dev (never the personal address) |

## Store text

The listing stays neutral: a download manager for files the user links to.
No mention of video sites, streaming, torrents or any third-party service,
and no screenshots of copyrighted files.

### Español

- **Subtítulo** (30): `Descargas rápidas y seguras`
- **Texto promocional** (170): `Pega un enlace o compártelo desde Safari: Ráfaga lo descarga a toda velocidad, lo reanuda si se corta y lo guarda en Archivos.`
- **Palabras clave** (100): `descargas,gestor,descargar,archivos,acelerador,reanudar,enlace,velocidad,pausa,zip,iso,pdf`
- **Descripción:**

  Ráfaga es un gestor de descargas libre y de código abierto.

  • Rápido: divide cada archivo en varias conexiones a la vez (hasta 16).
  • Sin perder nada: pausa y reanuda; si la conexión se corta, sigue donde iba.
  • Desde cualquier app: en Safari, Compartir › Ráfaga.
  • Mientras no la usas: iOS sigue descargando en segundo plano y, al volver, Ráfaga continúa a toda velocidad.
  • Tus archivos en Archivos › En mi iPhone › Ráfaga, listos para abrir o compartir.
  • Sin cuentas, anuncios, analíticas ni telemetría.

  Código fuente: github.com/davidmenendez9901/rafaga (GPL-3.0).

### English

- **Subtitle** (30): `Fast, reliable downloads`
- **Promotional text**: `Paste a link or share it from Safari: Ráfaga downloads it at full speed, resumes it if it drops and saves it in Files.`
- **Keywords** (100): `download,manager,downloader,files,accelerator,resume,link,speed,pause,zip,iso,pdf`
- **Description:**

  Ráfaga is a free and open-source download manager.

  • Fast: splits each file into several connections at once (up to 16).
  • Nothing lost: pause and resume; if the connection drops, it carries on where it was.
  • From any app: in Safari, Share › Ráfaga.
  • While you're away: iOS keeps downloading in the background, and when you return Ráfaga goes on at full speed.
  • Your files in Files › On My iPhone › Ráfaga, ready to open or share.
  • No account, ads, analytics or telemetry.

  Source code: github.com/davidmenendez9901/rafaga (GPL-3.0).

## App Privacy (nutrition labels)

- Data collection: **"No, we do not collect data from this app."**
  (Nothing leaves the phone except the requests to the servers the user
  downloads from; `PrivacyInfo.xcprivacy` declares no collected data and no
  tracking.)
- Tracking: none.

## Age rating

All questions "None"/"No". "Unrestricted Web Access": **No** — Ráfaga shows
no web pages; it saves files from links the user gives it. Expected rating 4+.

## Export compliance

`ITSAppUsesNonExemptEncryption = NO` is in Info.plist: Ráfaga only uses the
system's HTTPS (exempt), so no question per build.

## TestFlight

- **Beta description:** `Ráfaga en pruebas: un gestor de descargas para iPhone. Pega un enlace o compártelo desde Safari.`
- **What to test (es):** `Añade una descarga grande (1 GB), bloquea el iPhone unos minutos y vuelve: debe seguir donde iba y continuar a toda velocidad. Prueba también Safari › Compartir › Ráfaga. Si algo falla: Acerca de › Informar de un problema.`
- **Feedback email:** hello@davidmenendez.dev
- External group "Amigos": add testers by email or share the public link.
  The first build of a group goes through Beta App Review (about a day).

## Notes for App Review (also used by Beta App Review)

> Ráfaga is a general-purpose download manager. It downloads files from
> links the user pastes or shares, using several HTTP connections, and
> saves them in the app's Documents folder, which is visible in Files.
>
> No account is needed. To try it: tap + and paste
> https://fsn1-speed.hetzner.com/100MB.bin (a public speed-test file), then
> tap Download.
>
> Background: when the user leaves the app with downloads in progress,
> the remaining byte ranges are handed to a background URLSession, so iOS
> can finish them; on return the app takes them back and continues with
> its own connections. Nothing else runs in the background (no audio, no
> location, no background fetch).
>
> Share extension: in Safari, Share › Ráfaga shows the file's name and size
> and adds the link; the download starts when the app opens.
>
> The app does not include or link to any content and has no torrent or
> media-site features on iOS.

## Screenshots

Required: 6.9" iPhone (1320 × 2868 or 1290 × 2796). Take them in the
iPhone 18 Pro Max simulator with neutral files (speed-test `.dat`/`.bin`),
light and dark: list with downloads running, the add sheet, Share from
Safari, the "while you were away" banner, Settings.
