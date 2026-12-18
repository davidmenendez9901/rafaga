import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { Modal } from "./Modal";

export function isHttpUrl(s: string): boolean {
  try {
    const u = new URL(s.trim());
    return u.protocol === "http:" || u.protocol === "https:";
  } catch {
    return false;
  }
}

export function AddDialog(props: {
  defaultDir: string;
  onCancel: () => void;
  onAdd: (url: string, dir: string, name: string | undefined, start: boolean) => Promise<void>;
}) {
  const { t } = useTranslation();
  const [url, setUrl] = useState("");
  const [dir, setDir] = useState(props.defaultDir);
  const [name, setName] = useState("");
  const [start, setStart] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Prefill from the clipboard when it holds a link.
  useEffect(() => {
    navigator.clipboard
      ?.readText()
      .then((s) => isHttpUrl(s) && setUrl((u) => u || s.trim()))
      .catch(() => {});
  }, []);

  const submit = async () => {
    if (!isHttpUrl(url)) {
      setError(t("add.invalid"));
      return;
    }
    setBusy(true);
    setError(null);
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
        {error && <p className="error-text">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="btn" onClick={props.onCancel}>
            {t("actions.cancel")}
          </button>
          <button type="submit" className="btn primary" disabled={busy}>
            {t("toolbar.add")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
