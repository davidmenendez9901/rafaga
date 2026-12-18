import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { api, type TorrentPreview, type TorrentSource } from "../api";
import { formatBytes } from "../format";
import { Modal } from "./Modal";

/** Indices to send: `null` when every file is selected (the whole torrent). */
export function onlyFiles(selected: boolean[]): number[] | null {
  if (selected.every(Boolean)) return null;
  return selected.flatMap((on, i) => (on ? [i] : []));
}

export function selectedSize(preview: TorrentPreview, selected: boolean[]): number {
  return preview.files.reduce((sum, f, i) => (selected[i] ? sum + f.size : sum), 0);
}

export function TorrentDialog(props: {
  source: TorrentSource;
  defaultDir: string;
  onCancel: () => void;
  onAdded: (id: number) => void;
}) {
  const { t, i18n } = useTranslation();
  const [preview, setPreview] = useState<TorrentPreview | null>(null);
  const [selected, setSelected] = useState<boolean[]>([]);
  const [dir, setDir] = useState(props.defaultDir);
  const [start, setStart] = useState(true);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    void (async () => {
      if (!(await api.torrentSupport())) {
        if (live) {
          setError(t("torrent.unsupported"));
          setLoading(false);
        }
        return;
      }
      try {
        const p = await api.inspectTorrent(props.source);
        if (!live) return;
        setPreview(p);
        setSelected(p.files.map(() => true));
      } catch (e) {
        if (live) setError(String(e));
      } finally {
        if (live) setLoading(false);
      }
    })();
    return () => {
      live = false;
    };
  }, [props.source, t]);

  const size = useMemo(() => (preview ? selectedSize(preview, selected) : 0), [preview, selected]);
  const magnet = props.source.kind === "magnet";
  // A magnet can be added before (or without) its file list: files are then
  // fetched when it starts, and all are downloaded.
  const canAdd = !busy && (preview ? selected.some(Boolean) : magnet && error !== t("torrent.unsupported"));

  const add = async () => {
    if (preview && !selected.some(Boolean)) {
      setError(t("torrent.noneSelected"));
      return;
    }
    setBusy(true);
    try {
      const id = await api.addTorrent(props.source, dir, preview ? onlyFiles(selected) : null, start);
      props.onAdded(id);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <Modal title={t("torrent.title")} onClose={props.onCancel}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void add();
        }}
      >
        {preview && <p className="torrent-name">{preview.name}</p>}
        {loading && <p className="muted">{magnet ? t("torrent.loading") : "…"}</p>}
        {preview && (
          <fieldset className="torrent-files">
            <legend>
              {t("torrent.files")} · {t("torrent.selected", { size: formatBytes(size, i18n.language) })}
              <button type="button" className="link" onClick={() => setSelected(preview.files.map(() => true))}>
                {t("torrent.all")}
              </button>
              <button type="button" className="link" onClick={() => setSelected(preview.files.map(() => false))}>
                {t("torrent.none")}
              </button>
            </legend>
            <ul>
              {preview.files.map((f, i) => (
                <li key={f.path}>
                  <label className="check">
                    <input
                      type="checkbox"
                      checked={selected[i] ?? false}
                      onChange={(e) => setSelected((s) => s.map((v, j) => (j === i ? e.target.checked : v)))}
                    />
                    <span className="mono">{f.path}</span>
                    <span className="muted">{formatBytes(f.size, i18n.language)}</span>
                  </label>
                </li>
              ))}
            </ul>
          </fieldset>
        )}
        <label>
          {t("add.folder")}
          <div className="input-row">
            <input value={dir} onChange={(e) => setDir(e.target.value)} spellCheck={false} />
            <button
              type="button"
              className="btn"
              onClick={async () => {
                const picked = await open({ directory: true, defaultPath: dir });
                if (typeof picked === "string") setDir(picked);
              }}
            >
              {t("actions.choose")}
            </button>
          </div>
        </label>
        <label className="check">
          <input type="checkbox" checked={start} onChange={(e) => setStart(e.target.checked)} />
          {t("add.startNow")}
        </label>
        <p className="muted small">{t("torrent.privacy")}</p>
        {error && <p className="error-text">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="btn" onClick={props.onCancel}>
            {t("actions.cancel")}
          </button>
          <button type="submit" className="btn primary" disabled={!canAdd}>
            {preview ? t("toolbar.add") : t("torrent.addWithoutList")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
