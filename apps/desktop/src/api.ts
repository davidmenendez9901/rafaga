// Typed wrappers around the Tauri commands and core events.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Status = "queued" | "downloading" | "paused" | "completed" | "failed";
export type FailureKind = "generic" | "linkExpired" | "fileChanged" | "checksumMismatch" | "lowDiskSpace";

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
  | { type: "removed"; id: number };

export interface NotifyPrefs {
  completed: boolean;
  failed: boolean;
  linkExpired: boolean;
  fileChanged: boolean;
  checksumMismatch: boolean;
  lowDiskSpace: boolean;
  network: boolean;
  onlyInBackground: boolean;
  groupCompleted: boolean;
  quietHours: boolean;
  quietStart: string;
  quietEnd: string;
}

export interface Settings {
  downloadDir: string;
  connections: number;
  theme: "system" | "light" | "dark";
  language: "" | "es" | "en";
  notifications: boolean;
  notify: NotifyPrefs;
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
  remove: (id: number, deleteFile: boolean) => invoke<void>("remove", { id, deleteFile }),
  refreshUrl: (id: number, url: string) => invoke<void>("refresh_url", { id, url }),
  pauseAll: () => invoke<void>("pause_all"),
  resumeAll: () => invoke<void>("resume_all"),
  openFile: (id: number) => invoke<void>("open_file", { id }),
  restart: (id: number) => invoke<void>("restart", { id }),
  showInFolder: (id: number) => invoke<void>("show_in_folder", { id }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
};

export function onFocus(cb: (f: Focus) => void): Promise<UnlistenFn> {
  return listen<Focus>("rafaga://focus", (e) => cb(e.payload));
}

export function onCoreEvent(cb: (e: CoreEvent) => void): Promise<UnlistenFn> {
  return listen<CoreEvent>("rafaga://event", (e) => cb(e.payload));
}
