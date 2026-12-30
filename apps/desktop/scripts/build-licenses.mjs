// Writes src-tauri/licenses/THIRD-PARTY.txt: the license notices of every
// library inside the app, as their licenses ask. The bundle ships it next to
// LICENSE (tauri.bundle.conf.json).
//
// The Rust list comes from `cargo metadata` for this platform, normal
// dependencies only. It covers the whole workspace's features, so it may name
// a library a build leaves out, never the other way round.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const desktop = join(here, "..");
const root = join(desktop, "..", "..");
const SHIPPED = ["rafaga-desktop", "rafaga-host"];

/** The license files at the top of a package folder. */
function licenseTexts(dir) {
  return readdirSync(dir)
    .filter((f) => /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(f) && statSync(join(dir, f)).isFile())
    .sort()
    .map((f) => readFileSync(join(dir, f), "utf8").replace(/^\uFEFF/, "").replace(/\r\n/g, "\n").trim())
    .filter(Boolean);
}

function rustPackages() {
  const triple = execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (.+)$/m)[1];
  const meta = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", triple], {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 256 * 1024 * 1024,
    }),
  );
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const queue = meta.packages.filter((p) => p.source === null && SHIPPED.includes(p.name)).map((p) => p.id);
  if (queue.length !== SHIPPED.length) throw new Error(`packages not found: ${SHIPPED}`);
  const seen = new Set();
  while (queue.length > 0) {
    const id = queue.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) queue.push(d.pkg);
  }
  return [...seen]
    .map((id) => packages.get(id))
    .filter((p) => p.source !== null)
    .map((p) => ({
      name: p.name,
      version: p.version,
      license: p.license ?? "see below",
      url: p.repository ?? `https://crates.io/crates/${p.name}`,
      authors: p.authors.map((a) => a.replace(/\s*<[^>]*>/, "")).filter(Boolean),
      texts: licenseTexts(dirname(p.manifest_path)),
    }));
}

function jsPackages() {
  const found = new Map();
  const visit = (dir, modules) => {
    const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
    for (const name of Object.keys(pkg.dependencies ?? {})) {
      const dep = realpathSync(join(modules, name));
      const p = JSON.parse(readFileSync(join(dep, "package.json"), "utf8"));
      const key = `${p.name}@${p.version}`;
      if (found.has(key)) continue;
      const repo = typeof p.repository === "string" ? p.repository : p.repository?.url;
      const author = typeof p.author === "string" ? p.author.replace(/\s*[<(].*$/, "") : p.author?.name;
      found.set(key, {
        name: p.name,
        version: p.version,
        license: p.license,
        url: `https://www.npmjs.com/package/${p.name}`,
        authors: author ? [author] : repo ? [`the ${p.name} contributors`] : [],
        texts: licenseTexts(dep),
      });
      // pnpm puts a package's own dependencies beside it.
      visit(dep, join(dep, ...p.name.split("/").map(() => "..")));
    }
  };
  visit(desktop, join(desktop, "node_modules"));
  return [...found.values()];
}

// Text that identifies each license, to lend it to packages published without
// a license file (only the ones that need it are listed).
const MARKS = {
  "Apache-2.0": /Apache License\s+Version 2\.0, January 2004[\s\S]*END OF TERMS AND CONDITIONS/,
  MIT: /Permission is hereby granted, free of charge[\s\S]*The above copyright notice and this permission notice/,
  "BSD-3-Clause": /Redistribution and use in source and binary forms[\s\S]*Neither the name/,
  Zlib: /This software is provided 'as-is'[\s\S]*altered from any source/,
  "BSL-1.0": /Boost Software License - Version 1\.0/,
  "MPL-2.0": /Mozilla Public License Version 2\.0[\s\S]*Exhibit B/,
};

/** The text of `license`, without another project's copyright lines. */
function standardText(license, packages) {
  const mark = MARKS[license];
  const donor =
    mark &&
    packages
      .flatMap((p) => p.texts.filter((t) => mark.test(t)))
      .sort((a, b) => a.length - b.length)[0];
  if (!donor) return null;
  return donor
    .split("\n")
    .filter((l) => !/^\W*copyright (\(c\)|©|\d)/i.test(l))
    .join("\n")
    .trim();
}

const packages = [...rustPackages(), ...jsPackages()];
packages.push({
  name: "Rust standard library",
  version: "",
  license: "MIT OR Apache-2.0",
  url: "https://github.com/rust-lang/rust",
  authors: ["The Rust Project contributors"],
  texts: [],
});
if (process.platform === "win32") {
  packages.push({
    name: "Microsoft WebView2 loader",
    version: "",
    license: "BSD-3-Clause",
    url: "https://www.nuget.org/packages/Microsoft.Web.WebView2",
    authors: [],
    texts: [readFileSync(join(here, "webview2-license.txt"), "utf8").replace(/\r\n/g, "\n").trim()],
  });
}

const label = (p) => `${p.name}${p.version ? ` ${p.version}` : ""}`;
const lent = [];
for (const p of packages) {
  if (p.texts.length > 0) continue;
  const id = p.license.split(/\s+(?:OR|AND)\s+|\s*\/\s*/)[0].replace(/[()]/g, "");
  const text = standardText(id, packages.filter((q) => !lent.includes(q)));
  if (!text) throw new Error(`${label(p)} (${p.license}) has no license file and no standard text`);
  lent.push(p);
  p.texts = [`Copyright (c) ${p.authors.join(", ") || `the ${p.name} authors`}\n\n${text}`];
}

// Most packages share a text word for word: print each once.
const groups = new Map();
for (const p of packages) {
  for (const text of p.texts) {
    const key = text.replace(/\s+/g, " ");
    if (!groups.has(key)) groups.set(key, { text, users: [] });
    groups.get(key).users.push(p);
  }
}

const rule = "=".repeat(78);
const sorted = [...packages].sort((a, b) => a.name.localeCompare(b.name, "en") || a.version.localeCompare(b.version));
const out = [
  "Ráfaga includes the libraries below, each under its own license.",
  "The source of each one is at the address next to it; Ráfaga's own source is at",
  "https://github.com/davidmenendez9901/rafaga",
  "",
  ...sorted.map((p) => `- ${label(p)} (${p.license}) ${p.url}`),
  ...[...groups.values()]
    .sort((a, b) => b.users.length - a.users.length)
    .flatMap(({ text, users }) => ["", rule, [...new Set(users.map(label))].join(", "), rule, "", text]),
  "",
].join("\n");

const dest = join(desktop, "src-tauri", "licenses", "THIRD-PARTY.txt");
mkdirSync(dirname(dest), { recursive: true });
// Notepad and older viewers need the line ends of the platform.
const text = process.platform === "win32" ? out.replace(/\n/g, "\r\n") : out;
if (!existsSync(dest) || readFileSync(dest, "utf8") !== text) writeFileSync(dest, text);
console.log(`${packages.length} libraries, ${groups.size} texts, ${lent.length} without their own file -> ${dest}`);
