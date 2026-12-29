import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, ChevronRight, ExternalLink, FolderOpen } from "lucide-react";
import { api, type TorrentFileState, type TorrentFilesView } from "../api";
import { formatBytes } from "../format";

/** Files grouped by their top folder ("" = files at the torrent's root). */
export interface FileGroup {
  name: string;
  files: (TorrentFileState & { label: string })[];
}

const byName = (a: string, b: string) => a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" });

/** Groups files by their first folder, in natural name order (Season 2 before Season 10). */
export function groupFiles(files: TorrentFileState[]): FileGroup[] {
  const groups = new Map<string, FileGroup>();
  for (const f of files) {
    const parts = f.path.split("/");
    const name = parts.length > 1 ? parts[0] : "";
    const label = parts.length > 1 ? parts.slice(1).join("/") : f.path;
    let g = groups.get(name);
    if (!g) {
      g = { name, files: [] };
      groups.set(name, g);
    }
    g.files.push({ ...f, label });
  }
  const out = [...groups.values()].sort((a, b) => (a.name === "" ? -1 : b.name === "" ? 1 : byName(a.name, b.name)));
  for (const g of out) g.files.sort((a, b) => byName(a.label, b.label));
  return out;
}

/** A selected file that is complete cannot be skipped. */
export function isComplete(f: TorrentFileState): boolean {
  return f.size === 0 || f.done >= f.size;
}

/** Files whose selection differs between the saved state and the draft. */
export function changes(files: TorrentFileState[], draft: Set<number>): number {
  return files.filter((f) => f.selected !== draft.has(f.index)).length;
}

const POLL_MS = 1500;

