import i18n from "i18next";
import { initReactI18next } from "react-i18next";

const en = {
  app: { name: "Ráfaga" },
  nav: { all: "All", active: "Active", completed: "Completed", failed: "Failed", torrents: "Torrents" },
  toolbar: { add: "Add", pauseAll: "Pause all", resumeAll: "Resume all", notifications: "Notifications", settings: "Settings" },
  status: { queued: "Queued", downloading: "Downloading", paused: "Paused", completed: "Completed", failed: "Failed" },
  list: { empty: "No downloads yet. Press Add to paste a link.", name: "Name", size: "Size", progress: "Progress", speed: "Speed", eta: "Time left", status: "Status" },
  actions: { start: "Resume", pause: "Pause", remove: "Remove", removeWithFile: "Remove and delete file", open: "Open", show: "Show in folder", showInFolder: "Show in folder", newLink: "Paste new link", retry: "Retry", restart: "Start over", delete: "Delete", cancel: "Cancel", save: "Save", close: "Close", choose: "Choose…" },
  add: { title: "Add download", url: "Link", folder: "Save to", name: "File name (optional)", startNow: "Start now", invalid: "Enter an http or https link, or a magnet link.", openTorrent: "Open .torrent file…" },
  torrent: {
    title: "Add torrent",
    loading: "Getting the file list from peers…",
    addWithoutList: "Add without choosing",
    files: "Files",
    selected: "{{size}} selected",
    all: "All",
    none: "None",
    noneSelected: "Choose at least one file.",
    unsupported: "This build of Ráfaga does not include torrents.",
    privacy: "Torrents are peer-to-peer: others downloading it see your IP address, and Ráfaga shares pieces with them while it downloads.",
  },
  refresh: { title: "Paste a new link", hint: "The old link stopped working. Paste a fresh link to the same file; the download continues where it stopped." },
  inspector: { none: "Select a download to see its details.", url: "Link", path: "File", segments: "Segments", progress: "Progress", peers: "Peers", connections: "Connections", error: "Error", priority: "Priority", limit: "Speed limit", limitHint: "KiB/s, 0 = none" },
  priority: { high: "High", normal: "Normal", low: "Low" },
  settings: { title: "Settings", folder: "Download folder", connections: "Max connections per download", connectionsHint: "Applies to downloads started afterwards.", maxConcurrent: "Downloads at the same time", speedLimit: "Global speed limit", speedLimitHint: "KiB/s for all downloads together, 0 = none.", maxConcurrentHint: "The rest wait in the queue, by priority and list order (drag to reorder).", theme: "Theme", themeSystem: "System", themeLight: "Light", themeDark: "Dark", language: "Language", languageSystem: "System", notifications: "Show system notifications",
    notifyHeading: "Notify me about", onlyInBackground: "Only when Ráfaga is in the background", groupCompleted: "Group downloads that finish together",
    quietHours: "Quiet hours", quietFrom: "from", quietTo: "to", networkEvents: "Network lost / restored",
    openAtLogin: "Open Ráfaga at login", approveInSystem: "Allow in System Settings…", watchClipboard: "Offer links I copy",
    sortByType: "Sort downloads into folders by type", sortByTypeHint: "Only when you keep the default folder in the Add dialog. Other files go to the download folder." },
  safari: {
    title: "Use Ráfaga in Safari", intro: "Ráfaga includes a Safari extension. Safari keeps new extensions off until you turn them on:",
    step1: "Click “Open Safari settings” below (Safari › Settings › Extensions).", step2: "Turn on Ráfaga.", step3: "Choose “Always allow on every website”, so the extension can read links and send the site's cookies.",
    limits: "In Safari, right-click a link and choose “Download with Ráfaga”. Safari does not let extensions take over downloads by themselves, and some sites that need you to be logged in only work in Safari.",
    open: "Open Safari settings", later: "Not now", settingsLabel: "Safari extension", setUp: "Set up…",
  },
  update: {
    available: "Ráfaga {{version}} is available.", install: "Install and restart", installing: "Installing…", later: "Later",
    auto: "Check for updates automatically", checkNow: "Check now", checking: "Checking…", upToDate: "Ráfaga is up to date.",
    notif: "App update available",
  },
  dataSaver: {
    title: "Data saver", enabled: "Save data", daily: "Daily cap", monthly: "Monthly cap", warnAbove: "Ask before downloads over",
    singleOnSlow: "One download at a time when the connection is very slow", zeroHint: "0 = no limit.",
    used: "Used today: {{today}} · this month: {{month}}", anyway: "Download anyway",
    warn: { large: "This file is {{size}}. Download it anyway?", overCap: "This file ({{size}}) is more than what is left of your data cap. Download it anyway? It will stop at the cap." },
  },
  schedule: {
    title: "Schedule", none: "No schedules.", add: "Add schedule", remove: "Remove", enabled: "On", action: "Action", time: "Time",
    start: "Start the queue", pause: "Pause everything",
    hint: "“Start” queues every paused download; “Pause” pauses all of them. Ráfaga must be running (it can stay in the menu bar).",
  },
  power: {
    onQueueFinish: "When the queue finishes", nothing: "Do nothing", sleep: "Sleep the Mac", shutdown: "Shut down the Mac",
    oneShot: "Runs once, after a 60-second warning, then goes back to “Do nothing”.",
    sleepIn: "The Mac will sleep in {{seconds}} s", shutdownIn: "The Mac will shut down in {{seconds}} s",
    queueDone: "All downloads finished.", cancel: "Cancel",
    notAllowed: "Ráfaga isn’t allowed to shut down the Mac. Allow Ráfaga to control “System Events” in System Settings → Privacy & Security → Automation.",
    failed: "Could not sleep or shut down the Mac: {{message}}", openSettings: "Open System Settings",
  },
  category: { video: "Video", music: "Music", programs: "Programs", documents: "Documents", archives: "Archives" },
  clipboard: { found: "Copied link:", dismiss: "Not now" },
  notif: {
    title: "Notifications", empty: "Nothing yet.", clear: "Clear",
    completed: "Download completed", failed: "Download failed",
    linkExpired: "Link expired, needs a new link", fileChanged: "File changed on the server (resume blocked)",
    checksumMismatch: "Checksum mismatch", lowDiskSpace: "Low disk space (download paused)",
    waiting: "Waiting for network…", restored: "Network restored, download resumed",
    dataCap: "Data cap reached: downloads wait until tomorrow or next month", queueFinished: "Queue finished", queueSummary: "{{completed}} completed, {{failed}} failed",
    captured: "Browser extension sent a download"
  },
};

