// Writes dist/<browser>/manifest.json. Chrome and Edge share the code.
// STORE=1 removes the development "key" (the stores assign their own IDs).
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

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
console.log("manifests written: dist/chrome, dist/edge, dist/safari");
