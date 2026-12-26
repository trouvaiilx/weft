// Turns the packages of every system into a release: signs what Weft installs by itself, writes
// the list that Weft reads to find it (latest.json), the checksums, and the text of the release.
//
//   node scripts/release.mjs check <vX.Y.Z>     before building: is this version ready?
//   node scripts/release.mjs <folder with the packages>
//
// The second needs TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (file) => readFileSync(join(root, file), "utf8");
const fail = (message) => {
  console.error(message);
  process.exit(1);
};

const version = read("Cargo.toml").match(/^\[workspace\.package\][^[]*?^version = "([^"]+)"/ms)?.[1];
const updater = JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json")).plugins.updater;
const repository = updater.endpoints[0].match(/^https:\/\/github\.com\/[^/]+\/[^/]+/)[0];

/** What CHANGELOG.md says about this version. */
const notes = read("CHANGELOG.md")
  .split(/^## /m)
  .find((section) => section.startsWith(`[${version}]`))
  ?.replace(/^.*\n/, "")
  .trim();
if (!notes) fail(`CHANGELOG.md says nothing about ${version}.`);
if (!updater.pubkey) fail("tauri.conf.json has no updater key. See docs/06-implementation/Releasing.md.");

if (process.argv[2] === "check") {
  if (process.argv[3] !== `v${version}`) fail(`The tag is ${process.argv[3]}, but Cargo.toml has ${version}.`);
  console.log(`Weft ${version} is ready to be built.`);
  process.exit(0);
}

/**
 * Every file of a release, with the names under which Weft looks for its update. A Mac gets the
 * app for both processors, so that it goes on working when its documents move to another Mac.
 */
const FILES = {
  [`Weft_${version}_x64-setup.exe`]: ["windows-x86_64-nsis"],
  [`Weft_${version}_arm64-setup.exe`]: ["windows-aarch64-nsis"],
  [`Weft_${version}_x86-setup.exe`]: ["windows-i686-nsis"],
  [`Weft_${version}_universal.dmg`]: [],
  [`Weft_${version}_aarch64.dmg`]: [],
  [`Weft_${version}_x64.dmg`]: [],
  [`Weft_${version}_universal.app.tar.gz`]: ["darwin-aarch64-app", "darwin-x86_64-app"],
  [`Weft_${version}_amd64.AppImage`]: ["linux-x86_64-appimage"],
  [`Weft_${version}_aarch64.AppImage`]: ["linux-aarch64-appimage"],
  // Weft does not install these itself, but it has to find them to know that there is an update.
  [`Weft_${version}_amd64.deb`]: ["linux-x86_64-deb"],
  [`Weft_${version}_arm64.deb`]: ["linux-aarch64-deb"],
  [`Weft_${version}_i386.deb`]: ["linux-i686-deb"],
  [`Weft_${version}_armhf.deb`]: ["linux-armv7-deb"],
  [`Weft_${version}_riscv64.deb`]: ["linux-riscv64-deb"],
  [`Weft-${version}-1.x86_64.rpm`]: ["linux-x86_64-rpm"],
  [`Weft-${version}-1.aarch64.rpm`]: ["linux-aarch64-rpm"],
  [`Weft-${version}-1.i386.rpm`]: ["linux-i686-rpm"],
  [`Weft-${version}-1.armhfp.rpm`]: ["linux-armv7-rpm"],
  [`Weft-${version}-1.riscv64.rpm`]: ["linux-riscv64-rpm"],
};

const folder = resolve(process.argv[2] ?? fail("Which folder?"));
const found = readdirSync(folder);
const missing = Object.keys(FILES).filter((name) => !found.includes(name));
const unknown = found.filter((name) => !(name in FILES));
if (missing.length + unknown.length > 0) {
  fail(`Missing: ${missing.join(", ") || "none"}\nNot expected: ${unknown.join(", ") || "none"}`);
}

const platforms = {};
for (const [name, targets] of Object.entries(FILES)) {
  if (targets.length === 0) continue;
  const file = join(folder, name);
  // The signature also holds the version, so that nobody can offer an old Weft as a new one.
  execFileSync("pnpm", ["tauri", "signer", "sign", "--app-version", version, file], {
    cwd: join(root, "apps/desktop"),
    stdio: ["ignore", "ignore", "inherit"],
    shell: process.platform === "win32",
  });
  const signature = readFileSync(`${file}.sig`, "utf8").trim();
  rmSync(`${file}.sig`);
  checkKey(name, signature);
  const url = `${repository}/releases/download/v${version}/${name}`;
  for (const target of targets) platforms[target] = { signature, url };
}

/** A signature of another key than the one in the app would make every update fail. */
function checkKey(name, signature) {
  // Line 2 of both: the algorithm (2 bytes), then the number of the key (8 bytes).
  const id = (text) =>
    Buffer.from(Buffer.from(text, "base64").toString().split("\n")[1], "base64").toString("hex", 2, 10);
  if (id(signature) !== id(updater.pubkey)) fail(`${name} was signed with another key than the app has.`);
}

writeFileSync(
  join(folder, "latest.json"),
  `${JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms }, null, 2)}\n`
);
const sums = Object.keys(FILES)
  .map((name) => `${createHash("sha256").update(readFileSync(join(folder, name))).digest("hex")}  ${name}\n`)
  .join("");
writeFileSync(join(folder, "SHA256SUMS"), sums);
writeFileSync(join(folder, "../release-notes.md"), `${notes}\n\n${read(".github/release-notes.md")}`);
console.log(`Signed Weft ${version}: ${Object.keys(platforms).length} kinds of installation can update to it.`);
