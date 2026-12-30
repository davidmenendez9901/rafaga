// Joins the per-platform release folders into one, ready to publish:
//   node scripts/merge-release.mjs <out> <dir>...
// Each folder is the dist/ of release-mac.sh or release-windows.ps1. Their
// SHA256SUMS are checked and joined, and their latest.json become one manifest:
// the app reads a single file, so a platform left out would stop updating.
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [out, ...dirs] = process.argv.slice(2);
if (!out || dirs.length === 0) throw new Error("usage: merge-release.mjs <out> <dir>...");
mkdirSync(out, { recursive: true });
if (readdirSync(out).length > 0) throw new Error(`${out} is not empty`);

const sums = [];
const manifests = [];
for (const dir of dirs) {
  const listed = readFileSync(join(dir, "SHA256SUMS"), "utf8").trim().split("\n");
  for (const line of listed) {
    const match = /^([0-9a-f]{64}) [ *](\S+)$/.exec(line.trim());
    if (!match) throw new Error(`${dir}/SHA256SUMS: bad line: ${line}`);
    const [, expected, name] = match;
    const actual = createHash("sha256").update(readFileSync(join(dir, name))).digest("hex");
    if (actual !== expected) throw new Error(`${dir}/${name}: checksum mismatch`);
    sums.push(`${expected}  ${name}`);
  }
  for (const name of readdirSync(dir)) {
    if (!/\.(dmg|msi|tar\.gz|sig)$/.test(name)) continue;
    if (existsSync(join(out, name))) throw new Error(`${name} comes from two platforms`);
    copyFileSync(join(dir, name), join(out, name));
  }
  const manifest = join(dir, "latest.json");
  if (existsSync(manifest)) manifests.push(JSON.parse(readFileSync(manifest, "utf8")));
}
writeFileSync(join(out, "SHA256SUMS"), sums.join("\n") + "\n");

// Without the updater key no platform has a manifest, and that is fine.
if (manifests.length > 0) {
  if (manifests.length !== dirs.length) throw new Error("latest.json is missing for some platform");
  const [first, ...rest] = manifests;
  const merged = { ...first, platforms: { ...first.platforms } };
  for (const { version, platforms } of rest) {
    if (version !== first.version) throw new Error(`versions differ: ${first.version}, ${version}`);
    for (const [target, update] of Object.entries(platforms)) {
      if (target in merged.platforms) throw new Error(`${target} comes from two platforms`);
      merged.platforms[target] = update;
    }
  }
  for (const [target, { url }] of Object.entries(merged.platforms)) {
    if (!existsSync(join(out, url.split("/").pop()))) throw new Error(`${target}: ${url} is not in the release`);
  }
  writeFileSync(join(out, "latest.json"), JSON.stringify(merged, null, 2) + "\n");
}
console.log(readdirSync(out).join("\n"));
