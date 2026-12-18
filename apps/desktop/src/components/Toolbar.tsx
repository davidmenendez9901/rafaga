import { useTranslation } from "react-i18next";
import { Bell, Pause, Play, Plus, Settings } from "lucide-react";

export function Toolbar(props: {
  unread: number;
  onAdd: () => void;
  onPauseAll: () => void;
  onResumeAll: () => void;
  onNotifications: () => void;
  onSettings: () => void;
}) {
  const { t } = useTranslation();
  return (
    <header className="toolbar" data-tauri-drag-region>
      <div className="brand" data-tauri-drag-region>
        {t("app.name")}
      </div>
      <button className="btn primary" onClick={props.onAdd}>
        <Plus size={16} aria-hidden /> {t("toolbar.add")}
      </button>
      <button className="btn" onClick={props.onPauseAll}>
        <Pause size={16} aria-hidden /> {t("toolbar.pauseAll")}
      </button>
      <button className="btn" onClick={props.onResumeAll}>
        <Play size={16} aria-hidden /> {t("toolbar.resumeAll")}
      </button>
      <div className="spacer" data-tauri-drag-region />
      <button className="icon-btn" title={t("toolbar.notifications")} aria-label={t("toolbar.notifications")} onClick={props.onNotifications}>
        <Bell size={18} aria-hidden />
        {props.unread > 0 && <span className="badge">{props.unread > 99 ? "99+" : props.unread}</span>}
      </button>
      <button className="icon-btn" title={t("toolbar.settings")} aria-label={t("toolbar.settings")} onClick={props.onSettings}>
        <Settings size={18} aria-hidden />
      </button>
    </header>
  );
}
