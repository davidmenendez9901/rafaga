import { canCapture, loadPrefs, localize, savePrefs } from "./prefs";
import { DEFAULT_PREFS, parseList, type Prefs } from "./rules";

localize();
if (!canCapture()) {
  document.getElementById("noCapture")!.hidden = false;
  document.getElementById("form")!.hidden = true;
}
const form = document.getElementById("form") as HTMLFormElement;
const saved = document.getElementById("saved")!;
const field = <T extends HTMLElement>(name: string) => form.elements.namedItem(name) as unknown as T;

function fill(p: Prefs) {
  field<HTMLInputElement>("enabled").checked = p.enabled;
  field<HTMLInputElement>("minSizeMB").value = String(p.minSizeMB);
  field<HTMLTextAreaElement>("fileTypes").value = p.fileTypes.join(", ");
  field<HTMLTextAreaElement>("allowSites").value = p.allowSites.join("\n");
  field<HTMLTextAreaElement>("denySites").value = p.denySites.join("\n");
}

form.addEventListener("submit", async (e) => {
  e.preventDefault();
  const min = Number(field<HTMLInputElement>("minSizeMB").value);
  await savePrefs({
    enabled: field<HTMLInputElement>("enabled").checked,
    minSizeMB: Number.isFinite(min) && min >= 0 ? min : DEFAULT_PREFS.minSizeMB,
    fileTypes: parseList(field<HTMLTextAreaElement>("fileTypes").value),
    allowSites: parseList(field<HTMLTextAreaElement>("allowSites").value),
    denySites: parseList(field<HTMLTextAreaElement>("denySites").value),
  });
  saved.hidden = false;
  setTimeout(() => (saved.hidden = true), 1500);
});

document.getElementById("reset")!.addEventListener("click", () => fill(DEFAULT_PREFS));
void loadPrefs().then(fill);
