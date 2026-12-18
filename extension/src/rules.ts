// Pure decision logic (unit-tested): what to capture, link filtering.

export interface Prefs {
  enabled: boolean;
  /** Only capture downloads at least this big (when the size is known). */
  minSizeMB: number;
  /** File extensions to capture (lower case, no dot). Empty = any type. */
  fileTypes: string[];
  /** If non-empty, only capture on these sites (and their subdomains). */
  allowSites: string[];
  /** Never capture on these sites. Wins over allowSites. */
  denySites: string[];
}

export const DEFAULT_TYPES = [
  "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "zst",
  "iso", "img", "dmg", "pkg", "exe", "msi", "apk", "deb", "rpm", "appimage",
  "mp4", "mkv", "avi", "mov", "webm", "m4v",
  "mp3", "flac", "wav", "m4a", "ogg",
  "pdf", "epub",
  "bin",
];

export const DEFAULT_PREFS: Prefs = {
  enabled: true,
  minSizeMB: 1,
  fileTypes: DEFAULT_TYPES,
  allowSites: [],
  denySites: [],
};

export interface DownloadInfo {
  url: string;
  finalUrl?: string;
  filename?: string;
  mime?: string;
  totalBytes?: number;
  /** Page that started the download, when known. */
  referrer?: string;
}

export function isHttp(url: string): boolean {
  return /^https?:\/\//i.test(url);
}

/** Magnet links go to Ráfaga's torrent dialog (the browser cannot open them). */
export function isMagnet(url: string): boolean {
  return /^magnet:\?/i.test(url);
}

export function hostOf(url: string): string {
  try {
    return new URL(url).hostname.toLowerCase();
  } catch {
    return "";
  }
}

/** "example.com" matches example.com and any subdomain of it. */
export function siteMatches(host: string, pattern: string): boolean {
  const p = pattern.trim().toLowerCase().replace(/^\*\./, "").replace(/^https?:\/\//, "").replace(/\/.*$/, "");
  return p !== "" && (host === p || host.endsWith(`.${p}`));
}

/** Extension of a file name or URL path, lower case, without the dot. */
export function extOf(nameOrUrl: string): string {
  let path = nameOrUrl;
  if (isHttp(nameOrUrl)) {
    try {
      path = decodeURIComponent(new URL(nameOrUrl).pathname);
    } catch {
      /* keep raw */
    }
  }
  const base = path.split(/[\\/]/).pop() ?? "";
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(dot + 1).toLowerCase() : "";
}

export function baseName(path: string | undefined): string | undefined {
  const b = path?.split(/[\\/]/).pop()?.trim();
  return b ? b : undefined;
}

export function shouldCapture(d: DownloadInfo, prefs: Prefs): boolean {
  if (!prefs.enabled) return false;
  const url = d.finalUrl || d.url;
  if (!isHttp(url)) return false; // blob:, data:, file: stay in the browser
  for (const h of [hostOf(url), hostOf(d.referrer ?? "")].filter(Boolean)) {
    if (prefs.denySites.some((p) => siteMatches(h, p))) return false;
  }
  if (prefs.allowSites.length > 0) {
    const hosts = [hostOf(url), hostOf(d.referrer ?? "")];
    if (!hosts.some((h) => h && prefs.allowSites.some((p) => siteMatches(h, p)))) return false;
  }
  if (prefs.fileTypes.length > 0) {
    const ext = extOf(d.filename ?? "") || extOf(url);
    if (!prefs.fileTypes.includes(ext)) return false;
  }
  const size = d.totalBytes ?? -1;
  if (size >= 0 && size < prefs.minSizeMB * 1024 * 1024) return false;
  return true;
}

/** `Cookie` header from cookie objects. */
export function cookieHeader(cookies: { name: string; value: string }[]): string | undefined {
  const h = cookies.map((c) => `${c.name}=${c.value}`).join("; ");
  return h || undefined;
}

export interface PageLink {
  url: string;
  text: string;
}

/** Links for "Download all links": http(s) only, de-duplicated, filtered by
 *  a text query (URL or link text) and optional extensions. */
export function filterLinks(links: PageLink[], query: string, types: string[]): PageLink[] {
  const q = query.trim().toLowerCase();
  const seen = new Set<string>();
  return links.filter((l) => {
    if (!isHttp(l.url) || seen.has(l.url)) return false;
    seen.add(l.url);
    if (q && !l.url.toLowerCase().includes(q) && !l.text.toLowerCase().includes(q)) return false;
    if (types.length > 0 && !types.includes(extOf(l.url))) return false;
    return true;
  });
}

export function parseList(text: string): string[] {
  return text
    .split(/[\s,]+/)
    .map((s) => s.trim().toLowerCase().replace(/^\./, ""))
    .filter(Boolean);
}

/**
 * What is sent to Ráfaga for a link. A magnet link carries no session: no
 * cookies, user agent or referer leave the browser with it.
 */
export function addRequest(
  url: string,
  opts: { referer?: string; fileName?: string; userAgent?: string; cookies?: string },
): { url: string; referer?: string; fileName?: string; userAgent?: string; cookies?: string } {
  if (!isHttp(url)) return { url };
  return {
    url,
    referer: opts.referer && isHttp(opts.referer) ? opts.referer : undefined,
    fileName: opts.fileName,
    userAgent: opts.userAgent,
    cookies: opts.cookies,
  };
}
