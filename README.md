# <picture><source media="(prefers-color-scheme: dark)" srcset="design/brand/lockup-dark.svg"><img src="design/brand/lockup.svg" alt="Weft" height="72"></picture>

**Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust**

Weft is a local-first desktop app for writing and reviewing structured documents together. Documents are saved on your computer and work offline. Sharing is up to you, one document at a time: LAN Sync on your local network, or live editing, which also works over the internet.

Underneath is an offline-first, review-oriented synchronization layer built in Rust on the Automerge CRDT engine for tree-structured documents (`add`, `delete`, `rename`, `edit`, and `move`). It shows what changed since you last looked as attributed, reviewable semantic diffs instead of merging silently.

## Project Status

- **Current Stage:** Stage 6 implementation is complete (the Rust crates and the desktop app, including document rename and local delete), followed by a UX polish pass and Stage 6e: section text with basic formatting (headings, lists, quotes, bold, italic, strikethrough, code and links that open in your browser on Ctrl+click), stored and synced as Automerge marks and reviewed as part of an edit. Stage 6f (not yet tried between two real computers) adds opt-in live collaboration over the local network and the internet: invite people with a code, see their cursors with first names, who is here and where, and their changes as they type; it also fixes a bug where a colleague's sync did not show up in your review drawer until you synced back. The interface has since been overhauled, with a home page to start from and a split view for working in up to four sections or documents at once, and the review now shows where several people changed the same words and lets you choose which version to keep. Stage 7, the evaluation, is next. See [docs/00-Home.md](docs/00-Home.md) for details.
- **Version:** `0.4.0` ([CHANGELOG.md](CHANGELOG.md)). It is written once, in the root `Cargo.toml`; [Versioning](docs/06-implementation/Versioning.md) says when it changes.
- **Context:** BIT304 Final Year Project I (`E2400077`, `E2400067`, `E2400072`)

## Installing Weft

