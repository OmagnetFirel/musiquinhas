// Downloads the PDFium shared library (bblanchon/pdfium-binaries, chromium/8125 — the
// version pdfium-render 0.9 targets) for the current OS into the Tauri resources folder,
// verifying the SHA-256 published by the release. See docs/adr/0011-pdf-e-omr.md.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const BASE = "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8125";
const ASSETS = {
  win32: {
    file: "pdfium-win-x64.tgz",
    sha256: "9a964261760cff52570aabf038ab346d3a5034dd8b30d0d5fe8861235d356b8b",
    lib: "bin/pdfium.dll",
    out: "pdfium.dll",
  },
  darwin: {
    file: "pdfium-mac-univ.tgz",
    sha256: "0cf06803b9a4acc489fc967a1b05990622ca1cf41fa027ff9cc89eeab9b19279",
    lib: "lib/libpdfium.dylib",
    out: "libpdfium.dylib",
  },
  linux: {
    file: "pdfium-linux-x64.tgz",
    sha256: "e1c3ce6e270cb5e0c20816b379ad9f2c1309972697c505f508de92bf5e7d6659",
    lib: "lib/libpdfium.so",
    out: "libpdfium.so",
  },
};

const asset = ASSETS[process.platform];
if (!asset) throw new Error(`unsupported platform ${process.platform}`);

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dest = join(root, "apps/desktop/src-tauri/resources/pdfium");
mkdirSync(dest, { recursive: true });
const target = join(dest, asset.out);

if (existsSync(target)) {
  console.log(`ok      ${asset.out} (cached)`);
  process.exit(0);
}

process.stdout.write(`fetch   ${asset.file} ... `);
const res = await fetch(`${BASE}/${asset.file}`);
if (!res.ok) throw new Error(`HTTP ${res.status}`);
const buf = Buffer.from(await res.arrayBuffer());
const got = createHash("sha256").update(buf).digest("hex");
if (got !== asset.sha256) throw new Error(`SHA-256 mismatch: expected ${asset.sha256}, got ${got}`);

const tmp = mkdtempSync(join(tmpdir(), "pdfium-"));
try {
  const tgz = join(tmp, asset.file);
  writeFileSync(tgz, buf);
  // bsdtar ships with Windows 10+, macOS and Linux.
  execFileSync("tar", ["-xzf", asset.file, asset.lib, "LICENSE"], { cwd: tmp });
  copyFileSync(join(tmp, asset.lib), target);
  copyFileSync(join(tmp, "LICENSE"), join(dest, "PDFIUM-LICENSE.txt"));
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
console.log(`${(buf.length / 1e6).toFixed(1)} MB ok`);
