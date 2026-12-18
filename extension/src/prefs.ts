import { DEFAULT_PREFS, type Prefs } from "./rules";

export async function loadPrefs(): Promise<Prefs> {
  const { prefs } = await chrome.storage.sync.get("prefs");
  return { ...DEFAULT_PREFS, ...(prefs as Partial<Prefs> | undefined) };
}

export async function savePrefs(p: Prefs): Promise<void> {
  await chrome.storage.sync.set({ prefs: p });
}

export const t = (key: string, subs?: string | string[]) => chrome.i18n.getMessage(key, subs) || key;

/** Fills elements that have data-i18n="key". */
export function localize(root: ParentNode = document): void {
  root.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n!);
  });
}

/**
 * How this browser lets extensions take over downloads: Chrome and Edge
 * before the file name is chosen, Firefox once the download has started
 * (paused while Ráfaga decides), Safari not at all.
 */
export function captureMode(): "filename" | "created" | "none" {
  if (typeof chrome.downloads?.onDeterminingFilename !== "undefined") return "filename";
  if (typeof chrome.downloads?.onCreated !== "undefined") return "created";
  return "none";
}

export const canCapture = (): boolean => captureMode() !== "none";
