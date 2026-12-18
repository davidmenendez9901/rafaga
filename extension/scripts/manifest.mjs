// Writes dist/<browser>/manifest.json. Chrome and Edge share the code.
// STORE=1 removes the development "key" (the stores assign their own IDs).
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** Must match the Firefox native host manifest written by the app. */
export const FIREFOX_ID = "rafaga@davidmenendez.dev";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const base = JSON.parse(readFileSync(join(root, "manifest.json"), "utf8"));
base.version = pkg.version;
if (process.env.STORE === "1") delete base.key;

const chrome = join(root, "dist", "chrome");
writeFileSync(join(chrome, "manifest.json"), JSON.stringify(base, null, 2) + "\n");

const edge = join(root, "dist", "edge");
rmSync(edge, { recursive: true, force: true });
cpSync(chrome, edge, { recursive: true });
// Safari (converted into an .appex by apps/safari, see docs/safari.md): no
// downloads API, no Chrome-only keys. The store "key" never applies there.
const safari = join(root, "dist", "safari");
rmSync(safari, { recursive: true, force: true });
cpSync(chrome, safari, { recursive: true });
const s = structuredClone(base);
delete s.key;
delete s.minimum_chrome_version;
s.permissions = s.permissions.filter((p) => p !== "downloads");
s.browser_specific_settings = { safari: { strict_min_version: "18.4" } };
writeFileSync(join(safari, "manifest.json"), JSON.stringify(s, null, 2) + "\n");
// Firefox: background script (no extension service workers), fixed add-on
// ID (the native host allows it by ID), options in a tab.
const firefox = join(root, "dist", "firefox");
rmSync(firefox, { recursive: true, force: true });
cpSync(chrome, firefox, { recursive: true });
const f = structuredClone(base);
delete f.key;
delete f.minimum_chrome_version;
f.background = { scripts: ["background.js"], type: "module" };
delete f.options_page;
f.options_ui = { page: "options.html", open_in_tab: true };
f.browser_specific_settings = {
  gecko: {
    id: FIREFOX_ID,
    strict_min_version: "128.0",
    // AMO: the extension sends nothing to its authors.
    data_collection_permissions: { required: ["none"] },
  },
};
writeFileSync(join(firefox, "manifest.json"), JSON.stringify(f, null, 2) + "\n");
console.log("manifests written: dist/chrome, dist/edge, dist/safari, dist/firefox");
