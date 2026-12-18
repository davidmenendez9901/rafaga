import { useTranslation } from "react-i18next";
import { CircleStop, ExternalLink, FolderOpen, Link, Pause, Play, RotateCcw, Trash2 } from "lucide-react";
import type { DownloadView, Priority } from "../api";
import type { Live } from "../store";
import { formatBytes, formatSpeed } from "../format";
import { SegmentMap } from "./SegmentMap";

export function Inspector(props: {
  download: DownloadView | null;
  live: Live | undefined;
  onStart: (id: number) => void;
  onPause: (id: number) => void;
  onRemove: (id: number, deleteFile: boolean) => void;
  onOpen: (id: number) => void;
  onShow: (id: number) => void;
  onRestart: (id: number) => void;
  onNewLink: (d: DownloadView) => void;
  onPriority: (id: number, p: Priority) => void;
  onLimit: (id: number, kib: number) => void;
  onStopSeeding: (id: number) => void;
}) {
  const { t, i18n } = useTranslation();
  const d = props.download;
  if (!d) {
    return (
      <aside className="inspector empty">
        <p>{t("inspector.none")}</p>
      </aside>
    );
  }
  const running = d.status === "downloading" || d.status === "queued";
  // No byte ranges to restart or links to replace: the swarm has the data.
  const torrent = d.kind === "torrent";
  return (
    <aside className="inspector">
      <h2 title={d.fileName}>{d.fileName}</h2>
      <div className="actions">
        {d.status === "completed" ? (
          <button className="btn" onClick={() => props.onOpen(d.id)}>
            <ExternalLink size={14} aria-hidden /> {t("actions.open")}
          </button>
        ) : running ? (
          <button className="btn" onClick={() => props.onPause(d.id)}>
            <Pause size={14} aria-hidden /> {t("actions.pause")}
          </button>
        ) : (
          <button className="btn" onClick={() => props.onStart(d.id)}>
            <Play size={14} aria-hidden /> {d.status === "failed" ? t("actions.retry") : t("actions.start")}
          </button>
        )}
        <button className="btn" onClick={() => props.onShow(d.id)}>
          <FolderOpen size={14} aria-hidden /> {t("actions.showInFolder")}
        </button>
        {torrent && d.seeding && (
          <button className="btn" onClick={() => props.onStopSeeding(d.id)}>
            <CircleStop size={14} aria-hidden /> {t("torrent.stopSeeding")}
          </button>
        )}
        {d.status === "failed" && !torrent && (
          <button className="btn" onClick={() => props.onRestart(d.id)}>
            <RotateCcw size={14} aria-hidden /> {t("actions.restart")}
          </button>
        )}
        {d.status !== "completed" && !torrent && (
          <button className="btn" onClick={() => props.onNewLink(d)}>
            <Link size={14} aria-hidden /> {t("actions.newLink")}
          </button>
        )}
      </div>
      <h3>{torrent ? t("inspector.progress") : t("inspector.segments")}</h3>
      <SegmentMap segments={d.segments} total={d.totalSize} />
      <dl>
        {running && (
          <>
            <dt>{torrent ? t("inspector.peers") : t("inspector.connections")}</dt>
            <dd>{props.live?.connections ?? "—"}</dd>
          </>
        )}
        {d.status !== "completed" && (
          <>
            <dt>
              <label htmlFor="priority">{t("inspector.priority")}</label>
            </dt>
            <dd>
              <select
                id="priority"
                value={d.priority}
                onChange={(e) => props.onPriority(d.id, e.target.value as Priority)}
              >
                <option value="high">{t("priority.high")}</option>
                <option value="normal">{t("priority.normal")}</option>
                <option value="low">{t("priority.low")}</option>
              </select>
            </dd>
            <dt>
              <label htmlFor="limit">{t("inspector.limit")}</label>
            </dt>
            <dd>
              <input
                id="limit"
                key={`${d.id}-${d.speedLimit}`}
                type="number"
                min={0}
                step={64}
                className="narrow"
                defaultValue={Math.round(d.speedLimit / 1024)}
                onBlur={(e) => {
                  const kib = Math.max(0, Math.round(Number(e.target.value) || 0));
                  if (kib * 1024 !== d.speedLimit) props.onLimit(d.id, kib);
                }}
              />{" "}
              <span className="muted small">{t("inspector.limitHint")}</span>
            </dd>
          </>
        )}
        {torrent && d.status === "completed" && (
          <>
            <dt>{t("torrent.uploaded")}</dt>
            <dd>
              {formatBytes(d.uploaded, i18n.language)}
              {d.totalSize ? ` · ${t("torrent.ratio")} ${(d.uploaded / d.totalSize).toLocaleString(i18n.language, { maximumFractionDigits: 2 })}` : ""}
              {d.seeding && <span className="muted small"> · {t("torrent.seeding")}</span>}
            </dd>
            {d.seeding && props.live && (
              <>
                <dt>{t("torrent.uploadSpeed")}</dt>
                <dd>{formatSpeed(props.live.speed, i18n.language)}</dd>
                <dt>{t("inspector.peers")}</dt>
                <dd>{props.live.connections}</dd>
              </>
            )}
          </>
        )}
        <dt>{t("inspector.url")}</dt>
        <dd className="mono">{d.url}</dd>
        <dt>{t("inspector.path")}</dt>
        <dd className="mono">{d.filePath}</dd>
        {d.error && (
          <>
            <dt>{t("inspector.error")}</dt>
            <dd className="error-text">{d.error}</dd>
          </>
        )}
      </dl>
      <div className="actions danger-zone">
        <button className="btn" onClick={() => props.onRemove(d.id, false)}>
          <Trash2 size={14} aria-hidden /> {t("actions.remove")}
        </button>
        <button className="btn danger" onClick={() => props.onRemove(d.id, true)}>
          {t("actions.removeWithFile")}
        </button>
      </div>
    </aside>
  );
}
