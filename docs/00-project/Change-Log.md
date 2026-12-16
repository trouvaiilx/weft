---
title: Change Log
status: Active
created: 2026-12-09
updated: 2026-12-17
tags:
  - weft
  - stage-0
  - stage-6a
  - stage-6b
  - stage-6c
  - stage-6d
  - changelog
  - governance
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[Repository-Baseline]]"
  - "[[Research-Plan]]"
  - "[[Source-Register]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Use-Case-Diagram]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[2026-12-09-weft-design]]"
  - "[[2026-12-09-stage-3-to-5-architecture-planning-evaluation]]"
  - "[[2026-12-10-stage-6a-weft-core-and-eval]]"
  - "[[2026-12-10-stage-6b-weft-sync]]"
  - "[[2026-12-10-stage-6c-desktop-app]]"
  - "[[2026-12-17-stage-6d-document-lifecycle]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[Development-Log]]"
  - "[[Known-Limitations]]"
  - "[[Architecture-Overview]]"
  - "[[System-Context]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Risk-Register]]"
  - "[[Definition-of-Done]]"
  - "[[Test-Strategy]]"
  - "[[Correctness-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Usability-Study-Plan]]"
  - "[[Evaluation-Results]]"
---

# Change Log

> **Status:** `Active` (Chronological record of major project baseline, scope, specification, and stage transitions)

---

