# Weft

**Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust**

Weft is an offline-first, review-oriented synchronization layer built in Rust on top of the Automerge CRDT engine for tree-structured collaborative documents (`add`, `delete`, `rename`, `edit`, and `move`). Delivered as a cross-platform Tauri desktop application, it surfaces synchronized changes since each peer's `last-seen` checkpoint as attributed, reviewable semantic diffs rather than silently merged updates.

## Project Status

- **Current Stage:** Stage 6 implementation is complete (the Rust crates and the desktop app, including document rename and local delete), followed by a UX polish pass and Stage 6e: section text with basic formatting (headings, lists, quotes, bold, italic, strikethrough, code and links that open in your browser on Ctrl+click), stored and synced as Automerge marks and reviewed as part of an edit. Stage 7, the evaluation, is next. See [docs/00-Home.md](docs/00-Home.md) for details.
- **Context:** BIT304 Final Year Project I (`E2400077`, `E2400067`, `E2400072`)

## Repository Layout

- `crates/weft-core`: documents, projection, semantic diff, review digest, `.weft` archives (no networking).
- `crates/weft-sync`: direct LAN transport (WebSocket sync, optional mDNS discovery).
- `crates/weft-eval`: benchmarks, probes and evaluation harnesses.
- `apps/desktop`: the desktop app; a React + Vite frontend in `src/` and the Tauri v2 shell in `src-tauri/` (crate `weft-desktop`).
- `docs/`: the Obsidian vault (requirements, architecture, plans, logs).
- `samples/`: documents for trying the app.

## Running the Desktop App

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

`pnpm tauri dev` does not work here: the Tauri CLI (`@tauri-apps/cli`) is not a project dependency, so there is no `tauri` command. The two commands above do the same job.

**Browser-only preview:** with just the dev server running, open `http://localhost:1420` in a browser. Outside the native window the app runs on a built-in mock workspace with sample documents and no Rust backend, so nothing is saved. That is handy for UI work. Add `?expand=all` to the address to open every outline section.

**Where your data lives:** the app keeps its workspace in the per-user app data folder for `io.weft.desktop`: `%APPDATA%\io.weft.desktop\workspace` on Windows, `~/Library/Application Support/io.weft.desktop/workspace` on macOS and `~/.local/share/io.weft.desktop/workspace` on Linux.

## Trying It with Colleagues

`samples/campus-hackathon-plan.weft` is a made-up document for team testing. In its story, Avery drafted a hackathon plan; Noor and Daniel each edited a copy offline (both changed **3.1 Catering**) and then synced. Everyone who imports the file gets the same document, so you can sync it with each other afterwards.

1. Each person runs the app and sets a display name when it asks on first launch.
2. In the sidebar, open the **Documents** menu, choose **Import .weft…** and pick the file. Then open **Campus Hackathon Plan**. The review drawer lists 6 changes since Avery's draft: the document rename, a Catering edit by both Noor and Daniel (flagged for a closer look), a section that was moved and renamed, a new section, a renamed section and a deleted one. Each section change carries its author's note. **Mark reviewed** clears them.
3. Make edits, then sync. One person opens **LAN Sync** in the title bar and ticks the document under **Share from this device**; sharing lasts until that app closes. Everyone else opens **LAN Sync**, enters that person's IP address (from `ipconfig` on Windows) and the port shown at the bottom of their sidebar (`0.0.0.0:<port>`) under **Connect to a peer**, then chooses **Fetch catalog** and **Sync**. Windows may ask whether `weft-desktop` can use the network: allow it on private networks.

A document can't be imported twice on the same computer. To start over, delete it from the sidebar and import the file again.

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

## Key Documentation

- **Obsidian Vault Entry Point:** [docs/00-Home.md](docs/00-Home.md)
- **Approved System Design Specification:** [docs/superpowers/specs/2026-12-09-weft-design.md](docs/superpowers/specs/2026-12-09-weft-design.md)
- **Confirmed Project Outline Reference:** [docs/00-project/Project-Outline-Reference.md](docs/00-project/Project-Outline-Reference.md)
