import { useTranslation } from "react-i18next";
import { Pause, Play } from "lucide-react";
import type { DownloadView } from "../api";
import { formatBytes, formatEta, formatSpeed, percent } from "../format";
import type { Live } from "../store";

export function DownloadList(props: {
  downloads: DownloadView[];
  live: Record<number, Live>;
  selected: number | null;
  onSelect: (id: number) => void;
  onStart: (id: number) => void;
  onPause: (id: number) => void;
}) {
  const { t, i18n } = useTranslation();
  if (props.downloads.length === 0) {
    return (
      <main className="list empty">
        <p>{t("list.empty")}</p>
      </main>
    );
  }
  return (
    <main className="list" role="listbox" aria-label="Downloads">
      {props.downloads.map((d) => {
        const live = props.live[d.id];
        const pct = percent(d.downloaded, d.totalSize);
        const remaining = d.totalSize != null ? d.totalSize - d.downloaded : null;
        const running = d.status === "downloading";
        return (
          <div
            key={d.id}
            role="option"
            aria-selected={props.selected === d.id}
            className={`row status-${d.status}${props.selected === d.id ? " selected" : ""}`}
            onClick={() => props.onSelect(d.id)}
          >
            <div className="row-main">
              <div className="row-title" title={d.fileName}>
                {d.fileName}
              </div>
              <div className="progress" aria-hidden>
                <div className="progress-fill" style={{ width: `${pct ?? 0}%` }} />
              </div>
              <div className="row-meta">
                <span>
                  {formatBytes(d.downloaded, i18n.language)} / {formatBytes(d.totalSize, i18n.language)}
                  {pct != null && ` · ${pct.toFixed(1)}%`}
                </span>
                {running && <span>{formatSpeed(live?.speed, i18n.language)}</span>}
                {running && <span>{formatEta(remaining, live?.speed)}</span>}
                <span className="status-label">{t(`status.${d.status}`)}</span>
              </div>
            </div>
            {d.status !== "completed" && (
              <button
                className="icon-btn"
                aria-label={running ? t("actions.pause") : t("actions.start")}
                title={running ? t("actions.pause") : t("actions.start")}
                onClick={(e) => {
                  e.stopPropagation();
                  if (running) props.onPause(d.id);
                  else props.onStart(d.id);
                }}
              >
                {running ? <Pause size={16} /> : <Play size={16} />}
              </button>
            )}
          </div>
        );
      })}
    </main>
  );
}
