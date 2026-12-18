import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, type DataSaverPrefs, type UsageView } from "../api";
import { formatBytes } from "../format";

export function DataSaverFields(props: { prefs: DataSaverPrefs; onChange: (p: DataSaverPrefs) => void }) {
  const { t, i18n } = useTranslation();
  const [usage, setUsage] = useState<UsageView | null>(null);
  useEffect(() => {
    void api.getUsage().then(setUsage);
  }, []);
  const p = props.prefs;
  const set = <K extends keyof DataSaverPrefs>(k: K, v: DataSaverPrefs[K]) => props.onChange({ ...p, [k]: v });
  const num = (k: "dailyMb" | "monthlyMb" | "warnAboveMb", label: string) => (
    <label className="inline">
      <span>{t(label)}</span>
      <input
        type="number"
        min={0}
        className="narrow"
        value={p[k]}
        onChange={(e) => set(k, Math.max(0, Math.round(Number(e.target.value) || 0)))}
      />
      <span className="muted small">MB</span>
    </label>
  );
  return (
    <fieldset className="notify-prefs data-saver">
      <legend>{t("dataSaver.title")}</legend>
      <label className="check">
        <input type="checkbox" checked={p.enabled} onChange={(e) => set("enabled", e.target.checked)} />
        {t("dataSaver.enabled")}
      </label>
      {p.enabled && (
        <>
          {num("dailyMb", "dataSaver.daily")}
          {num("monthlyMb", "dataSaver.monthly")}
          {num("warnAboveMb", "dataSaver.warnAbove")}
          <label className="check">
            <input type="checkbox" checked={p.singleOnSlow} onChange={(e) => set("singleOnSlow", e.target.checked)} />
            {t("dataSaver.singleOnSlow")}
          </label>
          <span className="muted small">{t("dataSaver.zeroHint")}</span>
        </>
      )}
      {usage && (
        <p className="muted small">
          {t("dataSaver.used", {
            today: formatBytes(usage.today, i18n.language),
            month: formatBytes(usage.month, i18n.language),
          })}
        </p>
      )}
    </fieldset>
  );
}
