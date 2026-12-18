import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { DownloadView } from "../api";
import { isHttpUrl } from "./AddDialog";
import { Modal } from "./Modal";

export function RefreshDialog(props: { download: DownloadView; onCancel: () => void; onSubmit: (url: string) => Promise<void> }) {
  const { t } = useTranslation();
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  return (
    <Modal title={t("refresh.title")} onClose={props.onCancel}>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          if (!isHttpUrl(url)) return setError(t("add.invalid"));
          try {
            await props.onSubmit(url.trim());
          } catch (err) {
            setError(String(err));
          }
        }}
      >
        <p className="muted">{t("refresh.hint")}</p>
        <p className="mono small">{props.download.fileName}</p>
        <label>
          {t("add.url")}
          <input autoFocus value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" spellCheck={false} />
        </label>
        {error && <p className="error-text">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="btn" onClick={props.onCancel}>
            {t("actions.cancel")}
          </button>
          <button type="submit" className="btn primary">
            {t("actions.start")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
