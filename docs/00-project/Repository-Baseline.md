---
title: Repository Baseline
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-0
  - baseline
  - environment
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Change-Log]]"
---

# Repository Baseline

> **Status:** `Confirmed` (Directly inspected and verified on `2026-12-09`)

This note records the verified starting state of the Weft repository and local development toolchain before Stage 1–6 execution.

---

## 1. Git & Initial Repository State

| Item | Verified Baseline State | Status |
|---|---|---|
| Workspace path | `c:\Users\Yuuji\weft` | `Confirmed` |
| Active branch | `main` | `Confirmed` |
| Initial commit | `ba3479b` (`init repo with empty readme`) | `Confirmed` |
| Initial `README.md` | 0-byte empty file at `ba3479b` (populated in commit `9f1a6c8`) | `Confirmed` |
| Pre-existing `.gitignore` | None at `ba3479b`; root `.gitignore` added in commit `9f1a6c8` | `Confirmed` |
| Pre-existing Rust / JS code | None (`Cargo.toml`, `package.json`, `crates/`, `apps/` not yet created) | `Confirmed` |
| Pre-existing dependencies | Zero pre-installed project Rust crates or Node packages | `Confirmed` |

---

## 2. Obsidian Vault Layout

- **Vault Configuration Root:** `.obsidian/` exists at the repository root (`c:\Users\Yuuji\weft\.obsidian\`), containing `app.json`, `appearance.json`, `core-plugins.json`, `graph.json`, and ephemeral `workspace.json`.
- **Git Hygiene:** Root `.gitignore` excludes Rust `target/`, Node `node_modules/` and `dist/`, Tauri generated outputs (`apps/desktop/src-tauri/target/`, `apps/desktop/src-tauri/gen/`), `.superpowers/` scratch files, and `.obsidian/workspace.json` / `.obsidian/workspace-mobile.json` / `.obsidian/cache`.
- **Stage 0 Entry Docs:** Commit `9f1a6c8` introduced `.gitignore`, `README.md`, [[Project-Outline-Reference]], and [[2026-12-09-weft-design]].

---

## 3. Verified Host Toolchain (`2026-12-09`)

All toolchain checks were executed directly on the development host on `2026-12-09`:

| Tool | Verified Output / Version | Status |
|---|---|---|
| Host OS | Windows (PowerShell 5.1 shell environment) | `Confirmed` |
| Rust compiler (`rustc --version`) | `rustc 1.98.1 (48a229cea 2026-09-01)` | `Confirmed` |
| Cargo (`cargo --version`) | `cargo 1.98.1 (797e8a9bc 2026-08-05)` | `Confirmed` |
| Node.js (`node --version`) | `v24.21.0` | `Confirmed` |
| pnpm (`pnpm --version`) | `12.11.2` | `Confirmed` |

---

## 4. Target Platforms & External Reference Inputs

- **Target Desktop Platforms:** Windows, macOS, and Linux (per [[Project-Outline-Reference]], to be validated using a second device or virtual machines). (`Confirmed`)
- **External Source Inputs (Outside Repo at Baseline):**
  - `c:\Users\Yuuji\Downloads\E2400077_E2400067_E2400072_BIT304 - Project Outline.md` (mirrored verbatim in [[Project-Outline-Reference]]). (`Confirmed`)
  - `c:\Users\Yuuji\Downloads\FYP_AI_Agent_Master_Prompt.md` (staged delivery guide referenced by [[2026-12-09-weft-design]]). (`Confirmed`)
- **Deferred Crate & Package Pinning:** Exact `automerge`, `tauri`, LAN transport, `mdns-sd`, `proptest`, `criterion`, and frontend dependency versions are intentionally deferred to Stage 1 verification and Stage 3 ADRs (tracked under `OQ-06` in [[Open-Questions-and-Assumptions]]). (`Open question`)
