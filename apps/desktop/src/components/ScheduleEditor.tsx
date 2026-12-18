import { useTranslation } from "react-i18next";
import { Trash2 } from "lucide-react";
import type { ScheduleEntry } from "../api";

const pad = (n: number) => String(n).padStart(2, "0");
const toHHMM = (m: number) => `${pad(Math.floor(m / 60))}:${pad(m % 60)}`;
const fromHHMM = (s: string) => {
  const [h, m] = s.split(":").map(Number);
  return Number.isFinite(h) && Number.isFinite(m) ? h * 60 + m : 0;
};

/** Monday-first weekday letters in the UI language. */
function dayNames(lang: string): string[] {
  const fmt = new Intl.DateTimeFormat(lang, { weekday: "short" });
  // 2024-01-01 was a Monday.
  return Array.from({ length: 7 }, (_, i) => fmt.format(new Date(2024, 0, 1 + i)));
}

export function ScheduleEditor(props: { entries: ScheduleEntry[]; onChange: (e: ScheduleEntry[]) => void }) {
  const { t, i18n } = useTranslation();
  const days = dayNames(i18n.language);
  const update = (i: number, patch: Partial<ScheduleEntry>) =>
    props.onChange(props.entries.map((e, j) => (j === i ? { ...e, ...patch } : e)));
  return (
    <fieldset className="notify-prefs schedules">
      <legend>{t("schedule.title")}</legend>
      {props.entries.length === 0 && <p className="muted small">{t("schedule.none")}</p>}
      {props.entries.map((e, i) => (
        <div key={i} className="schedule-row">
          <input type="checkbox" checked={e.enabled} aria-label={t("schedule.enabled")} onChange={(x) => update(i, { enabled: x.target.checked })} />
          <select value={e.action} aria-label={t("schedule.action")} onChange={(x) => update(i, { action: x.target.value as ScheduleEntry["action"] })}>
            <option value="start">{t("schedule.start")}</option>
            <option value="pause">{t("schedule.pause")}</option>
          </select>
          <input type="time" value={toHHMM(e.minute)} aria-label={t("schedule.time")} onChange={(x) => update(i, { minute: fromHHMM(x.target.value) })} />
          <span className="days">
            {days.map((d, k) => (
              <button
                type="button"
                key={k}
                className={`day${e.days[k] ? " on" : ""}`}
                aria-pressed={e.days[k]}
                onClick={() => update(i, { days: e.days.map((v, j) => (j === k ? !v : v)) })}
              >
                {d}
              </button>
            ))}
          </span>
          <button type="button" className="icon-btn" aria-label={t("schedule.remove")} onClick={() => props.onChange(props.entries.filter((_, j) => j !== i))}>
            <Trash2 size={14} />
          </button>
        </div>
      ))}
      <button
        type="button"
        className="btn small"
        onClick={() =>
          props.onChange([...props.entries, { enabled: true, action: "start", days: [true, true, true, true, true, true, true], minute: 120 }])
        }
      >
        {t("schedule.add")}
      </button>
      <span className="muted small">{t("schedule.hint")}</span>
    </fieldset>
  );
}
