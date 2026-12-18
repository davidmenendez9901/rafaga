import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, type SeedingPrefs } from "../api";

/** When completed torrents stop sharing (hidden in builds without torrents). */
export function SeedingFields(props: { prefs: SeedingPrefs; onChange: (p: SeedingPrefs) => void }) {
  const { t } = useTranslation();
  const [supported, setSupported] = useState(false);
  useEffect(() => {
    void api.torrentSupport().then(setSupported);
  }, []);
  if (!supported) return null;
  const p = props.prefs;
  const set = <K extends keyof SeedingPrefs>(k: K, v: SeedingPrefs[K]) => props.onChange({ ...p, [k]: v });
  const num = (k: "ratioPercent" | "minutes", label: string, hint: string) => (
    <label className="inline">
      <span>{t(label)}</span>
      <input
        type="number"
        min={0}
        step={k === "ratioPercent" ? 10 : 15}
        className="narrow"
        disabled={!p.enabled}
        value={p[k]}
        onChange={(e) => set(k, Math.max(0, Math.round(Number(e.target.value) || 0)))}
      />
      <span className="muted small">{t(hint)}</span>
    </label>
  );
  return (
    <fieldset className="notify-prefs">
      <legend>{t("torrent.seedTitle")}</legend>
      <label className="check">
        <input type="checkbox" checked={p.enabled} onChange={(e) => set("enabled", e.target.checked)} />
        {t("torrent.seedEnabled")}
      </label>
      {num("ratioPercent", "torrent.seedRatio", "torrent.seedRatioHint")}
      {num("minutes", "torrent.seedMinutes", "torrent.seedMinutesHint")}
    </fieldset>
  );
}
