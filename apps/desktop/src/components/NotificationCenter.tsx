import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import type { Notice } from "../store";

/** Buttons per notice kind, matching the native notification actions (§6b). */
export const NOTICE_ACTIONS: Record<string, string[]> = {
  completed: ["open", "show"],
  failed: ["retry"],
  checksumMismatch: ["retry"],
  linkExpired: ["newLink"],
  fileChanged: ["restart", "delete"],
  lowDiskSpace: ["show"],
};

export function NotificationCenter(props: {
  notices: Notice[];
  onClear: () => void;
  onClose: () => void;
  onSelect: (id: number) => void;
  onAction: (n: Notice, action: string) => void;
  exists: (id: number) => boolean;
}) {
  const { t, i18n } = useTranslation();
  const time = new Intl.DateTimeFormat(i18n.language, { dateStyle: "short", timeStyle: "short" });
  return (
    <aside className="notices" aria-label={t("notif.title")}>
      <header>
        <h2>{t("notif.title")}</h2>
        <button className="btn small" onClick={props.onClear}>
          {t("notif.clear")}
        </button>
        <button className="icon-btn" aria-label={t("actions.close")} onClick={props.onClose}>
          <X size={16} />
        </button>
      </header>
      {props.notices.length === 0 ? (
        <p className="muted">{t("notif.empty")}</p>
      ) : (
        <ul>
          {props.notices.map((n, i) => {
            const alive = props.exists(n.id);
            return (
              <li key={`${n.at}-${i}`} className={`notice notice-${n.key}`} onClick={() => alive && props.onSelect(n.id)}>
                <div className="notice-title">{t(`notif.${n.key}`)}</div>
                <div className="notice-name">{n.name}</div>
                {n.counts && <div className="notice-name">{t("notif.queueSummary", n.counts)}</div>}
                {n.detail && <div className="notice-detail">{n.detail}</div>}
                <time>{time.format(n.at)}</time>
                {alive && (NOTICE_ACTIONS[n.key] ?? []).length > 0 && (
                  <div className="notice-actions">
                    {NOTICE_ACTIONS[n.key].map((a) => (
                      <button
                        key={a}
                        className="btn small"
                        onClick={(e) => {
                          e.stopPropagation();
                          props.onAction(n, a);
                        }}
                      >
                        {t(`actions.${a}`)}
                      </button>
                    ))}
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </aside>
  );
}
