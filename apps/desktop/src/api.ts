// Typed wrappers around the Tauri commands and core events.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Status = "queued" | "downloading" | "paused" | "completed" | "failed";
export type Category = "video" | "music" | "programs" | "documents" | "archives";
export const CATEGORIES: Category[] = ["video", "music", "programs", "documents", "archives"];
/** Default sub-folder names (match `Category::folder_name` in the core). */
export const CATEGORY_FOLDER: Record<Category, string> = {
  video: "Video",
  music: "Music",
  programs: "Programs",
  documents: "Documents",
  archives: "Archives",
};
export type PowerAction = "nothing" | "sleep" | "shutdown";
export interface PowerCountdown {
  action: PowerAction;
  seconds: number;
}
export interface PowerError {
  kind: "notAllowed" | "failed";
  message: string;
}
export interface ScheduleEntry {
  enabled: boolean;
  action: "start" | "pause";
  /** Monday first. */
  days: boolean[];
  /** Minutes since midnight. */
  minute: number;
}
export interface DataSaverPrefs {
  enabled: boolean;
  dailyMb: number;
  monthlyMb: number;
  warnAboveMb: number;
  singleOnSlow: boolean;
}
export interface UsageView {
  today: number;
  month: number;
  cap: { daily: number; monthly: number };
  overCap: boolean;
}
export interface UpdateInfo {
  version: string;
  current: string;
  notes: string | null;
}
/** What Settings → About opens (`about::Page`), in the order shown. */
export const ABOUT_PAGES = ["privacy", "gplText", "libraries", "source"] as const;
export type AboutPage = (typeof ABOUT_PAGES)[number];
export type Priority = "low" | "normal" | "high";
export type FailureKind = "generic" | "linkExpired" | "fileChanged" | "checksumMismatch" | "lowDiskSpace" | "protected";

export interface SegmentView {
  start: number;
  end: number | null;
  downloaded: number;
}

export interface DownloadView {
  id: number;
  url: string;
  filePath: string;
  fileName: string;
  totalSize: number | null;
  downloaded: number;
  status: Status;
  error: string | null;
  priority: Priority;
  /** Bytes per second; 0 = none. */
  speedLimit: number;
  kind: "http" | "torrent" | "telegram";
  /** Torrents: bytes sent to other peers after completion. */
  uploaded: number;
  /** A completed torrent still sharing with other peers. */
  seeding: boolean;
  segments: SegmentView[];
}

export type CoreEvent =
  | { type: "added"; id: number }
  | { type: "progress"; id: number; downloaded: number; total: number | null; speed: number; connections: number }
  | { type: "statusChanged"; id: number; status: Status }
  | { type: "completed"; id: number; filePath: string }
  | { type: "failed"; id: number; kind: FailureKind; message: string }
  | { type: "waitingForNetwork"; id: number }
  | { type: "networkRestored"; id: number }
  | { type: "dataCapReached" }
  | { type: "queueFinished"; completed: number; failed: number }
  | { type: "removed"; id: number }
  | { type: "seeding"; id: number; uploaded: number; speed: number; peers: number; active: boolean };

export interface NotifyPrefs {
  completed: boolean;
  failed: boolean;
  linkExpired: boolean;
  fileChanged: boolean;
  checksumMismatch: boolean;
  lowDiskSpace: boolean;
  network: boolean;
  queueFinished: boolean;
  dataCap: boolean;
  update: boolean;
  onlyInBackground: boolean;
  groupCompleted: boolean;
  quietHours: boolean;
  quietStart: string;
  quietEnd: string;
}

export interface Settings {
  downloadDir: string;
  connections: number;
  maxConcurrent: number;
  /** KiB/s; 0 = none. */
  speedLimitKib: number;
  schedules: ScheduleEntry[];
  dataSaver: DataSaverPrefs;
  autoUpdate: boolean;
  theme: "system" | "light" | "dark";
  language: "" | "es" | "en";
  notifications: boolean;
  notify: NotifyPrefs;
  watchClipboard: boolean;
  sortByType: boolean;
  onQueueFinish: PowerAction;
  categoryDirs: Partial<Record<Category, string>>;
  safariOnboarded: boolean;
  seeding: SeedingPrefs;
}

export interface SeedingPrefs {
  enabled: boolean;
  /** Share ratio in percent (100 = sent as much as received); 0 = no limit. */
  ratioPercent: number;
  /** 0 = no limit. */
  minutes: number;
}

export interface SafariInfo {
  /** The Safari extension ships inside this copy of the app. */
  available: boolean;
  onboarded: boolean;
}

export interface LoginItem {
  supported: boolean;
  enabled: boolean;
  requiresApproval: boolean;
}

/** Sent when the user clicks a native notification. */
export interface Focus {
  id: number;
  action: string;
}

