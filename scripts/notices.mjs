// Writes THIRD-PARTY-LIBRARIES.txt: every library that is built into Weft, with its licence.
// Installers ship the file. `--check` fails when it is out of date instead of writing it.
//
//   cargo install cargo-about --locked --features cli --version 0.9.3
//   node scripts/notices.mjs [--check]
import { execFileSync, execSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const file = join(root, "THIRD-PARTY-LIBRARIES.txt");
const output = { encoding: "utf8", maxBuffer: 1 << 28 };
const byName = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** Licence text -> the libraries that come with exactly this text. */
const licences = new Map();
function add(id, text, library) {
  const clean = text.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").trim();
  const entry = licences.get(clean) ?? { ids: new Set(), libraries: new Set() };
  entry.ids.add(id);
  entry.libraries.add(library);
  licences.set(clean, entry);
}

const rust = JSON.parse(
  execFileSync("cargo", ["about", "generate", "--format", "json", "--locked", "--fail"], {
    ...output,
    cwd: join(root, "apps/desktop/src-tauri"),
  })
);
const own = (name) => name.startsWith("weft-");
for (const { id, text, used_by } of rust.licenses) {
  for (const { crate } of used_by) {
    if (own(crate.name)) continue;
    const from = crate.repository ?? `https://crates.io/crates/${crate.name}`;
    add(id, text, `${crate.name} ${crate.version} (${from})`);
  }
}

const desktop = join(root, "apps/desktop");
const packages = JSON.parse(execSync("pnpm licenses list --prod --json", { ...output, cwd: desktop }));
for (const { name, versions, paths, license, homepage } of Object.values(packages).flat()) {
  for (const [i, path] of paths.entries()) {
    const found = readdirSync(path).filter((f) => /^(licen[cs]e|copying|notice)/i.test(f));
    const from = homepage ?? `https://www.npmjs.com/package/${name}`;
    const text =
      found.sort(byName).map((f) => readFileSync(join(path, f), "utf8")).join("\n\n") ||
      `${name} comes without a copy of its licence. Its package names ${license}.`;
    add(license, text, `${name} ${versions[i] ?? versions[0]} (${from})`);
  }
}

const entries = [...licences].map(([text, { ids, libraries }]) => ({
  text,
  ids: [...ids].sort(byName).join(", "),
  libraries: [...libraries].sort(byName),
}));
entries.sort((a, b) => byName(a.ids, b.ids) || byName(a.libraries[0], b.libraries[0]));
const total = new Set(entries.flatMap((entry) => entry.libraries)).size;

const rule = "=".repeat(80);
const out = `Libraries built into Weft

${total} libraries of other people are part of Weft, on one system or another. Each stays under
its own licence, printed below after the libraries that use it. The address behind a library
is where its source code is. Weft uses all of them unchanged.

Fonts are in THIRD-PARTY-NOTICES.md. Written by scripts/notices.mjs; do not edit.

${entries.map((e) => `${rule}\n${e.ids}\n\n${e.libraries.map((l) => `  ${l}`).join("\n")}\n${rule}\n\n${e.text}\n`).join("\n")}`;

if (!process.argv.includes("--check")) {
  writeFileSync(file, out);
  console.log(`${total} libraries, ${entries.length} licence texts`);
} else if (!existsSync(file) || readFileSync(file, "utf8").replace(/\r\n/g, "\n") !== out) {
  console.error("THIRD-PARTY-LIBRARIES.txt is out of date. Run: node scripts/notices.mjs");
  process.exit(1);
}
