// App state: download list, live progress and notification history.
import { useCallback, useEffect, useRef, useState } from "react";
import { api, onCaptured, onCoreEvent, type CoreEvent, type DownloadView } from "./api";

export interface Live {
  speed: number;
  connections: number;
}

export interface Notice {
  at: number;
  id: number;
  key: string; // i18n key under notif.*
  name: string;
  detail?: string;
  /** Queue finished summary. */
  counts?: { completed: number; failed: number };
}

const HISTORY_KEY = "rafaga.notifications";
const HISTORY_MAX = 200;

function loadHistory(): Notice[] {
  try {
    return JSON.parse(localStorage.getItem(HISTORY_KEY) ?? "[]") as Notice[];
  } catch {
    return [];
  }
}

export function noticeKey(e: CoreEvent): string | null {
  switch (e.type) {
    case "completed":
      return "completed";
    case "failed":
      return e.kind === "generic" ? "failed" : e.kind;
    case "waitingForNetwork":
      return "waiting";
    case "networkRestored":
      return "restored";
    case "seeding":
      return e.active ? null : "seedingStopped";
    default:
      return null;
  }
}

export function useDownloads() {
  const [downloads, setDownloads] = useState<DownloadView[]>([]);
  const [live, setLive] = useState<Record<number, Live>>({});
  const [notices, setNotices] = useState<Notice[]>(loadHistory);
  const [unread, setUnread] = useState(0);
  const refreshTimer = useRef<number | null>(null);
  const namesRef = useRef<Record<number, string>>({});
  // Torrents seen sharing in this session: only they get "Stopped sharing".
  const sharingRef = useRef<Set<number>>(new Set());

  const refresh = useCallback(async () => {
    const list = await api.list();
    setDownloads(list);
    for (const d of list) namesRef.current[d.id] = d.fileName;
  }, []);

  // Coalesce refreshes triggered by bursts of events.
  const scheduleRefresh = useCallback(() => {
    if (refreshTimer.current != null) return;
    refreshTimer.current = window.setTimeout(() => {
      refreshTimer.current = null;
      void refresh();
    }, 150);
  }, [refresh]);

  const pushNotice = useCallback((n: Notice) => {
    setNotices((ns) => {
      const next = [n, ...ns].slice(0, HISTORY_MAX);
      localStorage.setItem(HISTORY_KEY, JSON.stringify(next));
      return next;
    });
    setUnread((u) => u + 1);
  }, []);

  useEffect(() => {
    const unlisten = onCaptured(async (id) => {
      const d = (await api.list()).find((x) => x.id === id);
      pushNotice({ at: Date.now(), id, key: "captured", name: d?.fileName ?? `#${id}` });
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, [pushNotice]);

  useEffect(() => {
    void refresh();
    const unlisten = onCoreEvent((e) => {
      if (e.type === "progress") {
        setLive((l) => ({ ...l, [e.id]: { speed: e.speed, connections: e.connections } }));
        setDownloads((ds) => ds.map((d) => (d.id === e.id ? { ...d, downloaded: e.downloaded, totalSize: e.total ?? d.totalSize } : d)));
        scheduleRefresh(); // segment map
      } else if (e.type === "seeding" && e.active) {
        // Every few seconds while sharing: update in place, no list reload.
        setLive((l) => ({ ...l, [e.id]: { speed: e.speed, connections: e.peers } }));
        setDownloads((ds) => ds.map((d) => (d.id === e.id ? { ...d, uploaded: e.uploaded } : d)));
      } else {
        if (e.type === "seeding") {
          setLive((l) => {
            const { [e.id]: _gone, ...rest } = l;
            return rest;
          });
        }
        if (e.type === "statusChanged" && e.status !== "downloading") {
          setLive((l) => {
            const { [e.id]: _gone, ...rest } = l;
            return rest;
          });
        }
        scheduleRefresh();
      }
      if (e.type === "dataCapReached") {
        pushNotice({ at: Date.now(), id: 0, key: "dataCap", name: "" });
        return;
      }
      if (e.type === "queueFinished") {
        pushNotice({ at: Date.now(), id: 0, key: "queueFinished", name: "", counts: { completed: e.completed, failed: e.failed } });
        return;
      }
      if (e.type === "seeding") {
        if (e.active) {
          sharingRef.current.add(e.id);
          return;
        }
        if (!sharingRef.current.delete(e.id)) return;
      }
      const key = noticeKey(e);
      if (key) {
        const n: Notice = {
          at: Date.now(),
          id: e.id,
          key,
          name: namesRef.current[e.id] ?? `#${e.id}`,
          detail: e.type === "failed" ? e.message : undefined,
        };
        pushNotice(n);
      }
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, [refresh, scheduleRefresh, pushNotice]);

  const clearNotices = () => {
    localStorage.removeItem(HISTORY_KEY);
    setNotices([]);
  };

  return { downloads, live, notices, unread, markRead: () => setUnread(0), clearNotices, refresh };
}
