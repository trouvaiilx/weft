---
title: Versioning
status: Active
created: 2026-12-23
updated: 2026-12-30
tags:
  - weft
  - versioning
  - releases
related:
  - "[[00-Home]]"
  - "[[Development-Log]]"
  - "[[Definition-of-Done]]"
  - "[[Persistence-and-Transport]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Versioning

Weft has one version for the whole codebase. It is written once, as `version` under `[workspace.package]` in the root `Cargo.toml`. The current version is `0.6.1`.

## 1. Who Reads It

| Reader | How |
|---|---|
| `weft-core`, `weft-sync`, `weft-eval`, `weft-desktop` | `version.workspace = true` in each `Cargo.toml` |
| The app and its installers | `tauri.conf.json` has no `version`, so Tauri takes the one of the `weft-desktop` crate |
| **Settings → About** | Asks the running app (`getVersion`); a browser has no app to ask and shows `Browser preview` |
| Windows file properties of `weft-desktop.exe` | Written by the Tauri build from the crate version |

`apps/desktop/package.json` is a private package and has no version either. `about.test.tsx` fails if a version comes back there or in `tauri.conf.json`. `spikes/move-tree-spike` is a finished experiment outside the workspace and keeps its own number.

## 2. When It Changes

Weft follows [Semantic Versioning](https://semver.org/). While it is below `1.0.0`:

| Change | Example | Next version |
|---|---|---|
| Something new, or something that stops working with older copies of Weft | Split view; a new `.weft` format | `0.3.0` |
| Fixes only | A crash, wrong text, a layout fault | `0.2.1` |
| Documentation, tests or tooling only | This note | No change |

The version goes up once per pull request that ships a change to the app, not once per commit. `1.0.0` is for the user to decide.

## 3. Numbers That Are Not the App's Version

These say whether two copies of Weft can read each other. Each has its own number and changes only when its format does; when one stops being compatible, the app's version goes up as in the first row above.

| Format | Where | Now |
|---|---|---|
| `.weft` archive | `WEFT_ARCHIVE_SCHEMA_VERSION`, `crates/weft-core/src/archive.rs` | `1` |
| LAN Sync | `WS_PATH` (`/weft/v1`), `crates/weft-sync/src/protocol.rs` | `1` |
| Live connections | `WIRE_VERSION`, `crates/weft-sync/src/live/mod.rs` | `1` |
| Invite codes | `INVITE_VERSION`, `crates/weft-sync/src/live/invite.rs` | `1` |
| The folder with the documents | `WORKSPACE_FORMAT`, `crates/weft-core/src/workspace_lock.rs` ([[Persistence-and-Transport]] §1.4) | `1` |

## 4. Making a Version

1. Change `version` in the root `Cargo.toml`, then run `cargo check --workspace` so `Cargo.lock` follows.
2. Give the version a dated heading in `CHANGELOG.md` and say what changed for the people who use Weft.
3. Update the number at the top of this note and the table below.
4. Run the gates in [[Definition-of-Done]] and open the pull request.
5. After it is merged, tag the merge commit on `main` as `v` and the version, for example `v0.4.0`. The tag makes GitHub build a draft release ([[Releasing]]).

Stage 7 evidence names the frozen baseline commit ([[Development-Log]] §9), not the version: a version can cover several commits.

## 5. Versions So Far

| Version | What it is |
|---|---|
| `0.1.0` | Everything up to `60e5d90` on `main`: Stages 6a to 6f. Never tagged. |
| `0.2.0` | The interface overhaul, split view, home page, change marks, one version for the codebase, and a licence. File format and protocols are those of `0.1.0`. |
| `0.3.0` | Clashing edits in the review: words several people changed at once, with a choice between their versions. File format and protocols are those of `0.1.0`. |
| `0.3.1` | The production-readiness fixes ([[Production-Readiness]]): one Weft per workspace, saves that report failure, damaged data contained, a narrower network surface. File format and protocols are those of `0.1.0`. |
| `0.4.0` | The first version that can be installed, and the first with a tag and a release: a logo, packages for each system and processor, opening `.weft` files from the file manager, updates. File format and protocols are those of `0.1.0`; the folder with the documents now says which format it has. |
| `0.5.0` | Tables in the section text. File format and protocols are those of `0.1.0`, but an older Weft cannot show or keep a table. |
| `0.6.0` | A graphite app icon, and on macOS one for light and one for dark mode; a fix for the display of live documents. File format and protocols are those of `0.5.0`. |
| `0.6.1` | A security update of `zbus`, a library that only the Linux app has. File format and protocols are those of `0.5.0`. |
