#!/usr/bin/env node
// Third-party license manifest for the installer (phase 7).
//
// Lists every Rust crate linked into the desktop app (`cargo tree`, normal deps, all
// targets) and every npm package shipped in the frontend (`pnpm licenses --prod`), checks
// each license expression against the allowlist below and writes
// apps/desktop/src-tauri/resources/licenses/THIRD_PARTY.txt (bundled, shown in Settings).
//
//   node scripts/licenses.mjs           write the manifest (fails on a license not allowed)
//   node scripts/licenses.mjs --check   only check
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(
  root,
  "apps/desktop/src-tauri/resources/licenses/THIRD_PARTY.txt",
);
const checkOnly = process.argv.includes("--check");

/**
 * Permissive or compatible with AGPL-3.0-or-later. The project rule asks to discuss
 * anything outside MIT/Apache/BSD/LGPL/GPL/AGPL; the extra entries are the ones reviewed in
 * docs/adr/0017 (all permissive, MPL-2.0 is file-level copyleft and AGPL-compatible).
 */
const ALLOWED = new Set([
  "MIT",
  "MIT-0",
  "Apache-2.0",
  "Apache-2.0 WITH LLVM-exception",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "0BSD",
  "ISC",
  "Zlib",
  "Unlicense",
  "CC0-1.0",
  "BSL-1.0",
  "Unicode-3.0",
  "Unicode-DFS-2016",
  "MPL-2.0",
  "CDLA-Permissive-2.0",
  "LGPL-3.0-only",
  "LGPL-3.0-or-later",
  "GPL-3.0-or-later",
  "AGPL-3.0-or-later",
  "OFL-1.1",
]);

/** SPDX-ish expression → allowed? (`/` is the old spelling of OR; AND binds tighter). */
export function allowed(expr) {
  const e = expr
    .replace(/[()]/g, " ")
    .replace(/\s*\/\s*/g, " OR ")
    .trim();
  return e
    .split(/\s+OR\s+/)
    .some((alt) =>
      alt.split(/\s+AND\s+/).every((id) => ALLOWED.has(id.trim())),
    );
}

function crates() {
  const text = execFileSync(
    "cargo",
    [
      "tree",
      "-e",
      "normal",
      "--prefix",
      "none",
      "-p",
      "musiquinhas-desktop",
      "--target",
      "all",
      "--format",
      "{p}|{l}",
    ],
    { cwd: root, encoding: "utf8", maxBuffer: 64 << 20 },
  );
  const map = new Map();
  for (const line of text.split("\n")) {
    const [p, l] = line.replace(" (*)", "").split("|");
    if (!p || p.startsWith("musiquinhas")) continue;
    const [name, version] = p.trim().split(" ");
    map.set(`${name} ${version}`, {
      name,
      version,
      license: (l ?? "").trim() || "UNKNOWN",
    });
  }
  return [...map.values()].sort((a, b) => a.name.localeCompare(b.name));
}

function npm() {
  const text = execFileSync("pnpm", ["licenses", "list", "--prod", "--json"], {
    cwd: join(root, "apps/desktop"),
    encoding: "utf8",
    shell: process.platform === "win32",
    maxBuffer: 64 << 20,
  });
  const out = [];
  for (const [license, pkgs] of Object.entries(JSON.parse(text))) {
    for (const p of pkgs)
      out.push({ name: p.name, version: p.versions.join(", "), license });
  }
  return out.sort((a, b) => a.name.localeCompare(b.name));
}

const rust = crates();
const js = npm();
const bad = [...rust, ...js].filter((d) => !allowed(d.license));
if (bad.length) {
  console.error("Licenças fora da lista permitida:");
  for (const d of bad) console.error(`  ${d.name} ${d.version}: ${d.license}`);
  process.exit(1);
}
console.log(
  `${rust.length} crates e ${js.length} pacotes npm, todas as licenças permitidas.`,
);

if (!checkOnly) {
  const table = (rows) =>
    rows.map((d) => `${d.name} ${d.version} — ${d.license}`).join("\n");
  const curated = readFileSync(join(root, "THIRD_PARTY_LICENSES.md"), "utf8");
  const doc = [
    "Musiquinhas — componentes de terceiros",
    "=======================================",
    "",
    "Musiquinhas é software livre sob a licença AGPL-3.0-or-later.",
    "Este arquivo lista os componentes de terceiros incluídos no app e suas licenças.",
    "",
    curated,
    "",
    "Bibliotecas Rust (geradas a partir do cargo tree)",
    "-------------------------------------------------",
    table(rust),
    "",
    "Pacotes JavaScript incluídos na interface",
    "-----------------------------------------",
    table(js),
    "",
  ].join("\n");
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, doc);
  console.log(`Escrito ${out}`);
}
