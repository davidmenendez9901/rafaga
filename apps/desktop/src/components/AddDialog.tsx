import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { api, isTelegramLink, magnetSource, type DataSaverPrefs, type TorrentSource } from "../api";
import { formatBytes } from "../format";
import { Modal } from "./Modal";

export function isHttpUrl(s: string): boolean {
  try {
    const u = new URL(s.trim());
    return u.protocol === "http:" || u.protocol === "https:";
  } catch {
    return false;
  }
}

const MIB = 1024 * 1024;

/** Why a download should be confirmed under the data saver, if at all. */
export function dataSaverWarning(
  size: number | null,
  prefs: DataSaverPrefs,
  usage: { today: number; month: number },
): "large" | "overCap" | null {
  if (!prefs.enabled || size == null) return null;
  const left = [
    prefs.dailyMb > 0 ? prefs.dailyMb * MIB - usage.today : Infinity,
    prefs.monthlyMb > 0 ? prefs.monthlyMb * MIB - usage.month : Infinity,
  ];
  if (size > Math.min(...left)) return "overCap";
  if (prefs.warnAboveMb > 0 && size > prefs.warnAboveMb * MIB) return "large";
  return null;
}

export function AddDialog(props: {
  initialUrl?: string;
  defaultDir: string;
  dataSaver?: DataSaverPrefs;
  onCancel: () => void;
  onAdd: (url: string, dir: string, name: string | undefined, start: boolean) => Promise<void>;
  /** A magnet link or .torrent file: continue in the torrent dialog. */
  onTorrent: (source: TorrentSource) => void;
}) {
  const { t, i18n } = useTranslation();
  const [url, setUrlRaw] = useState(props.initialUrl ?? "");
  const setUrl: typeof setUrlRaw = (v) => {
    setWarning(null);
    setUrlRaw(v);
  };
  const [dir, setDir] = useState(props.defaultDir);
  const [name, setName] = useState("");
  const [start, setStart] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** Shown once; submitting again means "download anyway". */
  const [warning, setWarning] = useState<string | null>(null);

  // Prefill from the clipboard when it holds a link (read in Rust: no
  // WebKit paste prompt).
  useEffect(() => {
    api
      .clipboardUrl()
      .then((s) => s && setUrl((u) => u || s))
      .catch(() => {});
  }, []);

  const submit = async () => {
    const magnet = magnetSource(url);
    if (magnet) {
      props.onTorrent(magnet);
      return;
    }
    if (isTelegramLink(url)) {
      setError(t("add.telegramSoon"));
      return;
    }
    if (!isHttpUrl(url)) {
      setError(t("add.invalid"));
      return;
    }
    setBusy(true);
    setError(null);
    if (props.dataSaver?.enabled && !warning) {
      try {
        const [info, usage] = await Promise.all([api.probeLink(url.trim()), api.getUsage()]);
        const why = dataSaverWarning(info.size, props.dataSaver, usage);
        if (why) {
          setWarning(t(`dataSaver.warn.${why}`, { size: formatBytes(info.size, i18n.language) }));
          setBusy(false);
          return;
        }
      } catch {
        // The probe failing is not a reason to block: add() reports real errors.
      }
    }
    try {
      await props.onAdd(url.trim(), dir, name.trim() || undefined, start);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <Modal title={t("add.title")} onClose={props.onCancel}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label>
          {t("add.url")}
          <input autoFocus value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" spellCheck={false} />
        </label>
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
        <label>
          {t("add.name")}
          <input value={name} onChange={(e) => setName(e.target.value)} spellCheck={false} />
        </label>
        <label className="check">
          <input type="checkbox" checked={start} onChange={(e) => setStart(e.target.checked)} />
          {t("add.startNow")}
        </label>
        {warning && <p className="warning-text">{warning}</p>}
        {error && <p className="error-text">{error}</p>}
        <div className="modal-actions">
          <button
            type="button"
            className="btn"
            onClick={async () => {
              const picked = await open({ filters: [{ name: "Torrent", extensions: ["torrent"] }] });
              if (typeof picked === "string") props.onTorrent({ kind: "file", path: picked });
            }}
          >
            {t("add.openTorrent")}
          </button>
          <span className="spacer" />
          <button type="button" className="btn" onClick={props.onCancel}>
            {t("actions.cancel")}
          </button>
          <button type="submit" className="btn primary" disabled={busy}>
            {warning ? t("dataSaver.anyway") : t("toolbar.add")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
