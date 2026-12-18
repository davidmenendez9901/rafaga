import { useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import type { Settings } from "../api";
import { Modal } from "./Modal";

export function SettingsDialog(props: { settings: Settings; onCancel: () => void; onSave: (s: Settings) => Promise<void> }) {
  const { t } = useTranslation();
  const [s, setS] = useState(props.settings);
  const [error, setError] = useState<string | null>(null);
  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => setS((x) => ({ ...x, [k]: v }));
  return (
    <Modal title={t("settings.title")} onClose={props.onCancel}>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          try {
            await props.onSave(s);
          } catch (err) {
            setError(String(err));
          }
        }}
      >
        <label>
          {t("settings.folder")}
          <div className="input-row">
            <input value={s.downloadDir} onChange={(e) => set("downloadDir", e.target.value)} spellCheck={false} />
            <button
              type="button"
              className="btn"
              onClick={async () => {
                const picked = await open({ directory: true, defaultPath: s.downloadDir });
                if (typeof picked === "string") set("downloadDir", picked);
              }}
            >
              {t("actions.choose")}
            </button>
          </div>
        </label>
        <label>
          {t("settings.connections")}: <strong>{s.connections}</strong>
          <input type="range" min={1} max={16} value={s.connections} onChange={(e) => set("connections", Number(e.target.value))} />
          <span className="muted small">{t("settings.connectionsHint")}</span>
        </label>
        <label>
          {t("settings.theme")}
          <select value={s.theme} onChange={(e) => set("theme", e.target.value as Settings["theme"])}>
            <option value="system">{t("settings.themeSystem")}</option>
            <option value="light">{t("settings.themeLight")}</option>
            <option value="dark">{t("settings.themeDark")}</option>
          </select>
        </label>
        <label>
          {t("settings.language")}
          <select value={s.language} onChange={(e) => set("language", e.target.value as Settings["language"])}>
            <option value="">{t("settings.languageSystem")}</option>
            <option value="es">Español</option>
            <option value="en">English</option>
          </select>
        </label>
        <label className="check">
          <input type="checkbox" checked={s.notifications} onChange={(e) => set("notifications", e.target.checked)} />
          {t("settings.notifications")}
        </label>
        {error && <p className="error-text">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="btn" onClick={props.onCancel}>
            {t("actions.cancel")}
          </button>
          <button type="submit" className="btn primary">
            {t("actions.save")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
