import { useTranslation } from "react-i18next";
import { CheckCircle2, CircleAlert, Download, Layers, Magnet } from "lucide-react";

export type Filter = "all" | "active" | "completed" | "failed" | "torrents";

const ITEMS: { id: Filter; icon: typeof Layers }[] = [
  { id: "all", icon: Layers },
  { id: "active", icon: Download },
  { id: "completed", icon: CheckCircle2 },
  { id: "failed", icon: CircleAlert },
  { id: "torrents", icon: Magnet },
];

export function Sidebar(props: { filter: Filter; counts: Record<Filter, number>; onChange: (f: Filter) => void }) {
  const { t } = useTranslation();
  return (
    <nav className="sidebar" aria-label="Filters">
      {ITEMS.map(({ id, icon: Icon }) => (
        <button
          key={id}
          className={`nav-item${props.filter === id ? " selected" : ""}`}
          aria-current={props.filter === id}
          onClick={() => props.onChange(id)}
        >
          <Icon size={16} aria-hidden />
          <span>{t(`nav.${id}`)}</span>
          <span className="count">{props.counts[id] || ""}</span>
        </button>
      ))}
    </nav>
  );
}
