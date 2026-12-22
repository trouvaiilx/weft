# Weft Stage 6f (Live Collaboration over LAN and Internet) Implementation Plan

> **For agentic workers:** Implement task by task on `stage-6f-live-collaboration`. Steps use checkbox (`- [ ]`) syntax for tracking. Every commit updates the docs its change affects, in that same commit.

**Goal:** Let 3–10+ people edit the same document in real time across the LAN and the internet, with live carets and presence, while keeping Weft offline-first and every document on its owners' computers; and fix the reported bug where simultaneous edits did not reach each other's review digest without a manual catalog fetch and sync.

**Architecture:** A `live` module in `weft-sync` runs one iroh endpoint per installation and a room per live document: a full mesh of QUIC links, each running the Automerge sync protocol continuously, plus presence and activity frames. `weft-core` gains a live sync API (staged joins, per-link sync states, in-memory commits, Automerge cursors) and a three-way body merge; it stays free of networking. The desktop shell adds `LiveHub` (lazy node, persistence under `<workspace>/live/`, commit throttle), an `EventBridge` that also reports inbound on-demand syncs, and ten commands. The frontend adds a selector-based live store, remote carets, presence UI, follow, notices, invite and join dialogs, live refresh and base-aware saves. Decisions are recorded in [[ADR-0011-Live-Collaboration-over-iroh]].

**Tech Stack:** Stage 6e stack plus, in `weft-sync` only: `iroh` `1.7.0` (MIT OR Apache-2.0, with its transitive dependencies such as `iroh-relay` and `noq`), `blake3` `1` (CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception), `base64` `0.22` (MIT OR Apache-2.0), and the workspace's `automerge` `0.12.0`. No new npm packages: events use `@tauri-apps/api/event`, already present. `Cargo.lock` changes only by these crates and their dependencies (`NFR-011`).

**Spec & Direction Authority:** user decisions of `2026-12-21` (recorded in [[ADR-0011-Live-Collaboration-over-iroh]] and as a dated amendment in [[2026-12-09-weft-design]] and [[Scope-and-Boundaries]]), [[Functional-Requirements]] (`FR-037`..`FR-046`), [[Non-Functional-Requirements]] (`NFR-013`..`NFR-015`), [[Use-Case-Catalogue]] (`UC-043`..`UC-051`), [[Acceptance-Criteria]] (`AC-052`..`AC-064`), `DESIGN.md`.

---

## Decisions (user, `2026-12-21`)

1. **Internet path: iroh P2P.** Direct QUIC with hole punching, encrypted relay fallback; no server Weft runs.
2. **Live is opt-in per document ("Go live").** On-demand LAN sync stays exactly as it is, so the usability study can run on it. A live document gets the same live editing, carets and presence in Review and SilentMerge; only Review shows the live-updating digest.
3. **Access: an invite code with a random secret, for everyone**, on the LAN and the internet. No accounts or passwords; names stay self-asserted.
4. **Features:** live carets with first names that fade when idle, a connected-people count and avatars (base scope), plus presence in the outline, follow a collaborator, activity notices, and connection details (path, latency, edits waiting to send).
5. **The reported LAN bug is fixed at its root causes** ([[ADR-0011-Live-Collaboration-over-iroh]] Context): inbound on-demand syncs now refresh the receiving window, and body saves are base-aware so a stale editor never reverts a merged change.
6. Scope change recorded as a dated amendment of the spec's non-goals (relays, access control, presence and notifications) and of its sync cadence, with the original wording kept.
7. No `Co-Authored-By` trailer; nothing committed, pushed or merged until the user says so. Stage 7 starts only after the user says the product is polished.

## Global Constraints

- `cargo tree -p weft-core --locked` stays free of `tauri`, `tokio`, `tungstenite`, `mdns-sd` and `iroh` (`NFR-008`).
- Nothing touches the network for live before the user goes live or joins; on-demand sync behaves as before.
- Errors and logs never include titles, body text, notes, invite codes or room secrets (`NFR-010`, `NFR-013`).
- [[Evaluation-Results]] stays `Pending Stage 7 Execution`; no performance figure is reported before it is measured.

---

### Task 1: Investigate and design

- [x] Trace the LAN digest bug through `weft-sync`, `apps/desktop/src-tauri` and the frontend; record the three root causes.
- [x] Choose transport, topology, access and cadence with the user; record ADR-0011.

### Task 2: `weft-core` live API and body merge

- [x] `prepare_live_doc`, `live_sync_state`, `live_generate`, `live_receive`, `complete_live_join`, `abandon_live_doc`, `persist_live`, `commit_live`, `live_heads`, `live_has_heads`, `live_local_changes_since`, `body_cursor`, `resolve_body_cursor`, `project_tree(&self, ..)`.
- [x] `merge_body_blocks` and `edit_node_body_blocks_from` (`FR-044`); unit and integration tests (`TEST-060`).

### Task 3: `weft-sync` live engine

- [x] Invite codes, wire frames, room proof, mesh, sync, heads announce, presence, activity, members, redial, persistence hooks (`FR-037`..`FR-043`).
- [x] Loopback tests with relays disabled (`TEST-061`), 30 repeated runs without failure.

### Task 4: Desktop shell

- [x] `LiveHub`, `EventBridge` (`weft://live`, `weft://sync-applied`), ten commands, error messages, restart resume (`FR-045`, `FR-046`); `live_ipc_tests` (`TEST-062`).

### Task 5: Frontend

- [x] Live store and selectors, presence reporter, identity colours, live refresh hook, base-aware saves and deferred apply.
- [x] Remote carets with idle fade, title carets, title-bar presence and panel, outline dots, follow banner, notices, invite and join dialogs, sidebar marks and menus.
- [x] Browser-preview mock (`?live=demo`) with two simulated collaborators; Vitest (`TEST-063`..`TEST-066`).

### Task 6: Verification and docs

- [x] 21st `check` of the live UI (0 errors, 0 warnings; two token suggestions applied).
- [x] Gates: `cargo fmt`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace`, `pnpm typecheck`, `pnpm test`, `pnpm build`; browser preview of carets, idle fade, panel, follow, join, Go live and invite in dark and light themes.
- [x] Docs: spec and scope amendment, requirements, use cases, acceptance criteria, traceability, planning, architecture, test strategy, study plan, known limitations, logs, README, PRODUCT.md, DESIGN.md.
- [ ] Manual two-computer check on one LAN and across networks (relay and direct), recorded in [[Development-Log]].
- [x] Commit (on the user's word, `7669ccf`) and re-record the frozen Stage 6 code baseline in [[Development-Log]] §8.6.

### Task 7: Fixes from the user's first test with another person (`2026-12-22`)

- [x] Reproduce the editor crash ("Internal workspace lock failed") in tests; remove its cause and make the service lock recover from any panic (ADR-0011 §8).
- [x] Goodbyes, remembered sessions, going live again on the same code, and replaced codes (ADR-0011 §7) in the engine, commands and UI.
- [x] The same questions for LAN Sync: peer list kept current, "no longer shared" said plainly.
- [x] Tests, gates, browser preview and docs ([[Development-Log]] §8.8).
- [x] Commit, on the user's word.
- [ ] Re-record the frozen Stage 6 code baseline, on the user's word.
