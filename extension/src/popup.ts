import { classify, ping, show } from "./native";
import { canCapture, loadPrefs, localize, savePrefs, t } from "./prefs";

localize();
const status = document.getElementById("status")!;
const openBtn = document.getElementById("open") as HTMLButtonElement;
const enabled = document.getElementById("enabled") as HTMLInputElement;

async function refresh() {
  const s = classify(await ping());
  status.className = "status " + (s.state === "connected" ? "ok" : "bad");
  openBtn.hidden = s.state !== "notRunning";
  switch (s.state) {
    case "connected":
      status.textContent = t("statusConnected", s.version);
      break;
    case "notRunning":
      status.textContent = t("statusNotRunning");
      break;
    case "notInstalled":
      status.textContent = t("statusNotInstalled");
      break;
    case "error":
      status.textContent = s.message;
  }
}

openBtn.addEventListener("click", async () => {
  status.textContent = t("statusChecking");
  await show(); // starts the app
  await refresh();
});

if (!canCapture()) {
  // Safari: only the context menus work; capture settings do not apply.
  document.getElementById("noCapture")!.hidden = false;
  document.getElementById("enabledRow")!.hidden = true;
  document.getElementById("settingsLink")!.hidden = true;
}

void loadPrefs().then((p) => {
  enabled.checked = p.enabled;
  enabled.addEventListener("change", async () => savePrefs({ ...(await loadPrefs()), enabled: enabled.checked }));
});
void refresh();
