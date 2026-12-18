// Builds rafaga-host (release) and places it where Tauri expects the sidecar:
// src-tauri/binaries/rafaga-host-<target triple>[.exe]
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..", "..");
const triple = execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (.+)$/m)[1];
const ext = triple.includes("windows") ? ".exe" : "";

execFileSync("cargo", ["build", "--release", "-p", "rafaga-host"], { cwd: root, stdio: "inherit" });
const dest = join(here, "..", "src-tauri", "binaries", `rafaga-host-${triple}${ext}`);
mkdirSync(dirname(dest), { recursive: true });
copyFileSync(join(root, "target", "release", `rafaga-host${ext}`), dest);
console.log(`rafaga-host -> ${dest}`);