Get it from the [release page](https://github.com/trouvaiilx/weft/releases/latest), once the first release is there. There are packages for Windows, macOS and Linux, on every processor that Weft can be built for. They are not signed with a paid certificate, so Windows and macOS warn at the first start: [Installing Weft](docs/guides/Installing-Weft.md) says what to do, and how to check that a file is genuine.

An installed Weft looks for a newer version once a day and installs it when you say so. Removing Weft keeps your documents.

## Repository Layout

- `crates/weft-core`: documents, projection, semantic diff, review digest, `.weft` archives (no networking).
- `crates/weft-sync`: direct LAN transport (WebSocket sync, optional mDNS discovery).
- `crates/weft-eval`: benchmarks, probes and evaluation harnesses.
- `apps/desktop`: the desktop app; a React + Vite frontend in `src/` and the Tauri v2 shell in `src-tauri/` (crate `weft-desktop`).
- `docs/`: the Obsidian vault (requirements, architecture, plans, logs) and, in `docs/guides/`, help for people who use Weft.
- `design/brand/`: the logo and the icons.
- `scripts/`: building, testing and publishing the packages.
- `samples/`: documents for trying the app.
- `.github/`: the checks that run on every pull request, the workflow that makes a release, and the forms for issues and pull requests.

## Running the Desktop App from Source

**You need:** Rust (stable; developed on `1.100.1`), Node.js (`24`) with pnpm, and the Tauri v2 system prerequisites for your OS (on Windows, WebView2, which Windows 11 already has).

Install the frontend packages once, from the repository root:

```powershell
pnpm --dir apps/desktop install --frozen-lockfile
```

Then run the app with two terminals, both from the repository root:

1. Start the frontend dev server (Vite, `http://localhost:1420`) and leave it running:

   ```powershell
   pnpm --dir apps/desktop dev
   ```

2. Build and open the native window:

   ```powershell
   cargo run -p weft-desktop
   ```

A debug build of `weft-desktop` loads its interface from the dev server, so start step 1 first. Frontend edits reload in the window straight away; after Rust changes, stop step 2 and run it again.

`pnpm tauri dev`, in `apps/desktop`, does both in one terminal. `pnpm tauri build` makes the packages for the system you are on; [Packaging](docs/06-implementation/Packaging.md) has the others.

**Browser-only preview:** with just the dev server running, open `http://localhost:1420` in a browser. Outside the native window the app runs on a built-in mock workspace with sample documents and no Rust backend, so nothing is saved. That is handy for UI work, and it is where to use the browser's developer tools: the app window has them, and the webview's other shortcuts, turned off (`devtools` and `browserAcceleratorKeys` in `apps/desktop/src-tauri/tauri.conf.json`; set `devtools` to `true` locally if you need to inspect the native window). Add `?expand=all` to the address to open every outline section.

**Where your data lives:** the app keeps its workspace in the per-user app data folder for `io.weft.desktop`: `%APPDATA%\io.weft.desktop\workspace` on Windows, `~/Library/Application Support/io.weft.desktop/workspace` on macOS and `~/.local/share/io.weft.desktop/workspace` on Linux.

## Trying It with Colleagues

`samples/campus-hackathon-plan.weft` is a made-up document for team testing. In its story, Avery drafted a hackathon plan; Noor and Daniel each edited a copy offline (both changed **3.1 Catering**) and then synced. Everyone who imports the file gets the same document, so you can sync it with each other afterwards.

1. Each person runs the app and sets a display name when it asks on first launch.
2. On the home page, choose **Import .weft** (or press `Ctrl+O`) and pick the file. Then open **Campus Hackathon Plan**. The review drawer lists 6 changes since Avery's draft: the document rename, a Catering edit by both Noor and Daniel (flagged for a closer look), a section that was moved and renamed, a new section, a renamed section and a deleted one. Each section change carries its author's note. Open a change to read it; **Go to section** shows it marked in the text. **Mark reviewed** clears them.
3. Make edits, then sync. One person opens **LAN Sync** in the sidebar and ticks the document under **Share from this device**; sharing lasts until that app closes. Everyone else opens **LAN Sync**, enters that person's IP address (from `ipconfig` on Windows) and the port shown in that person's **LAN Sync** window (`0.0.0.0:<port>`, there once something is shared) under **Connect to a peer**, then chooses **Fetch catalog** and **Sync**. Windows may ask whether `weft-desktop` can use the network: allow it on private networks.

A document can't be imported twice on the same computer. To start over, delete it from the sidebar and import the file again.

### Editing together live

Live collaboration is optional and per document; LAN Sync above keeps working as before.

1. Open a document and choose **Go live** at the top of its pane (or **Go live…** in the document's menu). Copy the invite code and send it to the people you want to work with. Anyone with the code can join and edit, on the same network or elsewhere on the internet, until you choose **New invite…**.
2. Each of them, on a Weft with live collaboration and a display name set, chooses **Join a live document** in the sidebar, pastes the code and chooses **Join**. Keep Weft open while they join: the code points to your computer. The document is copied to their computer and opens live.
3. Everyone's changes appear as they type. Collaborators' cursors carry their first name and fade after a few seconds without activity; the outline shows where each person is; the people at the top of the pane open a panel with each person's connection (Local network, Direct or Relay), latency, and **Follow**. In Review mode the review drawer fills in on its own, including checkpoint notes.
4. **Stop live** in that panel or the document's menu takes you out; the others stay live, and the document stays on your computer. **Go live** again continues where you left off: same code, and the same people reconnect on their own. No one needs to paste the code twice, unless someone chose **New invite…**, in which case Weft tells you the old code no longer works and who to ask.

When two computers can't reach each other directly, the connection goes through a public relay run by n0, the makers of iroh. The relay forwards encrypted traffic and can't read your documents, but it sees your IP address. Keep a document off live if that matters. Windows may ask whether `weft-desktop` can use the network: allow it.

### Working in several panes

Drag a document or a section from the sidebar onto the left, right, top or bottom of the editor to open it beside what you are reading; drop it in the middle to open it there instead. **Open in Split View** in its right-click or **⋯** menu does the same. You can have up to four panes, side by side, stacked or both.

- Each pane keeps its own document, section, place in the outline and review drawer. Two panes can show the same document; what you type in one appears in the other.
- Drag the line between panes to resize them (double-click for equal sizes). Drag a pane by the dots at its left end to move it, or click them for its menu.
- `Ctrl+\` splits right, `Ctrl+Shift+\` down, `Ctrl+1` to `Ctrl+4` go to a pane, `Ctrl+Shift+W` closes one and `Ctrl+Shift+T` brings it back. On macOS use `⌘`.

The next time you open Weft, the home page offers to reopen them.

### Keyboard shortcuts

`Ctrl+/` lists every shortcut and lets you search them by name or by pressing the keys. The ones worth knowing first:

| Keys | What they do |
|---|---|
| `Ctrl+N` | Home page, ready for a new document |
| `Ctrl+O` | Import a `.weft` file |
| `Ctrl+F`, then `Ctrl+G` | Find in the document, then the next match |
| `Alt+↑`, `Alt+↓` | Previous and next section |
| `Ctrl+Shift+Enter` | New section below |
| `Ctrl+Shift+D` | Show or hide the review digest |
| `F11` | Full screen |

On macOS use `⌘` for `Ctrl`, `⌥⌘` for `Alt` with the arrows, and `⌃⌘F` for full screen.

## Checks

```powershell
cargo fmt --all -- --check
```

```powershell
cargo clippy --workspace --all-targets --locked -- -D warnings
```

```powershell
cargo test --workspace --locked
```

```powershell
pnpm --dir apps/desktop typecheck
```

```powershell
pnpm --dir apps/desktop test
```

```powershell
pnpm --dir apps/desktop build
```

The same checks run on GitHub for every pull request and on `main` (`.github/workflows/checks.yml`): the frontend on Linux, the Rust workspace on Windows, macOS and Linux. There, the libraries are also checked for known faults and for a complete `THIRD-PARTY-LIBRARIES.txt`. A pull request that touches the packaging also builds and tries every package (`.github/workflows/release.yml`).

## License

Weft is Copyright 2026 The Weft Authors, under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). You may use, change and share it for any noncommercial purpose, including study, teaching and research; whoever gets a copy from you must get the license and its `Required Notice` line too. Commercial use needs separate permission. Because of that limit, Weft is source-available rather than open source. What you write in Weft is yours; the license covers the app, not your documents.

The bundled fonts keep their own license, the SIL Open Font License 1.1, which has no such limit: see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), or **Settings → About** in the app.

## Taking Part

[CONTRIBUTING.md](CONTRIBUTING.md) says how to report a fault or propose a change, [SECURITY.md](SECURITY.md) how to report a security problem, and the [Code of Conduct](CODE_OF_CONDUCT.md) how we treat each other.

## Key Documentation

- **Installing Weft:** [docs/guides/Installing-Weft.md](docs/guides/Installing-Weft.md)
- **Packaging and Releasing:** [Packaging](docs/06-implementation/Packaging.md), [Releasing](docs/06-implementation/Releasing.md)
- **Obsidian Vault Entry Point:** [docs/00-Home.md](docs/00-Home.md)
- **Approved System Design Specification:** [docs/superpowers/specs/2026-12-09-weft-design.md](docs/superpowers/specs/2026-12-09-weft-design.md)
- **Confirmed Project Outline Reference:** [docs/00-project/Project-Outline-Reference.md](docs/00-project/Project-Outline-Reference.md)