/** The files of a torrent under its row: progress per file, skip/include, open, in order. */
export function TorrentFiles(props: { id: number; onChanged: () => void }) {
  const { t, i18n } = useTranslation();
  const [data, setData] = useState<TorrentFilesView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<Set<number> | null>(null);
  const [open, setOpen] = useState<Set<string> | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);

  const load = () =>
    api
      .torrentFiles(props.id)
      .then((d) => {
        setData(d);
        setError(null);
      })
      .catch((e: unknown) => setError(String(e)));

  useEffect(() => {
    load();
    const timer = setInterval(() => {
      if (!busyRef.current && document.visibilityState === "visible") load();
    }, POLL_MS);
    return () => clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.id]);

  if (!data) {
    return <div className="tfiles muted small">{error ?? t("files.loading")}</div>;
  }
  if (!data.known) {
    return <div className="tfiles muted small">{t("files.notKnown")}</div>;
  }

  const groups = groupFiles(data.files);
  // Few files or one folder: everything open; a season pack starts folded.
  const openGroups = open ?? new Set(groups.length <= 1 || data.files.length <= 40 ? groups.map((g) => g.name) : []);
  const chosen = draft ?? new Set(data.files.filter((f) => f.selected).map((f) => f.index));
  const changed = draft ? changes(data.files, draft) : 0;
  const lang = i18n.language;

  const toggle = (indices: number[], on: boolean) => {
    const next = new Set(chosen);
    for (const i of indices) {
      const f = data.files[i];
      // Downloaded files stay.
      if (!on && f.selected && isComplete(f)) continue;
      if (on) next.add(i);
      else next.delete(i);
    }
    setDraft(next);
  };

  const act = async (p: Promise<unknown>) => {
    busyRef.current = true;
    setBusy(true);
    try {
      await p;
      setDraft(null);
      await load();
      props.onChanged();
    } catch (e) {
      setError(String(e));
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  };

  const total = data.files.filter((f) => chosen.has(f.index)).reduce((s, f) => s + f.size, 0);

  return (
    <div className="tfiles" onClick={(e) => e.stopPropagation()}>
      <div className="tfiles-bar">
        <span className="muted small">
          {t("files.summary", { chosen: chosen.size, count: data.files.length, size: formatBytes(total, lang) })}
        </span>
        <label className="tfiles-order small" title={t("files.inOrderHint")}>
          <input
            type="checkbox"
            checked={data.inOrder}
            disabled={busy}
            onChange={(e) => act(api.setTorrentInOrder(props.id, e.target.checked))}
          />
          {t("files.inOrder")}
        </label>
        {changed > 0 && (
          <span className="tfiles-apply">
            <button className="btn small" disabled={busy} onClick={() => setDraft(null)}>
              {t("files.discard")}
            </button>
            <button
              className="btn small primary"
              disabled={busy || chosen.size === 0}
              onClick={() => act(api.setTorrentFiles(props.id, [...chosen]))}
            >
              {t("files.apply", { count: changed })}
            </button>
          </span>
        )}
      </div>
      {error && <div className="error-text small tfiles-error">{error}</div>}
      {changed > 0 && <div className="muted small tfiles-hint">{t("files.moveHint")}</div>}
      <ul className="tfiles-list">
        {groups.map((g) => {
          const isOpen = g.name === "" || openGroups.has(g.name);
          const on = g.files.filter((f) => chosen.has(f.index));
          const size = g.files.reduce((s, f) => s + f.size, 0);
          const done = g.files.filter((f) => f.selected).reduce((s, f) => s + f.done, 0);
          const wanted = g.files.filter((f) => f.selected).reduce((s, f) => s + f.size, 0);
          const allDone = g.files.every((f) => f.selected && isComplete(f));
          return (
            <li key={g.name || "/"}>
              {g.name !== "" && (
                <div className={`tfile tgroup${allDone ? " complete" : ""}`}>
                  <button
                    className="icon-btn tiny"
                    aria-label={isOpen ? t("files.fold") : t("files.unfold")}
                    aria-expanded={isOpen}
                    onClick={() => {
                      const next = new Set(openGroups);
                      if (isOpen) next.delete(g.name);
                      else next.add(g.name);
                      setOpen(next);
                    }}
                  >
                    {isOpen ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                  </button>
                  <TriCheck
                    checked={on.length === g.files.length}
                    mixed={on.length > 0 && on.length < g.files.length}
                    disabled={busy || allDone}
                    label={g.name}
                    onChange={(v) => toggle(g.files.map((f) => f.index), v)}
                  />
                  <span className="tfile-name" title={`${g.name} · ${t("files.count", { count: g.files.length })}`}>
                    {g.name} <span className="muted tgroup-count">{g.files.length}</span>
                  </span>
                  <span className="tfile-meta muted">{formatBytes(size, lang)}</span>
                  <Bar done={done} size={wanted} skipped={wanted === 0} />
                  <span className="tfile-state muted">
                    {wanted === 0 ? t("files.skipped") : allDone ? t("files.complete") : pctText(done, wanted)}
                  </span>
                  <span className="tfile-actions" />
                </div>
              )}
              {isOpen && (
                <ul className={g.name !== "" ? "tfiles-nested" : undefined}>
                  {g.files.map((f) => {
                    const isOn = chosen.has(f.index);
                    const complete = f.selected && isComplete(f);
                    return (
                      <li key={f.index} className={`tfile${isOn ? "" : " skipped"}${complete ? " complete" : ""}`}>
                        <input
                          type="checkbox"
                          checked={isOn}
                          disabled={busy || (complete && isOn)}
                          title={complete ? t("files.cannotSkip") : undefined}
                          aria-label={f.label}
                          onChange={(e) => toggle([f.index], e.target.checked)}
                        />
                        <span className="tfile-name" title={f.path}>
                          {f.label}
                        </span>
                        <span className="tfile-meta muted">{formatBytes(f.size, lang)}</span>
                        <Bar done={f.done} size={f.size} skipped={!f.selected} />
                        <span className="tfile-state muted">
                          {!f.selected ? t("files.skipped") : complete ? t("files.complete") : pctText(f.done, f.size)}
                        </span>
                        <span className="tfile-actions">
                          {complete && (
                            <>
                              <button
                                className="icon-btn tiny"
                                aria-label={t("actions.open")}
                                title={t("actions.open")}
                                onClick={() => api.openTorrentFile(props.id, f.index, false).catch((e: unknown) => setError(String(e)))}
                              >
                                <ExternalLink size={13} />
                              </button>
                              <button
                                className="icon-btn tiny"
                                aria-label={t("actions.showInFolder")}
                                title={t("actions.showInFolder")}
                                onClick={() => api.openTorrentFile(props.id, f.index, true).catch((e: unknown) => setError(String(e)))}
                              >
                                <FolderOpen size={13} />
                              </button>
                            </>
                          )}
                        </span>
                      </li>
                    );
                  })}
                </ul>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function pctText(done: number, size: number): string {
  if (size <= 0) return "100 %";
  return `${Math.floor((done / size) * 100)} %`;
}

function Bar(props: { done: number; size: number; skipped: boolean }) {
  const pct = props.size > 0 ? Math.min(100, (props.done / props.size) * 100) : 100;
  return (
    <div className={`progress tfile-bar${props.skipped ? " skipped" : ""}`} aria-hidden>
      <div className="progress-fill" style={{ width: `${props.skipped ? 0 : pct}%` }} />
    </div>
  );
}

function TriCheck(props: { checked: boolean; mixed: boolean; disabled: boolean; label: string; onChange: (on: boolean) => void }) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = props.mixed;
  }, [props.mixed]);
  return (
    <input
      ref={ref}
      type="checkbox"
      checked={props.checked}
      disabled={props.disabled}
      aria-label={props.label}
      aria-checked={props.mixed ? "mixed" : props.checked}
      // A mixed folder becomes fully included.
      onChange={() => props.onChange(props.mixed ? true : !props.checked)}
    />
  );
}
