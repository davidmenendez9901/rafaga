import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { api, CATEGORIES, CATEGORY_FOLDER, type Category, type LoginItem, type NotifyPrefs, type Settings } from "../api";
import { AboutFields } from "./AboutFields";
import { Modal } from "./Modal";
import { ScheduleEditor } from "./ScheduleEditor";
import { DataSaverFields } from "./DataSaverFields";
import { SeedingFields } from "./SeedingFields";

function UpdateFields(props: { auto: boolean; onAuto: (v: boolean) => void }) {
  const { t } = useTranslation();
  const [status, setStatus] = useState<string | null>(null);
  return (
    <div className="update-fields">
      <label className="check">
        <input type="checkbox" checked={props.auto} onChange={(e) => props.onAuto(e.target.checked)} />
        {t("update.auto")}
      </label>
      <button
        type="button"
        className="btn small"
        onClick={async () => {
          setStatus(t("update.checking"));
          try {
            const u = await api.checkUpdate();
            setStatus(u ? t("update.available", { version: u.version }) : t("update.upToDate"));
          } catch (e) {
            setStatus(String(e));
          }
        }}
      >
        {t("update.checkNow")}
      </button>
      {status && <span className="muted small">{status}</span>}
    </div>
  );
}

export function SettingsDialog(props: { settings: Settings; onCancel: () => void; onSave: (s: Settings) => Promise<void>; onSafari: () => void }) {
  const { t } = useTranslation();
  const [s, setS] = useState(props.settings);
  const [error, setError] = useState<string | null>(null);
  const [login, setLogin] = useState<LoginItem | null>(null);
  const [safari, setSafari] = useState(false);
  useEffect(() => {
    void api.getLoginItem().then(setLogin);
    void api.safariInfo().then((i) => setSafari(i.available));
  }, []);
  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => setS((x) => ({ ...x, [k]: v }));
  const catDir = (c: Category) => s.categoryDirs[c] || `${s.downloadDir.replace(/\/+$/, "")}/${CATEGORY_FOLDER[c]}`;
  const setCat = (c: Category, dir: string) => setS((x) => ({ ...x, categoryDirs: { ...x.categoryDirs, [c]: dir } }));
  const setN = <K extends keyof NotifyPrefs>(k: K, v: NotifyPrefs[K]) => setS((x) => ({ ...x, notify: { ...x.notify, [k]: v } }));
  const events: [keyof NotifyPrefs, string][] = [
    ["completed", "notif.completed"],
    ["failed", "notif.failed"],
    ["linkExpired", "notif.linkExpired"],
    ["fileChanged", "notif.fileChanged"],
    ["checksumMismatch", "notif.checksumMismatch"],
    ["lowDiskSpace", "notif.lowDiskSpace"],
    ["network", "settings.networkEvents"],
    ["queueFinished", "notif.queueFinished"],
    ["dataCap", "notif.dataCap"],
    ["update", "update.notif"],
  ];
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
          {t("settings.maxConcurrent")}: <strong>{s.maxConcurrent}</strong>
          <input type="range" min={1} max={10} value={s.maxConcurrent} onChange={(e) => set("maxConcurrent", Number(e.target.value))} />
          <span className="muted small">{t("settings.maxConcurrentHint")}</span>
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
        {login?.supported && (
          <label className="check">
            <input
              type="checkbox"
              checked={login.enabled || login.requiresApproval}
              onChange={async (e) => {
                try {
                  setLogin(await api.setLoginItem(e.target.checked));
                } catch (err) {
                  setError(String(err));
                }
              }}
            />
            {t("settings.openAtLogin")}
            {login.requiresApproval && (
              <button type="button" className="btn small" onClick={() => void api.openLoginItemsSettings()}>
                {t("settings.approveInSystem")}
              </button>
            )}
          </label>
        )}
        {safari && (
          <div className="check">
            {t("safari.settingsLabel")}
            <button type="button" className="btn small" onClick={props.onSafari}>
              {t("safari.setUp")}
            </button>
          </div>
        )}
        <label>
          {t("settings.speedLimit")}
          <div className="input-row">
            <input
              type="number"
              min={0}
              step={64}
              className="narrow"
              value={s.speedLimitKib}
              onChange={(e) => set("speedLimitKib", Math.max(0, Math.round(Number(e.target.value) || 0)))}
            />
            <span className="muted small">{t("settings.speedLimitHint")}</span>
          </div>
        </label>
        <UpdateFields auto={s.autoUpdate} onAuto={(v) => set("autoUpdate", v)} />
        <DataSaverFields prefs={s.dataSaver} onChange={(d) => set("dataSaver", d)} />
        <SeedingFields prefs={s.seeding} onChange={(v) => set("seeding", v)} />
        <ScheduleEditor entries={s.schedules} onChange={(e) => set("schedules", e)} />
        <label>
          {t("power.onQueueFinish")}
          <select value={s.onQueueFinish} onChange={(e) => set("onQueueFinish", e.target.value as Settings["onQueueFinish"])}>
            <option value="nothing">{t("power.nothing")}</option>
            <option value="sleep">{t("power.sleep")}</option>
            <option value="shutdown">{t("power.shutdown")}</option>
          </select>
          {s.onQueueFinish !== "nothing" && <span className="muted small">{t("power.oneShot")}</span>}
        </label>
        <label className="check">
          <input type="checkbox" checked={s.sortByType} onChange={(e) => set("sortByType", e.target.checked)} />
          {t("settings.sortByType")}
        </label>
        {s.sortByType && (
          <fieldset className="notify-prefs category-dirs">
            {CATEGORIES.map((c) => (
              <div key={c} className="input-row">
                <span className="cat-name">{t(`category.${c}`)}</span>
                <input value={catDir(c)} onChange={(e) => setCat(c, e.target.value)} spellCheck={false} aria-label={t(`category.${c}`)} />
                <button
                  type="button"
                  className="btn"
                  onClick={async () => {
                    const picked = await open({ directory: true, defaultPath: catDir(c) });
                    if (typeof picked === "string") setCat(c, picked);
                  }}
                >
                  {t("actions.choose")}
                </button>
              </div>
            ))}
            <span className="muted small">{t("settings.sortByTypeHint")}</span>
          </fieldset>
        )}
        <label className="check">
          <input type="checkbox" checked={s.watchClipboard} onChange={(e) => set("watchClipboard", e.target.checked)} />
          {t("settings.watchClipboard")}
        </label>
        <label className="check">
          <input type="checkbox" checked={s.notifications} onChange={(e) => set("notifications", e.target.checked)} />
          {t("settings.notifications")}
        </label>
        {s.notifications && (
          <fieldset className="notify-prefs">
            <legend>{t("settings.notifyHeading")}</legend>
            {events.map(([k, label]) => (
              <label key={k} className="check">
                <input type="checkbox" checked={s.notify[k] as boolean} onChange={(e) => setN(k, e.target.checked)} />
                {t(label)}
              </label>
            ))}
            <label className="check">
              <input type="checkbox" checked={s.notify.onlyInBackground} onChange={(e) => setN("onlyInBackground", e.target.checked)} />
              {t("settings.onlyInBackground")}
            </label>
            <label className="check">
              <input type="checkbox" checked={s.notify.groupCompleted} onChange={(e) => setN("groupCompleted", e.target.checked)} />
              {t("settings.groupCompleted")}
            </label>
            <label className="check">
              <input type="checkbox" checked={s.notify.quietHours} onChange={(e) => setN("quietHours", e.target.checked)} />
              {t("settings.quietHours")}
              <span className="muted">{t("settings.quietFrom")}</span>
              <input type="time" value={s.notify.quietStart} disabled={!s.notify.quietHours} onChange={(e) => setN("quietStart", e.target.value)} />
              <span className="muted">{t("settings.quietTo")}</span>
              <input type="time" value={s.notify.quietEnd} disabled={!s.notify.quietHours} onChange={(e) => setN("quietEnd", e.target.value)} />
            </label>
          </fieldset>
        )}
        <AboutFields />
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