const es: typeof en = {
  app: { name: "Ráfaga" },
  nav: { all: "Todas", active: "Activas", completed: "Completadas", failed: "Con error", torrents: "Torrents" },
  toolbar: { add: "Añadir", pauseAll: "Pausar todo", resumeAll: "Reanudar todo", notifications: "Notificaciones", settings: "Ajustes" },
  status: { queued: "En cola", downloading: "Descargando", paused: "En pausa", completed: "Completada", failed: "Error" },
  list: { empty: "Aún no hay descargas. Pulsa Añadir para pegar un enlace.", name: "Nombre", size: "Tamaño", progress: "Progreso", speed: "Velocidad", eta: "Restante", status: "Estado" },
  actions: { start: "Reanudar", pause: "Pausar", remove: "Quitar", removeWithFile: "Quitar y borrar el archivo", open: "Abrir", show: "Mostrar en carpeta", showInFolder: "Mostrar en carpeta", newLink: "Pegar enlace nuevo", retry: "Reintentar", restart: "Empezar de nuevo", delete: "Borrar", cancel: "Cancelar", save: "Guardar", close: "Cerrar", choose: "Elegir…" },
  add: { title: "Añadir descarga", url: "Enlace", folder: "Guardar en", name: "Nombre del archivo (opcional)", startNow: "Empezar ya", invalid: "Escribe un enlace http, https o magnet.", openTorrent: "Abrir archivo .torrent…" },
  torrent: {
    title: "Añadir torrent",
    loading: "Pidiendo la lista de archivos a otros usuarios…",
    addWithoutList: "Añadir sin elegir",
    files: "Archivos",
    selected: "{{size}} seleccionados",
    all: "Todos",
    none: "Ninguno",
    noneSelected: "Elige al menos un archivo.",
    unsupported: "Esta versión de Ráfaga no incluye torrents.",
    privacy: "Los torrents son de igual a igual: quienes lo descargan ven tu dirección IP, y Ráfaga les envía partes mientras descarga.",
  },
  refresh: { title: "Pegar enlace nuevo", hint: "El enlace anterior dejó de funcionar. Pega un enlace nuevo al mismo archivo; la descarga sigue donde se quedó." },
  inspector: { none: "Selecciona una descarga para ver sus detalles.", url: "Enlace", path: "Archivo", segments: "Segmentos", progress: "Progreso", peers: "Participantes", connections: "Conexiones", error: "Error", priority: "Prioridad", limit: "Límite de velocidad", limitHint: "KiB/s, 0 = sin límite" },
  priority: { high: "Alta", normal: "Normal", low: "Baja" },
  settings: { title: "Ajustes", folder: "Carpeta de descargas", connections: "Conexiones máximas por descarga", connectionsHint: "Se aplica a las descargas que empiecen después.", maxConcurrent: "Descargas a la vez", speedLimit: "Límite de velocidad global", speedLimitHint: "KiB/s para todas las descargas juntas, 0 = sin límite.", maxConcurrentHint: "Las demás esperan en la cola, por prioridad y orden de la lista (arrastra para reordenar).", theme: "Tema", themeSystem: "Sistema", themeLight: "Claro", themeDark: "Oscuro", language: "Idioma", languageSystem: "Sistema", notifications: "Mostrar notificaciones del sistema",
    notifyHeading: "Avisarme de", onlyInBackground: "Solo cuando Ráfaga está en segundo plano", groupCompleted: "Agrupar descargas que terminan juntas",
    quietHours: "Horas de silencio", quietFrom: "de", quietTo: "a", networkEvents: "Red perdida / restablecida",
    openAtLogin: "Abrir Ráfaga al iniciar sesión", approveInSystem: "Permitir en Ajustes del Sistema…", watchClipboard: "Ofrecer los enlaces que copio",
    sortByType: "Ordenar las descargas en carpetas por tipo", sortByTypeHint: "Solo si mantienes la carpeta por defecto en el diálogo Añadir. Los demás archivos van a la carpeta de descargas." },
  safari: {
    title: "Usar Ráfaga en Safari", intro: "Ráfaga incluye una extensión para Safari. Safari deja las extensiones nuevas desactivadas hasta que las actives:",
    step1: "Pulsa «Abrir ajustes de Safari» abajo (Safari › Ajustes › Extensiones).", step2: "Activa Ráfaga.", step3: "Elige «Permitir siempre en todos los sitios web», para que la extensión pueda leer los enlaces y enviar las cookies del sitio.",
    limits: "En Safari, haz clic derecho en un enlace y elige «Descargar con Ráfaga». Safari no deja que las extensiones tomen las descargas por sí solas, y algunos sitios que necesitan tu sesión solo funcionan en Safari.",
    open: "Abrir ajustes de Safari", later: "Ahora no", settingsLabel: "Extensión de Safari", setUp: "Configurar…",
  },
  update: {
    available: "Ráfaga {{version}} está disponible.", install: "Instalar y reiniciar", installing: "Instalando…", later: "Más tarde",
    auto: "Buscar actualizaciones automáticamente", checkNow: "Buscar ahora", checking: "Buscando…", upToDate: "Ráfaga está al día.",
    notif: "Actualización disponible",
  },
  dataSaver: {
    title: "Ahorro de datos", enabled: "Ahorrar datos", daily: "Tope diario", monthly: "Tope mensual", warnAbove: "Preguntar antes de descargas de más de",
    singleOnSlow: "Una descarga a la vez cuando la conexión es muy lenta", zeroHint: "0 = sin límite.",
    used: "Usado hoy: {{today}} · este mes: {{month}}", anyway: "Descargar igualmente",
    warn: { large: "Este archivo ocupa {{size}}. ¿Descargarlo igualmente?", overCap: "Este archivo ({{size}}) supera lo que queda de tu tope de datos. ¿Descargarlo igualmente? Se detendrá al llegar al tope." },
  },
  schedule: {
    title: "Horario", none: "Sin horarios.", add: "Añadir horario", remove: "Quitar", enabled: "Activo", action: "Acción", time: "Hora",
    start: "Iniciar la cola", pause: "Pausar todo",
    hint: "“Iniciar” pone en cola todas las descargas en pausa; “Pausar” las pausa todas. Ráfaga debe estar abierta (puede quedarse en la barra de menús).",
  },
  power: {
    onQueueFinish: "Al terminar la cola", nothing: "No hacer nada", sleep: "Suspender el Mac", shutdown: "Apagar el Mac",
    oneShot: "Se aplica una vez, tras un aviso de 60 segundos, y vuelve a “No hacer nada”.",
    sleepIn: "El Mac se suspenderá en {{seconds}} s", shutdownIn: "El Mac se apagará en {{seconds}} s",
    queueDone: "Todas las descargas terminaron.", cancel: "Cancelar",
    notAllowed: "Ráfaga no tiene permiso para apagar el Mac. Permite que Ráfaga controle “System Events” en Ajustes del Sistema → Privacidad y seguridad → Automatización.",
    failed: "No se pudo suspender o apagar el Mac: {{message}}", openSettings: "Abrir Ajustes del Sistema",
  },
  category: { video: "Vídeo", music: "Música", programs: "Programas", documents: "Documentos", archives: "Comprimidos" },
  clipboard: { found: "Enlace copiado:", dismiss: "Ahora no" },
  notif: {
    title: "Notificaciones", empty: "Nada por ahora.", clear: "Borrar",
    completed: "Descarga completada", failed: "La descarga falló",
    linkExpired: "El enlace caducó, hace falta uno nuevo", fileChanged: "El archivo cambió en el servidor (no se puede reanudar)",
    checksumMismatch: "La suma de verificación no coincide", lowDiskSpace: "Poco espacio en disco (descarga en pausa)",
    waiting: "Esperando a la red…", restored: "Red restablecida, la descarga continúa",
    dataCap: "Tope de datos alcanzado: las descargas esperan hasta mañana o el mes próximo", queueFinished: "Cola terminada", queueSummary: "{{completed}} completadas, {{failed}} con error",
    captured: "La extensión del navegador envió una descarga"
  },
};

export function systemLanguage(): "es" | "en" {
  return navigator.language.toLowerCase().startsWith("es") ? "es" : "en";
}

void i18n.use(initReactI18next).init({
  resources: { en: { translation: en }, es: { translation: es } },
  lng: systemLanguage(),
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

export default i18n;
