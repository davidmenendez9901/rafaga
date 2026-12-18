import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, onFocus, type DownloadView, type Settings } from "./api";
import { systemLanguage } from "./i18n";
import { useDownloads } from "./store";
import { Sidebar, type Filter } from "./components/Sidebar";
import { Toolbar } from "./components/Toolbar";
import { DownloadList } from "./components/DownloadList";
import { Inspector } from "./components/Inspector";
import { AddDialog } from "./components/AddDialog";
import { RefreshDialog } from "./components/RefreshDialog";
import { SettingsDialog } from "./components/SettingsDialog";
import { NotificationCenter } from "./components/NotificationCenter";

type Dialog = { kind: "add" } | { kind: "settings" } | { kind: "refresh"; download: DownloadView } | null;

export function matches(d: DownloadView, f: Filter): boolean {
  switch (f) {
    case "all":
      return true;
    case "active":
      return d.status === "downloading" || d.status === "queued" || d.status === "paused";
    case "completed":
      return d.status === "completed";
    case "failed":
      return d.status === "failed";
  }
}

export default function App() {
  const { i18n } = useTranslation();
  const { downloads, live, notices, unread, markRead, clearNotices } = useDownloads();
  const [filter, setFilter] = useState<Filter>("all");
  const [selected, setSelected] = useState<number | null>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  const [showNotices, setShowNotices] = useState(false);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void api.getSettings().then(setSettings);
  }, []);

  // A click on a native notification selects its download.
  useEffect(() => {
    const unlisten = onFocus(async ({ id, action }) => {
      setSelected(id);
      setShowNotices(false);
      if (action === "newLink") {
        const d = (await api.list()).find((x) => x.id === id);
        if (d) setDialog({ kind: "refresh", download: d });
      }
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!settings) return;
    const root = document.documentElement;
    if (settings.theme === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", settings.theme);
    const lang = settings.language || systemLanguage();
    void i18n.changeLanguage(lang);
    root.lang = lang;
  }, [settings, i18n]);

  const visible = useMemo(() => downloads.filter((d) => matches(d, filter)), [downloads, filter]);
  const counts = useMemo(
    () => ({
      all: downloads.length,
      active: downloads.filter((d) => matches(d, "active")).length,
      completed: downloads.filter((d) => matches(d, "completed")).length,
      failed: downloads.filter((d) => matches(d, "failed")).length,
    }),
    [downloads],
  );
  const current = downloads.find((d) => d.id === selected) ?? null;

  // Every action reports failures in one banner.
  const run = (p: Promise<unknown>) =>
    p.catch((e: unknown) => setError(String(e)));

  return (
    <div className="app">
      <Toolbar
        unread={unread}
        onAdd={() => setDialog({ kind: "add" })}
        onPauseAll={() => run(api.pauseAll())}
        onResumeAll={() => run(api.resumeAll())}
        onNotifications={() => {
          setShowNotices((s) => !s);
          markRead();
        }}
        onSettings={() => setDialog({ kind: "settings" })}
      />
      {error && (
        <div className="banner" role="alert" onClick={() => setError(null)}>
          {error}
        </div>
      )}
      <div className="body">
        <Sidebar filter={filter} counts={counts} onChange={setFilter} />
        <DownloadList
          downloads={visible}
          live={live}
          selected={selected}
          onSelect={setSelected}
          onStart={(id) => run(api.start(id))}
          onPause={(id) => run(api.pause(id))}
        />
        <Inspector
          download={current}
          live={current ? live[current.id] : undefined}
          onStart={(id) => run(api.start(id))}
          onPause={(id) => run(api.pause(id))}
          onRemove={(id, del) => {
            setSelected(null);
            void run(api.remove(id, del));
          }}
          onOpen={(id) => run(api.openFile(id))}
          onShow={(id) => run(api.showInFolder(id))}
          onRestart={(id) => run(api.restart(id))}
          onNewLink={(d) => setDialog({ kind: "refresh", download: d })}
        />
        {showNotices && (
          <NotificationCenter
            notices={notices}
            onClear={clearNotices}
            onClose={() => setShowNotices(false)}
            onSelect={(id) => {
              setSelected(id);
              setShowNotices(false);
            }}
            onAction={(n, action) => {
              const d = downloads.find((x) => x.id === n.id);
              switch (action) {
                case "open":
                  return run(api.openFile(n.id));
                case "show":
                  return run(api.showInFolder(n.id));
                case "retry":
                  return run(api.start(n.id));
                case "restart":
                  return run(api.restart(n.id));
                case "delete":
                  return run(api.remove(n.id, true));
                case "newLink":
                  if (d) setDialog({ kind: "refresh", download: d });
                  return;
              }
            }}
            exists={(id) => downloads.some((d) => d.id === id)}
          />
        )}
      </div>
      {dialog?.kind === "add" && settings && (
        <AddDialog
          defaultDir={settings.downloadDir}
          onCancel={() => setDialog(null)}
          onAdd={async (url, dir, name, start) => {
            const id = await api.add(url, start, dir, name);
            setSelected(id);
            setDialog(null);
          }}
        />
      )}
      {dialog?.kind === "refresh" && (
        <RefreshDialog
          download={dialog.download}
          onCancel={() => setDialog(null)}
          onSubmit={async (url) => {
            await api.refreshUrl(dialog.download.id, url);
            setDialog(null);
          }}
        />
      )}
      {dialog?.kind === "settings" && settings && (
        <SettingsDialog
          settings={settings}
          onCancel={() => setDialog(null)}
          onSave={async (s) => {
            setSettings(await api.setSettings(s));
            setDialog(null);
          }}
        />
      )}
    </div>
  );
}
