import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, ChevronRight, Pause, Play } from "lucide-react";
import type { DownloadView } from "../api";
import { formatBytes, formatEta, formatSpeed, percent } from "../format";
import type { Live } from "../store";
import { TorrentFiles } from "./TorrentFiles";

export function DownloadList(props: {
  downloads: DownloadView[];
  live: Record<number, Live>;
  selected: number | null;
  onSelect: (id: number) => void;
  onStart: (id: number) => void;
  onPause: (id: number) => void;
  /** New order of the shown downloads (drag-to-reorder). */
  onReorder: (ids: number[]) => void;
  /** A torrent's file selection changed (sizes and status may too). */
  onFilesChanged: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [dragId, setDragId] = useState<number | null>(null);
  const [overId, setOverId] = useState<number | null>(null);
  // Torrents showing their files under the row.
  const [expanded, setExpanded] = useState<Set<number>>(new Set());
  const toggleFiles = (id: number) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  const drop = (target: number) => {
    if (dragId == null || dragId === target) return;
    const ids = props.downloads.map((x) => x.id).filter((x) => x !== dragId);
    ids.splice(ids.indexOf(target), 0, dragId);
    props.onReorder(ids);
  };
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
        const active = running || d.status === "queued";
        const isTorrent = d.kind === "torrent";
        const showFiles = isTorrent && expanded.has(d.id);
        return (
          <div key={d.id} role="presentation" className={showFiles ? "row-group expanded" : "row-group"}>
            <div
              role="option"
              aria-selected={props.selected === d.id}
              className={`row status-${d.status}${props.selected === d.id ? " selected" : ""}${overId === d.id && dragId !== d.id ? " drop-before" : ""}`}
              onClick={() => props.onSelect(d.id)}
              draggable
              onDragStart={(e) => {
                // Own type only: the window-level link drop ignores it.
                e.dataTransfer.setData("application/x-rafaga-id", String(d.id));
                e.dataTransfer.effectAllowed = "move";
                setDragId(d.id);
              }}
              onDragOver={(e) => {
                if (dragId == null) return;
                e.preventDefault();
                e.stopPropagation();
                setOverId(d.id);
              }}
              onDrop={(e) => {
                if (dragId == null) return;
                e.preventDefault();
                e.stopPropagation();
                drop(d.id);
                setDragId(null);
                setOverId(null);
              }}
              onDragEnd={() => {
                setDragId(null);
                setOverId(null);
              }}
            >
              {isTorrent && (
                <button
                  className="icon-btn disclosure"
                  aria-label={showFiles ? t("files.hide") : t("files.show")}
                  title={showFiles ? t("files.hide") : t("files.show")}
                  aria-expanded={showFiles}
                  onClick={(e) => {
                    e.stopPropagation();
                    toggleFiles(d.id);
                  }}
                >
                  {showFiles ? <ChevronDown size={16} /> : <ChevronRight size={16} />}
                </button>
              )}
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
                  <span className="status-label">
                    {d.seeding ? t("torrent.seeding") : t(`status.${d.status}`)}
                  </span>
                </div>
              </div>
              {d.status !== "completed" && (
                <button
                  className="icon-btn"
                  aria-label={active ? t("actions.pause") : t("actions.start")}
                  title={active ? t("actions.pause") : t("actions.start")}
                  onClick={(e) => {
                    e.stopPropagation();
                    if (active) props.onPause(d.id);
                    else props.onStart(d.id);
                  }}
                >
                  {active ? <Pause size={16} /> : <Play size={16} />}
                </button>
              )}
            </div>
            {showFiles && <TorrentFiles id={d.id} onChanged={props.onFilesChanged} />}
          </div>
        );
      })}
    </main>
  );
}
