# Privacy policy — Ráfaga

*Last updated: 2026-12-30. [Español más abajo](#política-de-privacidad--ráfaga).*

Ráfaga is a download manager that runs on your computer, Android phone or
iPhone. It has no account,
no server of its own, no analytics and no telemetry. What it knows stays on
your device.

## What Ráfaga stores, and where

Everything is kept in your user folder, and in your download folders:

- macOS: `~/Library/Application Support/app.rafaga.desktop/`
- Windows: `%APPDATA%\app.rafaga.desktop\` (and the window's own cache in
  `%LOCALAPPDATA%\app.rafaga.desktop\`)

What it keeps there:

| Data | Why | How long |
| --- | --- | --- |
| Each download's link, file name and folder, size, progress, status and last error | To show the list, resume and retry | Until you remove the download |
| Referer, user agent and cookies sent with a download | Some sites only serve a file to a logged-in browser | **Cookies are erased as soon as the download completes**, or when you remove it. Paused or failed downloads keep them so they can resume. |
| Bytes downloaded per day | Data saver caps (daily and monthly) | Kept as one number per day |
| Each torrent's `.torrent` data or magnet link, the files you picked and how much it has shared | To resume it and stop sharing at your limits | Until you remove the torrent |
| Known DHT nodes (`torrent/dht.json`) | To find peers faster next time | Replaced as the network changes |
| Settings (folders, limits, schedules, theme, language, notifications) | Your preferences | Until you change them |
| Log files (`logs/`) | Troubleshooting | The last 7 days. Logs record the site and path of each download but **not** query strings or passwords in links, and never cookies |

The files you download are written only where you choose.

## What goes over the network

- **The servers you download from.** Ráfaga connects to the link you add
  (or the browser extension hands over), with the cookies and headers that
  came with it, and to nothing else for that download.
- **Update checks** (turn off "Check for updates automatically" in Settings). Once a day,
  Ráfaga fetches a small file describing the latest release from GitHub
  Releases, and downloads the update if you accept it. Updates are signed;
  Ráfaga refuses an update whose signature does not match. GitHub sees the
  request like any web visit (your IP address); Ráfaga sends no identifier.
  On Android, the copy installed from GitHub checks only when you tap
  "Check for updates" (About), and Android itself asks you before
  installing; the Google Play copy never checks (the Play Store updates it).
- **Torrents** (only once you add one). BitTorrent is peer-to-peer:
  **other people downloading the same torrent see your IP address and
  which pieces you have**, and so can trackers and the DHT network. Ráfaga
  contacts the torrent's trackers, the DHT and the peers they list, and
  sends pieces of the files you download to other peers while the torrent
  is active. After it completes, it keeps sharing them (seeding) until the
  ratio or time set in Settings, also after a restart; you can turn this
  off or stop it for one torrent. It does not open ports in your router (UPnP is off) and does
  not look for peers on your local network. A VPN hides your IP address
  from peers if you need that.

Nothing else leaves your device. There is no telemetry. If usage statistics
are ever added, they will be off by default and only sent if you turn them
on.

## The browser extension

The Chrome/Edge extension talks only to the Ráfaga app on the same computer
(Chrome's native messaging). It:

- watches downloads the browser starts, and hands the ones that match your
  rules (size, file types, sites) to Ráfaga;
- reads the cookies **for that download's address only**, so the download
  works when the site needs your login;
- reads the links on a page **only when you ask** ("Download all links with
  Ráfaga"); the list is kept in the browser's session storage and is gone
  when the browser closes.

Its settings (on/off, minimum size, file types, allowed and blocked sites)
are stored with `chrome.storage.sync`, so Chrome copies them to your other
computers if you use Chrome Sync. The extension sends nothing to any server.

The use of information received from Google APIs will adhere to the
[Chrome Web Store User Data Policy](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq),
including the Limited Use requirements. In short: the data above is used only
to download what you asked for; it is never sold, used for ads or credit
decisions, or read by a person.

## On Android and iPhone

The phone app keeps the same kind of data as the table above (links, names,
progress, settings, the cookies of a download until it completes) inside its
own app storage, which other apps cannot read. Downloads go to the folder
you choose on Android, and to Files › On My iPhone › Ráfaga on iPhone.

- **Notifications** show the progress and the result of your downloads; they
  are created on the phone, not sent from a server.
- **On iPhone, while you are away**, Ráfaga hands the pending parts of a
  download to iOS, which keeps downloading them from the same server and
  gives them back when you return. Nothing goes through any other server.
- **Share › Ráfaga** (iPhone) checks the size and name of the shared link
  with the server it points to, then leaves the link for the app; it reads
  nothing else from the app you shared from.
- The app has no ads and no tracking, and declares no collected data to
  Apple or Google.

## Your control

- Remove a download to delete what Ráfaga stored about it (and, if you
  choose, the file).
- On a computer, delete the folders above to erase everything Ráfaga stored;
  uninstalling the app does not delete them. On a phone, uninstalling the app
  erases its storage.
- Turn off "Check for updates automatically" in Settings.

## Contact

Ráfaga is open source (GPL-3.0-or-later). Questions or concerns: open an
issue in the project's GitHub repository.

---

# Política de privacidad — Ráfaga

*Última actualización: 2026-12-30.*

Ráfaga es un gestor de descargas que funciona en tu ordenador, tu móvil
Android o tu iPhone. No tiene
cuentas ni servidor propio, ni analíticas ni telemetría. Lo que sabe se
queda en tu equipo.

## Qué guarda Ráfaga y dónde

Todo se guarda en tu carpeta de usuario y en tus carpetas de descarga:

- macOS: `~/Library/Application Support/app.rafaga.desktop/`
- Windows: `%APPDATA%\app.rafaga.desktop\` (y la caché de la propia ventana en
  `%LOCALAPPDATA%\app.rafaga.desktop\`)

Lo que guarda ahí:

| Dato | Para qué | Cuánto tiempo |
| --- | --- | --- |
| Enlace, nombre y carpeta del archivo, tamaño, progreso, estado y último error de cada descarga | Mostrar la lista, reanudar y reintentar | Hasta que quites la descarga |
| Referer, user agent y cookies enviados con una descarga | Algunos sitios solo entregan el archivo a un navegador con sesión iniciada | **Las cookies se borran en cuanto termina la descarga**, o al quitarla. Las descargas en pausa o con error las conservan para poder reanudar. |
| Bytes descargados por día | Límites del ahorro de datos (diario y mensual) | Un número por día |
| Los datos `.torrent` o el enlace magnet de cada torrent, los archivos que elegiste y cuánto ha compartido | Para reanudarlo y dejar de compartir en tus límites | Hasta que quites el torrent |
| Nodos DHT conocidos (`torrent/dht.json`) | Para encontrar participantes antes la próxima vez | Se renuevan según cambia la red |
| Ajustes (carpetas, límites, horarios, tema, idioma, notificaciones) | Tus preferencias | Hasta que los cambies |
| Archivos de registro (`logs/`) | Diagnosticar problemas | Los últimos 7 días. Registran el sitio y la ruta de cada descarga, **no** los parámetros ni contraseñas de los enlaces, y nunca las cookies |

Los archivos que descargas se escriben solo donde tú eliges.

## Qué sale por la red

- **Los servidores de los que descargas.** Ráfaga se conecta al enlace que
  añades (o que le pasa la extensión del navegador), con las cookies y
  cabeceras que lo acompañan, y a nada más para esa descarga.
- **Búsqueda de actualizaciones** (desactiva "Buscar actualizaciones
  automáticamente" en Ajustes). Una vez al día, Ráfaga consulta en GitHub Releases un
  pequeño archivo con la última versión y descarga la actualización si la
  aceptas. Las actualizaciones van firmadas; Ráfaga rechaza una cuya firma no
  coincida. GitHub ve la petición como cualquier visita web (tu dirección
  IP); Ráfaga no envía ningún identificador.
  En Android, la copia instalada desde GitHub solo consulta cuando tocas
  "Buscar actualizaciones" (Acerca de), y el propio Android te pregunta
  antes de instalar; la copia de Google Play nunca consulta (la actualiza la
  Play Store).
- **Torrents** (solo cuando añades uno). BitTorrent es de igual a igual:
  **las demás personas que descargan el mismo torrent ven tu dirección IP y
  qué partes tienes**, y también los trackers y la red DHT. Ráfaga contacta
  con los trackers del torrent, la DHT y los participantes que indican, y
  envía a otros participantes partes de los archivos que descargas mientras
  el torrent está activo. Al completarse los sigue compartiendo hasta la
  proporción o el tiempo fijados en Ajustes, también tras reiniciar; puedes
  desactivarlo o pararlo para un torrent. No abre puertos en tu router (UPnP desactivado) ni
  busca participantes en tu red local. Una VPN oculta tu IP a los demás
  participantes si lo necesitas.

Nada más sale de tu equipo. No hay telemetría. Si algún día se añaden
estadísticas de uso, vendrán desactivadas y solo se enviarán si las activas.

## La extensión del navegador

La extensión de Chrome/Edge solo habla con la app Ráfaga del mismo ordenador
(native messaging de Chrome). La extensión:

- observa las descargas que inicia el navegador y pasa a Ráfaga las que
  cumplen tus reglas (tamaño, tipos de archivo, sitios);
- lee las cookies **solo de la dirección de esa descarga**, para que
  funcione cuando el sitio necesita tu sesión;
- lee los enlaces de una página **solo cuando lo pides** ("Descargar todos
  los enlaces con Ráfaga"); la lista se guarda en el almacenamiento de sesión
  del navegador y desaparece al cerrarlo.

Sus ajustes (activada o no, tamaño mínimo, tipos de archivo, sitios
permitidos y bloqueados) se guardan con `chrome.storage.sync`, así que Chrome
los copia a tus otros ordenadores si usas la sincronización de Chrome. La
extensión no envía nada a ningún servidor.

El uso de la información recibida de las API de Google cumple la
[política de datos de usuario de Chrome Web Store](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq),
incluidos los requisitos de uso limitado. En resumen: esos datos solo se usan
para descargar lo que has pedido; nunca se venden, ni se usan para publicidad
o para valorar tu solvencia, ni los lee ninguna persona.

## En Android y iPhone

La app del móvil guarda el mismo tipo de datos que la tabla de arriba
(enlaces, nombres, progreso, ajustes, las cookies de una descarga hasta que
termina) dentro de su propio almacenamiento, que las demás apps no pueden
leer. Las descargas van a la carpeta que elijas en Android, y a Archivos ›
En mi iPhone › Ráfaga en el iPhone.

- **Las notificaciones** muestran el progreso y el resultado de tus
  descargas; se crean en el teléfono, no las envía ningún servidor.
- **En el iPhone, mientras estás fuera**, Ráfaga pasa a iOS las partes
  pendientes de una descarga; iOS las sigue bajando del mismo servidor y se
  las devuelve al volver. Nada pasa por ningún otro servidor.
- **Compartir › Ráfaga** (iPhone) consulta el tamaño y el nombre del enlace
  compartido al servidor al que apunta y deja el enlace para la app; no lee
  nada más de la app desde la que compartes.
- La app no tiene anuncios ni rastreo, y no declara a Apple ni a Google
  ningún dato recogido.

## Tú decides

- Quita una descarga para borrar lo que Ráfaga guardó de ella (y, si
  quieres, el archivo).
- En un ordenador, borra las carpetas indicadas arriba para eliminar todo lo
  que Ráfaga guardó; desinstalar la app no las borra. En el móvil, desinstalar
  la app borra su almacenamiento.
- Desactiva "Buscar actualizaciones automáticamente" en Ajustes.

## Contacto

Ráfaga es software libre (GPL-3.0-or-later). Dudas o problemas: abre una
incidencia en el repositorio de GitHub del proyecto.
