import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import type { Notice } from "../store";

export function NotificationCenter(props: { notices: Notice[]; onClear: () => void; onClose: () => void; onSelect: (id: number) => void }) {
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
          {props.notices.map((n, i) => (
            <li key={`${n.at}-${i}`} className={`notice notice-${n.key}`} onClick={() => props.onSelect(n.id)}>
              <div className="notice-title">{t(`notif.${n.key}`)}</div>
              <div className="notice-name">{n.name}</div>
              {n.detail && <div className="notice-detail">{n.detail}</div>}
              <time>{time.format(n.at)}</time>
            </li>
          ))}
        </ul>
      )}
    </aside>
  );
}
