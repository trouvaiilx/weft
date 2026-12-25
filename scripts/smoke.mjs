// Starts an installed Weft with a .weft file, as a file manager does, and waits until the
// document is in its workspace. That takes a window whose page runs and talks to the app.
//
//   node scripts/smoke.mjs <program> [--id io.weft.desktop] [--shot picture.png]
//
// It writes into the workspace of the app with this id, so it refuses one that is in use.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [program, ...rest] = process.argv.slice(2);
const option = (name) => rest[rest.indexOf(name) + 1 || rest.length];
const id = option("--id") ?? "io.weft.desktop";
const shot = option("--shot");
const SECONDS = 90;

const data = {
  win32: () => process.env.APPDATA,
  darwin: () => join(homedir(), "Library/Application Support"),
}[process.platform]?.() ?? process.env.XDG_DATA_HOME ?? join(homedir(), ".local/share");
const workspace = join(data, id, "workspace");
if (existsSync(join(workspace, "local_profile.json"))) {
  console.error(`There is a Weft workspace in ${workspace} already. This test does not touch it.`);
  process.exit(2);
}

// Someone who has given their name, or the file would wait for it.
mkdirSync(workspace, { recursive: true });
writeFileSync(
  join(workspace, "local_profile.json"),
  JSON.stringify({
    local_user_id: "3f0e2a52-6b1c-4f0e-9d35-0c7f3b1c9a10",
    actor_id_hex: "a1b2c3d4e5f60718293a4b5c6d7e8f90",
    display_name: "Smoke Test",
    updated_at_ms: Date.now(),
  })
);

const sample = resolve(dirname(fileURLToPath(import.meta.url)), "../samples/campus-hackathon-plan.weft");
const document = join(workspace, "docs", JSON.parse(readFileSync(sample, "utf8")).doc_id);
const app = spawn(program, [sample], { stdio: "inherit" });
let ended = null;
app.on("error", (error) => (ended = error.message));
app.on("exit", (code, signal) => (ended = `it ended with ${code ?? signal}`));

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const started = Date.now();
while (!existsSync(document) && !ended && Date.now() - started < SECONDS * 1000) await sleep(250);
const opened = existsSync(document);
const seconds = ((Date.now() - started) / 1000).toFixed(1);
// Long enough to draw the document, and to notice a Weft that ends right after.
if (opened) await sleep(4000);
if (shot) takePicture(shot);

const wasRunning = !ended;
app.kill();
if (!opened || !wasRunning) {
  console.error(`Weft did not open the document: ${ended ?? `nothing after ${SECONDS} s`}`);
  process.exit(1);
}
console.log(`Weft opened the document in ${seconds} s.`);

function takePicture(file) {
  const powershell = `Add-Type -AssemblyName System.Windows.Forms,System.Drawing
    $s = [Windows.Forms.SystemInformation]::VirtualScreen
    $b = New-Object Drawing.Bitmap $s.Width, $s.Height
    [Drawing.Graphics]::FromImage($b).CopyFromScreen($s.Location, [Drawing.Point]::Empty, $s.Size)
    $b.Save('${resolve(file)}')`;
  const [command, args] = {
    win32: ["powershell", ["-NoProfile", "-Command", powershell]],
    darwin: ["screencapture", ["-x", file]],
  }[process.platform] ?? ["import", ["-window", "root", file]];
  try {
    execFileSync(command, args, { stdio: "inherit" });
  } catch (error) {
    console.error(`No picture: ${error.message}`);
  }
}
