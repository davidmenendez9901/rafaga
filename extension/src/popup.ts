import { classify, ping, show } from "./native";
import { loadPrefs, localize, savePrefs, t } from "./prefs";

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

void loadPrefs().then((p) => {
  enabled.checked = p.enabled;
  enabled.addEventListener("change", async () => savePrefs({ ...(await loadPrefs()), enabled: enabled.checked }));
});
void refresh();
