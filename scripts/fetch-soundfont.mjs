// Downloads the default SoundFont (GeneralUser GS v2.0.3) into the Tauri resources folder
// and verifies its SHA-256. The .sf2 is git-ignored; run `pnpm fetch:soundfont` once.
// See docs/adr/0008-soundfont-padrao.md.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const COMMIT = "684543d5e5efaef08d02be50dcda8d552478fa60"; // GeneralUser GS v2.0.3
const BASE = `https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/${COMMIT}`;
const FILES = [
  {
    url: `${BASE}/GeneralUser-GS.sf2`,
    out: "GeneralUser-GS.sf2",
    sha256: process.env.SF_SHA256_OVERRIDE ?? "9575028c7a1f589f5770fccc8cff2734566af40cd26ed836944e9a5152688cfe",
  },
  { url: `${BASE}/documentation/LICENSE.txt`, out: "GeneralUser-GS-LICENSE.txt" },
];

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dest = join(root, "apps/desktop/src-tauri/resources/soundfonts");
mkdirSync(dest, { recursive: true });

const sha = (buf) => createHash("sha256").update(buf).digest("hex");

for (const f of FILES) {
  const path = join(dest, f.out);
  if (existsSync(path) && (!f.sha256 || sha(readFileSync(path)) === f.sha256)) {
    console.log(`ok      ${f.out} (cached)`);
    continue;
  }
  process.stdout.write(`fetch   ${f.out} ... `);
  const res = await fetch(f.url);
  if (!res.ok) throw new Error(`${f.url}: HTTP ${res.status}`);
  const buf = Buffer.from(await res.arrayBuffer());
  const got = sha(buf);
  if (f.sha256 && got !== f.sha256) {
    throw new Error(`${f.out}: SHA-256 mismatch\n expected ${f.sha256}\n got      ${got}`);
  }
  writeFileSync(path, buf);
  console.log(`${(buf.length / 1e6).toFixed(1)} MB sha256=${got}`);
}
