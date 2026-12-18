// Service worker: captures downloads and context-menu links and hands them
// to Ráfaga. If the app is missing or refuses, the browser keeps the
// download (nothing is cancelled before Ráfaga accepted it).
import { add } from "./native";
import { canCapture, captureMode, loadPrefs, t } from "./prefs";
import { addRequest, baseName, cookieHeader, isHttp, isMagnet, shouldCapture, type PageLink } from "./rules";

/** URLs we gave back to the browser; not captured again. */
const bypass = new Set<string>();

async function cookiesFor(url: string): Promise<string | undefined> {
  try {
    // Chrome/Edge include HttpOnly cookies (host permission for the URL);
    // Safari returns only the others (docs/safari.md).
    return cookieHeader(await chrome.cookies.getAll({ url }));
  } catch {
    return undefined;
  }
}

async function sendToApp(url: string, referer?: string, fileName?: string): Promise<boolean> {
  const r = await add(
    addRequest(url, {
      referer,
      fileName,
      userAgent: navigator.userAgent,
      cookies: isHttp(url) ? await cookiesFor(url) : undefined,
    }),
  );
  if (r.ok) flashBadge("✓", "#16a34a");
  else console.info("Ráfaga did not take the download:", r.error);
  return r.ok;
}

function flashBadge(text: string, color: string) {
  void chrome.action.setBadgeBackgroundColor({ color });
  void chrome.action.setBadgeText({ text });
  setTimeout(() => void chrome.action.setBadgeText({ text: "" }), 2500);
}

// --- Browser downloads -----------------------------------------------------

// onDeterminingFilename fires once headers are known (size, name, type).
// Safari has no downloads API: there only the context menus work.
if (captureMode() === "filename") chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
  void (async () => {
    const url = item.finalUrl || item.url;
    try {
      if (bypass.delete(url) || bypass.delete(item.url)) return;
      const prefs = await loadPrefs();
      const info = {
        url: item.url,
        finalUrl: item.finalUrl,
        filename: item.filename,
        mime: item.mime,
        totalBytes: item.totalBytes,
        referrer: item.referrer,
      };
      if (!shouldCapture(info, prefs)) return;
      if (await sendToApp(url, item.referrer, baseName(item.filename))) {
        await chrome.downloads.cancel(item.id);
        await chrome.downloads.erase({ id: item.id });
      }
    } catch (e) {
      console.warn("capture failed; the browser keeps the download", e);
    } finally {
      try {
        suggest();
      } catch {
        /* already cancelled */
      }
    }
  })();
  return true; // suggest() is called asynchronously
});

// Firefox has no onDeterminingFilename: the download has already started
// when onCreated fires, so it is paused while Ráfaga decides, then removed
// (Ráfaga took it) or resumed (it did not).
if (captureMode() === "created") chrome.downloads.onCreated.addListener((item) => {
  void (async () => {
    const url = item.finalUrl || item.url;
    if (bypass.delete(url) || bypass.delete(item.url)) return;
    if (item.state !== "in_progress") return;
    let paused = false;
    try {
      const prefs = await loadPrefs();
      const info = {
        url: item.url,
        finalUrl: item.finalUrl,
        filename: item.filename,
        mime: item.mime,
        totalBytes: item.totalBytes,
        referrer: item.referrer,
      };
      if (!shouldCapture(info, prefs)) return;
      await chrome.downloads.pause(item.id);
      paused = true;
      if (await sendToApp(url, item.referrer, baseName(item.filename))) {
        paused = false;
        await chrome.downloads.cancel(item.id);
        await chrome.downloads.erase({ id: item.id });
      }
    } catch (e) {
      console.warn("capture failed; the browser keeps the download", e);
    } finally {
      if (paused) await chrome.downloads.resume(item.id).catch(() => {});
    }
  })();
});

// --- Context menus ---------------------------------------------------------

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({ id: "link", title: t("menuDownloadLink"), contexts: ["link", "video", "audio", "image"] });
    chrome.contextMenus.create({ id: "all", title: t("menuDownloadAll"), contexts: ["page"] });
  });
});

chrome.contextMenus.onClicked.addListener((info, tab) => {
  void (async () => {
    if (info.menuItemId === "link") {
      const url = info.linkUrl || info.srcUrl;
      if (!url) return;
      if (isMagnet(url)) {
        // No browser fallback: without Ráfaga the browser cannot use it either.
        await sendToApp(url, info.pageUrl);
        return;
      }
      if (!isHttp(url)) return;
      const r = await sendToApp(url, info.pageUrl);
      if (!r) fallBack(url);
    } else if (info.menuItemId === "all" && tab?.id != null) {
      const [res] = await chrome.scripting.executeScript({
        target: { tabId: tab.id },
        func: () =>
          Array.from(document.querySelectorAll<HTMLAnchorElement>("a[href]")).map((a) => ({
            url: a.href,
            text: (a.textContent ?? "").trim().slice(0, 200),
          })),
      });
      const links = (res?.result ?? []) as PageLink[];
      await chrome.storage.session.set({ pageLinks: { pageUrl: tab.url ?? "", links } });
      await chrome.tabs.create({ url: chrome.runtime.getURL("links.html") });
    }
  })();
});

/** Ráfaga did not take it: let the browser download it instead. */
function fallBack(url: string) {
  if (canCapture()) {
    bypass.add(url);
    void chrome.downloads.download({ url });
  } else {
    // Safari: opening the link lets Safari download it itself.
    void chrome.tabs.create({ url });
  }
}

// --- Messages from the popup and the links page ---------------------------

chrome.runtime.onMessage.addListener((msg, _sender, reply) => {
  if (msg?.type === "addMany" && Array.isArray(msg.urls)) {
    void (async () => {
      let sent = 0;
      for (const url of msg.urls as string[]) {
        if (!isHttp(url)) continue;
        if (await sendToApp(url, msg.pageUrl)) {
          sent++;
        } else {
          // Ráfaga is unavailable: stop and let the page say so.
          reply({ sent, failed: true });
          return;
        }
      }
      reply({ sent, failed: false });
    })();
    return true;
  }
  return false;
});
