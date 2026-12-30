import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, magnetSource, onAddTorrent, onAddUrls, onFocus, onPower, onPowerError, onUpdate, type TorrentSource, type UpdateInfo, type DownloadView, type PowerCountdown as Countdown, type PowerError, type Settings } from "./api";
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
import { PowerCountdown } from "./components/PowerCountdown";
import { SafariOnboarding } from "./components/SafariOnboarding";
import { TorrentDialog } from "./components/TorrentDialog";

type Dialog = { kind: "add"; url?: string } | { kind: "settings" } | { kind: "safari" } | { kind: "refresh"; download: DownloadView } | null;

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
    case "torrents":
      return d.kind === "torrent";
  }
}

export default function App() {
  const { t, i18n } = useTranslation();
  const { downloads, live, notices, unread, markRead, clearNotices, refresh } = useDownloads();
  const [filter, setFilter] = useState<Filter>("all");
  const [selected, setSelected] = useState<number | null>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  const [showNotices, setShowNotices] = useState(false);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [countdown, setCountdown] = useState<Countdown | null>(null);
  const [powerError, setPowerError] = useState<PowerError | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [installing, setInstalling] = useState(false);
  const [copied, setCopied] = useState<string | null>(null);
  const [offered] = useState(() => new Set<string>());
  const [dragging, setDragging] = useState(false);
  /** Torrents waiting for the add dialog, shown one at a time. */
  const [torrents, setTorrents] = useState<TorrentSource[]>([]);
  const offerTorrent = (s: TorrentSource) => setTorrents((q) => [...q, s]);
  const nextTorrent = () => setTorrents((q) => q.slice(1));

  useEffect(() => {
    void api.getSettings().then(setSettings);
    // First launch of a build that ships the Safari extension: explain once.
    void api.safariInfo().then((s) => {
      if (s.available && !s.onboarded) setDialog((d) => d ?? { kind: "safari" });
    });
  }, []);

  // Links from the system (Dock drop, .webloc) and from drops on the window.
  const receiveLinks = async (urls: string[]) => {
    if (urls.length === 0) return;
    if (urls.length === 1) {
      setDialog({ kind: "add", url: urls[0] });
      return;
    }
    for (const u of urls) {
      try {
        await api.add(u, true);
      } catch (e) {
        setError(`${u}: ${String(e)}`);
      }
    }
  };

  useEffect(() => {
    const unlisten = onAddUrls((urls) => void receiveLinks(urls));
    // Also on mount: a magnet that launched the app arrived before this ran.
    const drain = () => void api.takePendingTorrents().then((l) => l.length && setTorrents((q) => [...q, ...l]));
    drain();
    const unTorrent = onAddTorrent(drain);
    const unPower = onPower(setCountdown);
    const unPowerError = onPowerError(setPowerError);
    const unUpdate = onUpdate(setUpdate);
    return () => {
      for (const u of [unlisten, unTorrent, unPower, unPowerError, unUpdate]) void u.then((f) => f());
    };
  }, []);

  // Offer a copied link when the window comes to the front.
  useEffect(() => {
    if (!settings?.watchClipboard) return;
    const check = async () => {
      const url = await api.clipboardUrl().catch(() => null);
      if (!url || offered.has(url)) return;
      offered.add(url);
      if ((await api.list()).some((d) => d.url === url)) return;
      setCopied(url);
    };
    void check();
    const unlisten = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) void check();
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, [settings?.watchClipboard, offered]);

  const onDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
    const text = e.dataTransfer.getData("text/uri-list") || e.dataTransfer.getData("text/plain");
    const magnet = text ? magnetSource(text) : null;
    if (magnet) offerTorrent(magnet);
    else if (text) await receiveLinks(await api.parseLinks(text));
  };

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
      torrents: downloads.filter((d) => matches(d, "torrents")).length,
    }),
    [downloads],
  );
  const current = downloads.find((d) => d.id === selected) ?? null;

  // Every action reports failures in one banner.
  const run = (p: Promise<unknown>) =>
    p.catch((e: unknown) => setError(String(e)));

  return (
    <div
      className={`app${dragging ? " dragging" : ""}`}
      onDragOver={(e) => {
        if (e.dataTransfer.types.some((t) => t === "text/uri-list" || t === "text/plain")) {
          e.preventDefault();
          e.dataTransfer.dropEffect = "copy";
          setDragging(true);
        }
      }}
      onDragLeave={(e) => {
        if (e.currentTarget === e.target) setDragging(false);
      }}
      onDrop={(e) => void onDrop(e)}
    >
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
      {copied && (
        <div className="banner info" role="status">
          <span>
            {t("clipboard.found")} <span className="mono">{copied}</span>
          </span>
          <button
            className="btn small primary"
            onClick={() => {
              setDialog({ kind: "add", url: copied });
              setCopied(null);
            }}
          >
            {t("toolbar.add")}
          </button>
          <button className="btn small" onClick={() => setCopied(null)}>
            {t("clipboard.dismiss")}
          </button>
        </div>
      )}
      {error && (
        <div className="banner" role="alert" onClick={() => setError(null)}>
          {error}
        </div>
      )}
      {update && (
        <div className="banner info" role="status">
          <span>{t("update.available", { version: update.version })}</span>
          <button
            className="btn small primary"
            disabled={installing}
            onClick={() => {
              setInstalling(true);
              void api.installUpdate().catch((e: unknown) => {
                setInstalling(false);
                setError(String(e));
              });
            }}
          >
            {installing ? t("update.installing") : t("update.install")}
          </button>
          <button className="btn small" onClick={() => setUpdate(null)}>
            {t("update.later")}
          </button>
        </div>
      )}
      {powerError && (
        <div className="banner" role="alert">
          <span>{powerError.kind === "notAllowed" ? t("power.notAllowed") : t("power.failed", { message: powerError.message })}</span>
          {powerError.kind === "notAllowed" && (
            <button className="btn small primary" onClick={() => run(api.openAutomationSettings())}>
              {t("power.openSettings")}
            </button>
          )}
          <button className="btn small" onClick={() => setPowerError(null)}>
            {t("clipboard.dismiss")}
          </button>
        </div>
      )}
      {countdown && (
        <PowerCountdown
          countdown={countdown}
          onCancel={() => {
            setCountdown(null);
            void run(api.cancelPowerAction());
          }}
          onDone={() => setCountdown(null)}
        />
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
          onReorder={(ids) => run(api.reorder(ids).then(refresh))}
          onFilesChanged={() => run(refresh())}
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
          onPriority={(id, p) => run(api.setPriority(id, p).then(refresh))}
          onLimit={(id, kib) => run(api.setDownloadLimit(id, kib).then(refresh))}
          onStopSeeding={(id) => run(api.stopSeeding(id).then(refresh))}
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
          initialUrl={dialog.url}
          defaultDir={settings.downloadDir}
          dataSaver={settings.dataSaver}
          onCancel={() => setDialog(null)}
          onAdd={async (url, dir, name, start) => {
            const id = await api.add(url, start, dir, name);
            setSelected(id);
            setDialog(null);
          }}
          onTorrent={(source) => {
            setDialog(null);
            offerTorrent(source);
          }}
        />
      )}
      {torrents.length > 0 && !dialog && settings && (
        <TorrentDialog
          key={JSON.stringify(torrents[0])}
          source={torrents[0]}
          defaultDir={settings.downloadDir}
          onCancel={nextTorrent}
          onAdded={(id) => {
            setSelected(id);
            nextTorrent();
            refresh();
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
      {dialog?.kind === "safari" && <SafariOnboarding onClose={() => setDialog(null)} />}
      {dialog?.kind === "settings" && settings && (
        <SettingsDialog
          settings={settings}
          onSafari={() => setDialog({ kind: "safari" })}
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
