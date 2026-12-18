import { localize, t } from "./prefs";
import { filterLinks, parseList, type PageLink } from "./rules";

localize();
document.querySelectorAll<HTMLInputElement>("[data-i18n-placeholder]").forEach((el) => {
  el.placeholder = t(el.dataset.i18nPlaceholder!);
});

const list = document.getElementById("list")!;
const query = document.getElementById("query") as HTMLInputElement;
const types = document.getElementById("types") as HTMLInputElement;
const all = document.getElementById("all") as HTMLInputElement;
const send = document.getElementById("send") as HTMLButtonElement;
const result = document.getElementById("result")!;

let links: PageLink[] = [];
let pageUrl = "";
const unchecked = new Set<string>();

function visible() {
  return filterLinks(links, query.value, parseList(types.value));
}

function render() {
  const items = visible();
  list.replaceChildren(
    ...items.map((l) => {
      const li = document.createElement("li");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = !unchecked.has(l.url);
      box.addEventListener("change", () => {
        if (box.checked) unchecked.delete(l.url);
        else unchecked.add(l.url);
        update();
      });
      const text = document.createElement("div");
      const title = document.createElement("div");
      title.textContent = l.text || l.url;
      const url = document.createElement("div");
      url.className = "url";
      url.textContent = l.url;
      text.append(title, url);
      li.append(box, text);
      return li;
    }),
  );
  update();
}

function selected() {
  return visible().filter((l) => !unchecked.has(l.url));
}

function update() {
  send.textContent = t("downloadSelected", String(selected().length));
  send.disabled = selected().length === 0;
}

all.addEventListener("change", () => {
  for (const l of visible()) {
    if (all.checked) unchecked.delete(l.url);
    else unchecked.add(l.url);
  }
  render();
});
query.addEventListener("input", render);
types.addEventListener("input", render);

send.addEventListener("click", async () => {
  send.disabled = true;
  const urls = selected().map((l) => l.url);
  const r = (await chrome.runtime.sendMessage({ type: "addMany", urls, pageUrl })) as { sent: number; failed: boolean };
  result.textContent = r.failed ? t("sentPartly", [String(r.sent), String(urls.length)]) : t("sentAll", String(r.sent));
  send.disabled = false;
});

void chrome.storage.session.get("pageLinks").then(({ pageLinks }) => {
  const data = pageLinks as { pageUrl: string; links: PageLink[] } | undefined;
  links = data?.links ?? [];
  pageUrl = data?.pageUrl ?? "";
  document.getElementById("page")!.textContent = pageUrl;
  render();
});
