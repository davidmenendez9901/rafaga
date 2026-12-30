#!/usr/bin/env node
// Renders docs/PRIVACY.md into site/privacy/index.html, so the policy has one
// source. Handles only the Markdown that file uses: headings, paragraphs,
// lists, tables, rules, **bold**, *italic*, `code` and [links](url).
// `--check` fails when the page is out of date (run by scripts/check.sh).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = join(root, "docs/PRIVACY.md");
const out = join(root, "site/privacy/index.html");

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// GitHub-style heading anchor, so links work on GitHub and on the site alike.
const slug = (s) =>
  s.toLowerCase().replace(/[^\p{L}\p{N}\s-]/gu, "").replace(/\s/g, "-");

function inline(text) {
  const codes = [];
  let s = esc(text).replace(/`([^`]+)`/g, (_, c) => `\u0000${codes.push(c) - 1}\u0000`);
  s = s
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, t, u) => `<a href="${u}">${t}</a>`)
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\*([^*]+)\*/g, "<em>$1</em>");
  return s.replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${codes[i]}</code>`);
}

function render(md) {
  const lines = md.split(/\r?\n/);
  const html = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) { i++; continue; }
    const h = line.match(/^(#{1,3}) (.*)$/);
    if (h) {
      const n = h[1].length;
      html.push(`<h${n} id="${esc(slug(h[2]))}">${inline(h[2])}</h${n}>`);
      i++;
    } else if (/^---+$/.test(line)) {
      html.push("<hr>");
      i++;
    } else if (line.startsWith("|")) {
      const rows = [];
      while (i < lines.length && lines[i].startsWith("|")) rows.push(lines[i++]);
      const cells = (r) => r.slice(1, -1).split("|").map((c) => inline(c.trim()));
      const [head, , ...body] = rows;
      html.push(
        "<table>",
        `<thead><tr>${cells(head).map((c) => `<th>${c}</th>`).join("")}</tr></thead>`,
        "<tbody>",
        ...body.map((r) => `<tr>${cells(r).map((c) => `<td>${c}</td>`).join("")}</tr>`),
        "</tbody></table>",
      );
    } else if (line.startsWith("- ")) {
      const items = [];
      while (i < lines.length && (lines[i].startsWith("- ") || lines[i].startsWith("  "))) {
        if (lines[i].startsWith("- ")) items.push(lines[i].slice(2));
        else items[items.length - 1] += " " + lines[i].trim();
        i++;
      }
      html.push("<ul>", ...items.map((t) => `<li>${inline(t)}</li>`), "</ul>");
    } else {
      const para = [];
      while (i < lines.length && lines[i].trim() && !/^(#|\||- |---)/.test(lines[i])) para.push(lines[i++].trim());
      html.push(`<p>${inline(para.join(" "))}</p>`);
    }
  }
  return html.join("\n");
}

const template = `<!DOCTYPE html>
<!-- Generated from docs/PRIVACY.md by scripts/build-privacy.mjs. Do not edit. -->
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Privacy policy — Ráfaga</title>
  <meta http-equiv="Content-Security-Policy" content="default-src 'self'; img-src 'self'; style-src 'self'">
  <link rel="icon" href="../icon.png">
  <link rel="stylesheet" href="../style.css">
</head>
<body>
  <div class="wrap">
    <header class="top">
      <a class="brand" href="../"><img src="../icon.png" alt="">Ráfaga</a>
      <nav><a href="../">Home</a><a href="../es/" hreflang="es" lang="es">Español</a></nav>
    </header>
    <main><article>
${render(readFileSync(src, "utf8"))}
    </article></main>
  </div>
</body>
</html>
`;

// A Windows checkout may give this script CRLF line ends.
const page = template.replace(/\r\n/g, "\n");

if (process.argv.includes("--check")) {
  let current = "";
  try { current = readFileSync(out, "utf8").replace(/\r\n/g, "\n"); } catch {}
  if (current !== page) {
    console.error("site/privacy/index.html is out of date: run node scripts/build-privacy.mjs");
    process.exit(1);
  }
} else {
  writeFileSync(out, page);
}