export const api = {
  list: () => invoke<DownloadView[]>("list"),
  add: (url: string, start = true, dir?: string, fileName?: string) =>
    invoke<number>("add", { url, start, dir: dir ?? null, fileName: fileName ?? null }),
  start: (id: number) => invoke<void>("start", { id }),
  pause: (id: number) => invoke<void>("pause", { id }),
  setPriority: (id: number, priority: Priority) => invoke<void>("set_priority", { id, priority }),
  setDownloadLimit: (id: number, kib: number) => invoke<void>("set_download_limit", { id, kib }),
  reorder: (ids: number[]) => invoke<void>("reorder", { ids }),
  openAbout: (page: AboutPage, lang: string) => invoke<void>("open_about", { page, lang }),
  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
  getUsage: () => invoke<UsageView>("get_usage"),
  probeLink: (url: string) => invoke<{ size: number | null; fileName: string }>("probe_link", { url }),
  cancelPowerAction: () => invoke<boolean>("cancel_power_action"),
  openAutomationSettings: () => invoke<void>("open_automation_settings"),
  remove: (id: number, deleteFile: boolean) => invoke<void>("remove", { id, deleteFile }),
  refreshUrl: (id: number, url: string) => invoke<void>("refresh_url", { id, url }),
  pauseAll: () => invoke<void>("pause_all"),
  resumeAll: () => invoke<void>("resume_all"),
  openFile: (id: number) => invoke<void>("open_file", { id }),
  restart: (id: number) => invoke<void>("restart", { id }),
  showInFolder: (id: number) => invoke<void>("show_in_folder", { id }),
  clipboardUrl: () => invoke<string | null>("clipboard_url"),
  parseLinks: (text: string) => invoke<string[]>("parse_links", { text }),
  getLoginItem: () => invoke<LoginItem>("get_login_item"),
  setLoginItem: (enabled: boolean) => invoke<LoginItem>("set_login_item", { enabled }),
  openLoginItemsSettings: () => invoke<void>("open_login_items_settings"),
  safariInfo: () => invoke<SafariInfo>("safari_info"),
  openSafariSettings: () => invoke<void>("open_safari_settings"),
  setSafariOnboarded: () => invoke<void>("set_safari_onboarded"),
  torrentSupport: () => invoke<boolean>("torrent_support"),
  stopSeeding: (id: number) => invoke<void>("stop_seeding", { id }),
  takePendingTorrents: () => invoke<TorrentSource[]>("take_pending_torrents"),
  inspectTorrent: (source: TorrentSource) => invoke<TorrentPreview>("inspect_torrent", { source }),
  addTorrent: (source: TorrentSource, dir: string, onlyFiles: number[] | null, start: boolean) =>
    invoke<number>("add_torrent", { source, dir, onlyFiles, start }),
  torrentFiles: (id: number) => invoke<TorrentFilesView>("torrent_files", { id }),
  setTorrentFiles: (id: number, onlyFiles: number[]) => invoke<void>("set_torrent_files", { id, onlyFiles }),
  setTorrentInOrder: (id: number, on: boolean) => invoke<void>("set_torrent_in_order", { id, on }),
  openTorrentFile: (id: number, index: number, reveal: boolean) =>
    invoke<void>("open_torrent_file", { id, index, reveal }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
};

export function onFocus(cb: (f: Focus) => void): Promise<UnlistenFn> {
  return listen<Focus>("rafaga://focus", (e) => cb(e.payload));
}

export function onCaptured(cb: (id: number) => void): Promise<UnlistenFn> {
  return listen<number>("rafaga://captured", (e) => cb(e.payload));
}

export function onUpdate(cb: (u: UpdateInfo) => void): Promise<UnlistenFn> {
  return listen<UpdateInfo>("rafaga://update", (e) => cb(e.payload));
}

export function onPower(cb: (c: PowerCountdown) => void): Promise<UnlistenFn> {
  return listen<PowerCountdown>("rafaga://power", (e) => cb(e.payload));
}

export function onPowerError(cb: (e: PowerError) => void): Promise<UnlistenFn> {
  return listen<PowerError>("rafaga://power-error", (e) => cb(e.payload));
}

export function onAddUrls(cb: (urls: string[]) => void): Promise<UnlistenFn> {
  return listen<string[]>("rafaga://add-urls", (e) => cb(e.payload));
}

export type TorrentSource = { kind: "magnet"; uri: string } | { kind: "file"; path: string };

export interface TorrentPreview {
  infoHash: string;
  name: string;
  files: { path: string; size: number }[];
  totalSize: number;
}

/** One file of a torrent in the list. */
export interface TorrentFileState {
  /** Index in the torrent (what a selection refers to). */
  index: number;
  /** Path inside the torrent, with "/" between folders. */
  path: string;
  size: number;
  /** Verified bytes (as of the last run while it is not running). */
  done: number;
  selected: boolean;
}

export interface TorrentFilesView {
  /** False until a magnet's file list is known. */
  known: boolean;
  inOrder: boolean;
  files: TorrentFileState[];
}

/** Torrents were opened with the app: fetch them with `takePendingTorrents`. */
export function onAddTorrent(cb: () => void): Promise<UnlistenFn> {
  return listen<null>("rafaga://add-torrent", () => cb());
}

/** A Telegram message link (`t.me/…/123`, `tg://…`): not an HTTP download. */
export function isTelegramLink(text: string): boolean {
  const s = text.trim();
  if (/^tg:\/\/(resolve|privatepost)\?/i.test(s)) return true;
  return /^(https?:\/\/)?(www\.)?(t\.me|telegram\.me|telegram\.dog)\/(c\/\d+|[a-z][a-z0-9_]{3,31})(\/\d+){1,2}\/?([?#].*)?$/i.test(s);
}

/** Magnet links are handed to the torrent dialog instead of the add dialog. */
export function magnetSource(text: string): TorrentSource | null {
  const s = text.trim();
  return /^magnet:\?/i.test(s) ? { kind: "magnet", uri: s } : null;
}

export function onCoreEvent(cb: (e: CoreEvent) => void): Promise<UnlistenFn> {
  return listen<CoreEvent>("rafaga://event", (e) => cb(e.payload));
}
