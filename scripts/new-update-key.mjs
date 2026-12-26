// Makes the key that Weft's updates are signed with, once in the life of the project.
//
//   node scripts/new-update-key.mjs
//
// It keeps the key in the folder .weft-release of your home folder, gives it to the "release"
// environment of the GitHub repository, and writes the public half into tauri.conf.json. Nobody
// else sees the private half. Needs `gh`, signed in as someone who owns the repository.
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const config = join(root, "apps/desktop/src-tauri/tauri.conf.json");
const folder = join(homedir(), ".weft-release");
const keyFile = join(folder, "updater.key");
const passwordFile = join(folder, "updater.password");
const run = (command, args, options = {}) =>
  execFileSync(command, args, { cwd: root, encoding: "utf8", stdio: ["pipe", "pipe", "inherit"], ...options });

const text = readFileSync(config, "utf8");
const current = JSON.parse(text).plugins.updater.pubkey;
if (current && !existsSync(keyFile)) {
  // Every installed Weft trusts the old key only, so a new one would end their updates.
  console.error(`Weft has a key already, and its private half is not in ${folder}.`);
  console.error("With a new key, no installed Weft could update any more. Look for your copy of the old one.");
  process.exit(1);
}

const repository = run("gh", ["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"]).trim();

if (!existsSync(keyFile)) {
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  const password = randomBytes(24).toString("base64url");
  writeFileSync(passwordFile, password, { mode: 0o600 });
  // Quiet, or it would print the password.
  run(`pnpm --silent tauri signer generate --ci -p ${password} -w "${keyFile}"`, [], {
    cwd: join(root, "apps/desktop"),
    shell: true,
    stdio: "pipe",
  });
}

run("gh", ["api", "--silent", "--method", "PUT", `repos/${repository}/environments/release`]);
for (const [name, file] of [
  ["TAURI_SIGNING_PRIVATE_KEY", keyFile],
  ["TAURI_SIGNING_PRIVATE_KEY_PASSWORD", passwordFile],
]) {
  run("gh", ["secret", "set", name, "--env", "release", "--repo", repository], {
    input: readFileSync(file, "utf8").trim(),
  });
}

const publicKey = readFileSync(`${keyFile}.pub`, "utf8").trim();
writeFileSync(config, text.replace(/("pubkey": )"[^"]*"/, `$1"${publicKey}"`));

console.log(`
The key is made, and ${repository} can sign releases with it.

1. Commit the change in tauri.conf.json. It is the public half.
2. Keep a copy of this folder somewhere safe that is not this computer:
   ${folder}
   Without it, no installed Weft can ever be updated by itself again. Whoever has it can make
   updates that every Weft accepts, so show it to nobody.
`);
