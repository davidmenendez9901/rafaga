// Pure formatting helpers (unit-tested).
const UNITS = ["B", "KB", "MB", "GB", "TB"];

export function formatBytes(n: number | null | undefined, locale = "en"): string {
  if (n == null || !Number.isFinite(n) || n < 0) return "—";
  let i = 0;
  let v = n;
  while (v >= 1024 && i < UNITS.length - 1) {
    v /= 1024;
    i++;
  }
  const digits = i === 0 || v >= 100 ? 0 : 1;
  return `${v.toLocaleString(locale, { maximumFractionDigits: digits, minimumFractionDigits: digits })} ${UNITS[i]}`;
}

export function formatSpeed(bytesPerSec: number | undefined, locale = "en"): string {
  if (!bytesPerSec || bytesPerSec <= 0) return "—";
  return `${formatBytes(bytesPerSec, locale)}/s`;
}

/** Remaining time as "1h 02m", "3m 05s" or "12s"; "—" when unknown. */
export function formatEta(remaining: number | null, bytesPerSec: number | undefined): string {
  if (remaining == null || !bytesPerSec || bytesPerSec <= 0) return "—";
  const s = Math.ceil(remaining / bytesPerSec);
  if (!Number.isFinite(s)) return "—";
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const pad = (x: number) => String(x).padStart(2, "0");
  if (h > 0) return `${h}h ${pad(m)}m`;
  if (m > 0) return `${m}m ${pad(sec)}s`;
  return `${sec}s`;
}

export function percent(done: number, total: number | null): number | null {
  if (!total || total <= 0) return null;
  return Math.min(100, (done / total) * 100);
}