| Date | Stage / Scope | Summary of Change | Reference / Commit |
|---|---|---|---|
| **2026-12-09** | Pre-Stage 0 | Initialized Git repository on `main` with empty 0-byte `README.md` (`ba3479b`) and Obsidian vault config under `.obsidian/`. | `ba3479b` / [[Repository-Baseline]] |
| **2026-12-09** | Stage 0 Entry | Added root `.gitignore`, populated `README.md`, mirrored approved outline in [[Project-Outline-Reference]], and committed approved [[2026-12-09-weft-design]]. | `9f1a6c8` / [[2026-12-09-weft-design]] |
| **2026-12-09** | Stage 0 Baseline | Created [[00-Home]] Obsidian dashboard and complete `docs/00-project/` baseline (`Documentation-Conventions`, `Repository-Baseline`, `Project-Charter` with `OBJ-1`..`OBJ-7`, `Scope-and-Boundaries`, `Stakeholders-and-Actors` with `ACT-1`..`ACT-5`, `Project-Glossary`, `Open-Questions-and-Assumptions` with `ASM-01`..`ASM-06` and `OQ-01`..`OQ-06`, and `Change-Log`). | `85f31f8` / [[00-Home]] |
| **2026-12-09** | Stage 1 Research | Completed verified Stage 1 deliverables under `docs/01-research/` (`Research-Plan`, `Source-Register` with 28 live-verified `SRC-01`–`SRC-28` entries accessed `2026-12-09`, `Literature-Review` covering all 7 themes + `automerge v0.12.0` / `tauri v2.13.0` APIs, and `Related-Systems-Review` with 6-system matrix and `OBJ-1`–`OBJ-4` Problem-Gap Statement); refined `ASM-06`, `OQ-01`..`OQ-06`, and added `OQ-07`–`OQ-08` in [[Open-Questions-and-Assumptions]]. | `da3216f` / [[Research-Plan]] |
| **2026-12-09** | Stage 2a Requirements | Specified [[Requirements-Overview]], [[Functional-Requirements]] (`FR-001`..`FR-032`), [[Non-Functional-Requirements]] (`NFR-001`..`NFR-012`), and [[Acceptance-Criteria]] (`AC-001`..`AC-044`), followed by epistemic-status, FR dependency DAG, and `FR-024`/`FR-028` refinements. | `d48bb61`, `8ed36b4` / [[Requirements-Overview]] |
| **2026-12-09** | Stage 2b Use Cases | Authored 36 distinct actor-goal use cases (`UC-001`..`UC-036`) across 5 domains with all 12 mandatory fields in [[Use-Case-Catalogue]] and Obsidian-compatible boundary & `includes`/`extends` Mermaid diagrams in [[Use-Case-Diagram]]. | `28bfa99` / [[Use-Case-Catalogue]] |
| **2026-12-09** | Stage 2c Traceability & Audit | Completed [[Requirements-Traceability-Matrix]] linking `OBJ-1..7 -> ACT-1..5 -> UC-001..036 -> FR-001..032 / NFR-001..012 -> AC-001..044 -> Planned Tests -> Evaluation Evidence` with 0 orphans, 0 uncovered objectives, and 0 out-of-scope leaks; harmonized `UC-001..` in [[Documentation-Conventions]] and synced [[00-Home]], [[Open-Questions-and-Assumptions]], and [[Change-Log]] for Stage 3 handoff. | `3609fdf` / [[Requirements-Traceability-Matrix]] |
| **2026-12-09** | Stage 0–2 Final Review Polish | Reconciled `OBJ-2`/`OBJ-3`/`OBJ-4`/`OBJ-7` summary coverage in [[Requirements-Traceability-Matrix]]; scoped `order_key` strictly to `Proposed` `FR-010`/`UC-009` and decoupled `UC-021`/`UC-034` cross-references; qualified `Weft (Target System)` (`Proposed`) in [[Related-Systems-Review]] and moved transport/discovery crate choices into implications in [[Literature-Review]]; replaced external specification citations and inline `.md` forward links with vault-native Obsidian wikilinks; polished [[Documentation-Conventions]], [[Project-Outline-Reference]], [[Source-Register]], [[Stakeholders-and-Actors]], [[Requirements-Overview]], [[Acceptance-Criteria]], and [[Use-Case-Diagram]]. | `a243f5e` / [[Requirements-Traceability-Matrix]] |
| **2026-12-09** | Stage 3a Architecture Core | Authored layered architecture, system context, trust boundaries (`TB-1`..`TB-5`), core Rust trait boundaries (`LocalStore`, `SyncTransport`, `SyncRoundHandler`), `ServiceSyncSession<S>`, `WeftService<S>`, `WeftDocument`, `WeftError`, and thin Tauri v2 IPC boundary in [[Architecture-Overview]], [[System-Context]], and [[Component-Design]]. | `aba063a`, `1d829f4` / [[Architecture-Overview]] |
| **2026-12-09** | Stage 3b ADRs (`ADR-0001`..`ADR-0008`) | Authored [[ADR-0001-Template]] and [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]] through [[ADR-0008-LAN-Transport-and-Frontend-Stack]] resolving `OQ-01`..`OQ-04`, `OQ-07`, `OQ-08`, and baseline crate pins (`OQ-06`), plus fixed running `upper` bound fractional indexing rule in `ADR-0002`. | `d1862f7`, `5275464` / [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]] |
| **2026-12-09** | Stage 3c Technical Spike | Built isolated throwaway prototype `spikes/move-tree-spike/` proving `ADR-0003` cycle-breaking + child rescue, `ADR-0004` `checkpoints` span schema, and `automerge 0.12.0` APIs (`cargo test` passed `5/5` including 256-case 3-replica `proptest`; zero clippy warnings); updated [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]] and [[ADR-0004-Rationale-Batch-Metadata-Schema]] with empirical validation notes. | `046f98b` / [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]] |
| **2026-12-09** | Stage 3d Subsystem Specs | Authored [[Data-Model]], [[Synchronization-Design]], [[Review-and-Semantic-Diff-Design]], [[Identity-and-Attribution]], and [[Persistence-and-Transport]], and aligned `AutoCommit` `&mut self` signatures and `SyncTurnIdle` mutual-quiescence WebSocket framing across Stage 3 specs. | `ac314e9`, `36cdd20` / [[Data-Model]] |
| **2026-12-09** | Stage 4 Planning & Risk | Authored [[Work-Breakdown-Structure]] (`WBS-0`..`WBS-7`), provisional [[Milestones-and-Roadmap]] (`M0`..`M7c`, zero fabricated deadlines), [[Risk-Register]] (`RISK-01`..`RISK-12`), and [[Definition-of-Done]] quality gates. | `9ac156e` / [[Work-Breakdown-Structure]] |
| **2026-12-09** | Stage 5 Evaluation Design & Vault Sync | Authored `docs/05-quality-and-evaluation/` ([[Test-Strategy]] with `TEST-001`..`TEST-048`, [[Correctness-Evaluation]], [[Performance-Evaluation]] 3x3 graduated matrix, [[Diff-Accuracy-Evaluation]], [[Usability-Study-Plan]] gated on `OQ-05` with standardized pre-sync `H0` baseline + `Slot 7` solo-edit control, and [[Evaluation-Results]] marked `Pending Stage 7 Execution` with zero fabricated data); synchronized [[00-Home]], [[Documentation-Conventions]], [[Open-Questions-and-Assumptions]], [[Requirements-Traceability-Matrix]], and [[Change-Log]] for Stage 6 handoff. | `e75afd2`, `c4974ab` / [[Test-Strategy]] |
| **2026-12-09** | Stage 3–5 Final Review Polish | Made `WeftDocument::project_tree(&self)` strictly `&self` via cached `last_committed_heads` + `pending_ops(&self)` without prematurely flushing debounced edits; aligned `SC-E03` tombstoned `Move` facet rule across [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Review-and-Semantic-Diff-Design]], and [[Diff-Accuracy-Evaluation]]; added `WeftService::checkpoint_baselines`, optional checkpoint bounds, `WorkspaceSnapshot::checkpoint_baseline_heads`, and `src-tauri` hex head parsing; updated `SyncRoundHandler::finalize -> Result<Vec<String>, WeftError>` and pre-payload initial pull cleanup; completed `WeftDocument` helpers, `MdnsDiscovery::shutdown(&mut self)`, and `AppState` fields in [[Component-Design]]; tightened `Data-Model` reorder/move/add guards + tied-run recovery and `Identity-and-Attribution` `MissingLocalProfile` + `set_local_profile` flush rules; refined epistemic wording in [[Synchronization-Design]] and [[ADR-0004-Rationale-Batch-Metadata-Schema]]; updated `M4` status in [[Milestones-and-Roadmap]], `RISK-05` in [[Risk-Register]], Track A/B/C + `Slot 7` placeholders in [[Evaluation-Results]], and unwrapped all backticked wikilinks + Stage 3–5 `.md` references across the vault. | `3e421cf` / [[Component-Design]] |
| **2026-12-10** | Stage 6a `weft-core` (Tasks 1–4) | Implemented root Cargo workspace (`spikes/move-tree-spike/` excluded), `weft-core` public types/errors/port traits/`InMemoryStore`, base-62 fractional `order_key`, `WeftDocument` CRUD + `&self` 3-phase `project_tree`, rationale `checkpoints` + normalized `ActorDirectory` + `changes_between` + hybrid `compute_digest`, `.weft` v1 archive codec, atomic `FsLocalStore`, `WeftService<S>`, and lock-free `ServiceSyncSession<S>` (`37` `weft-core` integration tests passing; zero Tauri/Tokio/WebSocket/mDNS deps). | `2ba453f`, `16f59ff`, `ecd8c5f`, `4b225a2`, `705e224` / [[Development-Log]] |
| **2026-12-10** | Stage 6a `weft-eval` & Docs (Tasks 5–7) | Implemented `weft-eval` 9-action `proptest 1.12.0` convergence & tree-invariant suite (`9` tests), 24-scenario ground-truth diff-accuracy corpus (`Micro-F1 = 1.0000`, `75/75` auxiliary oracles), deterministic `3x3` fixture generator, `criterion 0.8.2` Track A benchmarks, and isolated Track C `probe` binary; verified all Stage 6a Rust gates, locked Rust `Cargo.lock` pins in [[Open-Questions-and-Assumptions]] (`OQ-06`), authored [[Development-Log]] and [[Known-Limitations]], and synced [[00-Home]] and [[Change-Log]] while preserving [[Evaluation-Results]] as `Pending Stage 7 Execution`. | `0c5f28a`, `fe742a7`, `59392e5` / [[2026-12-10-stage-6a-weft-core-and-eval]] |
| **2026-12-10** | Stage 6b `weft-sync` & Docs (Tasks 1–5) | Implemented `crates/weft-sync` LAN WebSocket transport (`LanSyncClient`, `LanSyncServer<S>`, `/weft/v1` half-duplex `SyncTurnIdle`/`SyncEnd` framing), privacy-safe redacted diagnostics (`NFR-010`), fault/concurrency recovery suites, optional `mdns-sd` `0.22.1` `MdnsDiscovery` (`ASM-05` fallback), and Track B loopback `lan_probe` (`30` `weft-sync` tests, `82` workspace tests total passing); recorded Stage 6b `Cargo.lock` pins (`tokio 1.54.1`, `tokio-tungstenite 0.30.0`, `mdns-sd 0.22.1`, `futures-util 0.3.34`) in [[Open-Questions-and-Assumptions]] (`OQ-06`), updated [[Development-Log]] and [[Known-Limitations]], and synced [[00-Home]] and [[Change-Log]] while preserving [[Evaluation-Results]] as `Pending Stage 7 Execution`. | `e16aff4`, `343bf15`, `63f6ed7`, `ea60f7d` / [[2026-12-10-stage-6b-weft-sync]] |
| **2026-12-10–2026-12-16** | Stage 6c `apps/desktop` & Docs (Tasks 1–6) | Implemented `WeftService::checkpoint_baseline_heads`, `apps/desktop/src-tauri` (`weft-desktop` `AppState`, `600` ms debounced auto-commit flusher, `IpcError` redaction across all 17 `WeftError` variants, frameless `decorations: false` window, and 22 `#[tauri::command]` handlers), and the Slate-Teal Light/Dark 3-pane React/TypeScript/Vite frontend (`TitleBar`, `SettingsPopover`, `FirstRunProfileModal`, `WorkspaceSidebar`, WAI-ARIA `DocumentTree`, `NodeEditor`, `Review`-only `ReviewDigestPanel`, `TombstoneModal`, `LanSyncModal`); completed Impeccable visual audit & polish (`DESIGN.md`, `.impeccable/design.json`, `PRODUCT.md`, `detect` `[]`, 6 Playwright preview captures); verified all workspace Rust (`86` tests), Vitest (`17` tests across `3` files), TypeScript, Vite, and `cargo tree --locked` isolation gates; resolved `OQ-06` (`Cargo.lock` Tauri pins + `apps/desktop/pnpm-lock.yaml`) in [[Open-Questions-and-Assumptions]], updated [[Development-Log]], [[Known-Limitations]], [[00-Home]], and [[Change-Log]], and preserved `spikes/move-tree-spike/` and [[Evaluation-Results]] (`Pending Stage 7 Execution`). | `1faf7da`, `1067cfc`, `72b516a`, `087a7c5`, `0eb8189`, `a74cafb`, `b1cf6a2` / [[2026-12-10-stage-6c-desktop-app]] |
| **2026-12-16** | Stage 6c UI Freeze | Final `apps/desktop` UI pass (spacing/radius/motion tokens with `prefers-reduced-motion` opt-out, `36px` `TitleBar`, centred `720px` `NodeEditor` column, `DocumentTree` indent guides + typeahead, `ReviewDigestPanel` filter counts + rename/move trails, tightened modal copy) with `DESIGN.md` synced; no Rust, IPC, or dependency changes. Re-verified all Rust, frontend, and Impeccable gates and recorded `76be882` as the frozen Stage 6 code baseline for Stage 7 in [[Development-Log]]. | `76be882` / [[Development-Log]] |
| **2026-12-16** | Stage 6c UI Redesign & Re-Freeze | Second `apps/desktop` unslop pass: neutral graphite tokens in both themes with ink primary actions and teal reserved for focus/selection, theme defaulting to the OS (`System`/`Light`/`Dark`), in-app context menus replacing the webview menu (document/outline rows, editor canvas, review cards, title bar, text fields, selections) with keyboard access, and row/header `⋯` menus in Documents and Outline; `DESIGN.md` and `.impeccable/design.json` regenerated; no Rust, IPC, or dependency changes. Re-verified all Rust, frontend (`19` tests), Impeccable and 21st `check` gates and recorded `9d46215` as the frozen Stage 6 code baseline for Stage 7, superseding `76be882`, in [[Development-Log]]. | `9d46215` / [[Development-Log]] |
| **2026-12-16** | Stage 6c Settings, Reading & Re-Freeze | Replaced the settings popover with a centred, searchable Settings dialog (`Ctrl+,`); separate interface and document fonts with bundled, self-hosted Inter, Literata, Atkinson Hyperlegible Next and OpenDyslexic (SIL OFL 1.1); document text size; zoom with `Ctrl` + scroll and `Ctrl` `=`/`-`/`0`; Accessibility (motion, contrast, relaxed spacing, dyslexia switch, always-visible row actions); "water droplet" theme change from the click point. One capability permission added for webview zoom; no Rust source, IPC or dependency changes. Re-verified all Rust (`86`), frontend (`20` tests), Impeccable and 21st `check` gates and recorded `d65bdc2` as the frozen Stage 6 code baseline for Stage 7, superseding `9d46215`. Document rename/delete deferred past Stage 7 ([[Known-Limitations]] §15). | `d65bdc2` / [[Development-Log]] |
| **2026-12-17** | Stage 6c Merge & Stage 6d Requirements | Stage 6c merged into `main` by the user (PR #4, `d37079c`). Opened Stage 6d on `stage-6d-document-lifecycle` ([[2026-12-17-stage-6d-document-lifecycle]]): added `FR-033` (attributed, synced document rename reviewed as a document-level digest entry) and `FR-034` (local-only document delete), `UC-037`..`UC-039`, `AC-045`..`AC-047`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]], `WBS-5.6`, `M7a.1`, `RISK-13` and planned `TEST-049`..`TEST-053`; updated counts in [[Requirements-Overview]], [[Requirements-Traceability-Matrix]], [[Use-Case-Diagram]] and [[00-Home]]; rewrote [[Known-Limitations]] §15 (no longer deferred past Stage 7). No code changes. | Task 1 / [[Development-Log]] |
| **2026-12-17** | Stage 6d Document Rename & Local Delete (Tasks 2–6) | `weft-core`: `WeftService::rename_document` (trimmed, attributed, synced `root.title` write) and `delete_document` (unshare, flush, remove every stored file; `FsLocalStore` commits by renaming the folder to `.deleting.*` and sweeps leftovers). Review digest: `DiffDigest::document_rename` (old/new title, contributors, conflict flag, rationale; own renames excluded) counted in `ReviewState`. `weft-eval`: diff-accuracy Category G (`SC-G01`..`SC-G04`, `28` scenarios) and a `RenameDocument` proptest action. Desktop: `rename_document`/`delete_document` IPC commands; `Rename…` (`F2`) and `Delete…` (`Delete`) in document row menus, inline rename, a delete confirmation that offers `Export .weft first…`, landing on the next document, and a `Document title` digest card. All gates pass at `86b547b` ([[Development-Log]] §7.1), which replaces `d65bdc2` as the frozen Stage 6 code baseline. No new dependencies; lockfiles unchanged; not pushed. | [[Development-Log]], [[Known-Limitations]], [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]], [[2026-12-17-stage-6d-document-lifecycle]] |
| **2026-12-17** | `main` History Rewrite (Co-Author Trailers) | By user decision, removed the `Co-Authored-By: Claude` trailer from six Stage 6c commit messages with `git filter-branch --msg-filter` over `3987d30..main` (file trees, authors and dates unchanged), then force-pushed `main` with the user's approval. Stage 6d was already merged (PR #5). Fourteen hashes changed and every reference in the vault now uses the new one: `b071129`→`76be882`, `da5df25`→`8caae18`, `bfa163d`→`9d46215`, `063b629`→`b7d7854`, `af009ac`→`d65bdc2`, `a4d6051`→`32058e6`, `01abbb2`→`d37079c` (PR #4 merge), `22fc25b`→`ac709fd`, `664ff66`→`c2545d5`, `27a551b`→`f120347`, `a3a0732`→`c2884b5`, `234a35a`→`86b547b` (frozen Stage 6 code baseline at the time), `c57692c`→`3806316`, `1a32ff5`→`38b371a` (PR #5 merge). The subjects of `8caae18`, `b7d7854` and `32058e6` still name the pre-rewrite hashes they recorded. | [[Development-Log]] |
| **2026-12-17** | UX Polish Before Stage 7 (`ux-polish`) | Frontend-only polish on `ux-polish`, cut from the rewritten `main`, one commit per item with docs alongside. Item 2: the zoom indicator stays mounted and updates in place (no re-pop per step), eases in and out, keeps one width, and counter-scales against native webview zoom once the webview reports it, so it keeps one size at every level. No Rust, IPC or dependency changes; lockfiles unchanged; not pushed. | [[Development-Log]] §8 |
