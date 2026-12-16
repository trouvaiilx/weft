---
title: Stage 6 Implementation Development Log
status: Active
created: 2026-12-10
updated: 2026-12-17
tags:
  - weft
  - stage-6
  - stage-6a
  - stage-6b
  - stage-6c
  - stage-6d
  - implementation
  - development-log
related:
  - "[[00-Home]]"
  - "[[Change-Log]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Known-Limitations]]"
  - "[[2026-12-10-stage-6a-weft-core-and-eval]]"
  - "[[2026-12-10-stage-6b-weft-sync]]"
  - "[[2026-12-10-stage-6c-desktop-app]]"
  - "[[2026-12-17-stage-6d-document-lifecycle]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[Test-Strategy]]"
  - "[[Correctness-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Evaluation-Results]]"
  - "[[Milestones-and-Roadmap]]"
---

# Stage 6 Implementation Development Log

> **Status:** `Active` (**Stage 6a `weft-core` / `weft-eval`, Stage 6b `weft-sync`, & Stage 6c `apps/desktop` Complete** on branches `stage-6a-weft-core-and-eval` [merged `d3fcd1f`], `stage-6b-weft-sync` [merged `a0d4086`], and `stage-6c-desktop-app` [merged `d37079c`, PR #4]; **Stage 6d document rename & local delete complete** on `stage-6d-document-lifecycle` (not yet pushed; new frozen Stage 6 code baseline `86b547b`); the full `--release` Stage 7 empirical & ethics-gated usability evaluation campaign in [[Evaluation-Results]] remains `Pending Stage 7 Execution`.)

This note records the concrete implementation deliverables, architectural alignments, and observed verification gate outputs for Stage 6a ([[2026-12-10-stage-6a-weft-core-and-eval]]), Stage 6b ([[2026-12-10-stage-6b-weft-sync]]), Stage 6c ([[2026-12-10-stage-6c-desktop-app]]), and Stage 6d ([[2026-12-17-stage-6d-document-lifecycle]]).

---

## 1. Stage 6a Deliverables Summary (`M5`: `weft-core` & `weft-eval`)

| Plan Task | Commit | Delivered Modules & Verification Focus | Key Contracts Implemented |
|---|---|---|---|
| **Task 1** | `2ba453f` | Root `Cargo.toml` workspace (excluding `spikes/move-tree-spike`), `Cargo.lock`, `crates/weft-core/src/{lib,types,error,traits,memory_store}.rs`, `tests/types_and_boundaries.rs` (`5` tests) | `DocumentId`, `NodeId`, `LocalUserId`, `CheckpointId`, `ProjectedTree`, `DiffDigest`, `SemanticFacet`, `RationaleStatus`, `WeftError`, `LocalStore`, `SyncTransport`, `SyncRoundHandler`, `JitterSource`, `InMemoryStore` |
| **Task 2** | `16f59ff` | `crates/weft-core/src/{order_key,document,projection}.rs`, `tests/order_key_tests.rs` (`4` tests), `tests/document_projection_tests.rs` (`10` tests) | Base-62 running-`upper` fractional indexing ([[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]), tied-run normalization, `WeftDocument` CRUD + `empty_for_sync` + cached `last_committed_heads`, strictly `&self` 3-phase `project_tree` preserving `pending_ops()` ([[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]) |
| **Task 3** | `ecd8c5f` | `crates/weft-core/src/{attribution,diff}.rs`, `tests/attribution_tests.rs` (`4` tests), `tests/semantic_diff_tests.rs` (`5` tests) | `validate_heads`, `add_rationale_checkpoint` / `get_checkpoints` (`list_range_at`), `ActorDirectory` normalized collision disambiguation + `"Unknown actor (<short-id>)"`, `changes_between` (`get_changes` intersected with `fork_at`), hybrid `compute_digest` + `SC-E03` + 3-node cycle attribution ([[ADR-0004-Rationale-Batch-Metadata-Schema]], [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]) |
| **Task 4** | `4b225a2`, `705e224` | `crates/weft-core/src/{archive,fs_store,service,sync_session}.rs`, `tests/archive_and_fs_store_tests.rs` (`4` tests), `tests/service_and_sync_tests.rs` (`5` tests) | Portable `.weft` v1 encoder/decoder, atomic `FsLocalStore` (`sync_all`, handle drop before rename, hex `peer_key`, `*.tmp.*` sweep), `WeftService<S>` with `MissingLocalProfile` guards, `checkpoint_baselines`, snapshot-locked `mark_reviewed`, lock-free-over-I/O `ServiceSyncSession<S>`, and `705e224` guard against 0-change `empty_for_sync` handshake frames ([[ADR-0005-Local-Persistence-and-Crash-Recovery]]) |
| **Task 5** | `0c5f28a` | `crates/weft-eval/Cargo.toml`, `crates/weft-eval/src/{lib,invariants}.rs`, `tests/convergence_proptest.rs` (`9` tests) | `assert_valid_projected_tree` (all 6 invariants in [[Correctness-Evaluation]]), 9-action symbolic `proptest 1.12.0` state machine across 2–5 replicas, Forward vs. Mirror convergence, `InterruptedSync` resume, and review/attribution oracles (`256` default cases; `PROPTEST_CASES` override for Stage 7) |
| **Task 6** | `fe742a7` | `crates/weft-eval/src/diff_accuracy.rs` (`1` unit test), `tests/diff_accuracy_eval.rs` (`1` test) | Automated `SC-A01..SC-F04` (`24` scenarios) ground-truth corpus, `(NodeId, FacetLabel)` micro-F1 (`1.0000`), conflict-flag F1 (`1.0000`), `75/75` auxiliary payload/exclusion oracles, and ambiguity categories `1..=4` ([[Diff-Accuracy-Evaluation]]) |
| **Task 7** | `59392e5` | `crates/weft-eval/src/{workload.rs,bin/probe.rs}`, `crates/weft-eval/benches/core_benchmarks.rs`, `tests/workload_and_probe_tests.rs` (`3` tests), `src/bin/probe.rs` (`1` unit test), and `docs/06-implementation/*` + `OQ-06` sync | Deterministic seeded `3x3` fixture generator (`50/500/2000` x `100/1000/10000`), `criterion 0.8.2` Track A suite (`project_tree_latest`, `compute_digest_tail` 10%/50%/100%, `sync_state_in_memory`, `persistence_and_archive_cpu`), isolated Track C `probe` binary (`K32GetProcessMemoryInfo` / `/proc/self/status` / `getrusage`), and `Cargo.lock` pin documentation |

---

## 2. Verified Stage 6a Rust Gate Outputs (`2026-12-10`)

- **Toolchain (`Confirmed`):** `rustc 1.98.1 (48a229cea 2026-09-01)` / `cargo 1.98.1 (797e8a9bc 2026-08-05)` on Windows (`x86_64-pc-windows-msvc`).
- **Formatting & Lints (`Confirmed`):**
  - `cargo fmt --all -- --check`: exit `0`.
  - `cargo clippy --workspace --all-targets -- -D warnings`: exit `0` (`0` warnings across library, integration test, benchmark, and binary targets).
- **Workspace Test Suite (`cargo test --workspace`, `dev` debug profile, `Confirmed`):**
  - `weft-core`: `37` passed, `0` failed (`archive_and_fs_store_tests`: `4`, `attribution_tests`: `4`, `document_projection_tests`: `10`, `order_key_tests`: `4`, `semantic_diff_tests`: `5`, `service_and_sync_tests`: `5`, `types_and_boundaries`: `5`).
  - `weft-eval`: `15` passed, `0` failed (`lib` unit: `1`, `bin/probe` unit: `1`, `convergence_proptest`: `9`, `diff_accuracy_eval`: `1`, `workload_and_probe_tests`: `3`; total across workspace = `52` passed, `0` failed).
  - Observed `diff_accuracy_eval` (`SC-A01..SC-F04`, `24` scenarios): `Micro-P=1.0000`, `Micro-R=1.0000`, `Micro-F1=1.0000 (TP=61, FP=0, FN=0)`; `Conflict-Flag F1=1.0000 (TP=14, FP=0, FN=0, TN=32)`; `75/75` auxiliary oracles passed; `1` solo-local node excluded (`0` leaked); `0` move-vs-anomaly confusions. *(Self-authored ground-truth corpus metric; see [[Known-Limitations]] §7.)*
- **`criterion 0.8.2` Track A Smoke Verification (`Confirmed`):**
  - `cargo bench -p weft-eval --bench core_benchmarks -- --test` (`bench` `[optimized]` profile): passed all `27` multi-axis smoke cases (`W_50_100`, `W_50_1000`, `W_500_100` across `project_tree_latest` [`3`], `compute_digest_tail` `10pct`/`50pct`/`100pct` [`9`], `sync_state_in_memory` [`3`], and `persistence_and_archive_cpu` `save`/`open_document`/`export_weft`/`import_weft` [`12`]).
  - An earlier un-filtered `cargo bench -p weft-eval --bench core_benchmarks -- --test` sweep across all `81` matrix combinations (`W_50_100`..`W_2000_10000`) also passed end-to-end (`exit 0` in `463.52s`, including initial `--release` crate compilation; see [[Known-Limitations]] §4 for the `W_2000_*` `compute_digest` observation).
- **Track C Isolated Probe Smoke Verification (`Confirmed`):**
  - `cargo run -p weft-eval --bin probe -- --nodes 50 --changes 100` (`dev` profile smoke verification): exited `0`, spawning an isolated `--measure-file` child process (`open_document` -> `project_tree` -> `compute_digest` 100% tail) and reporting `W_50_100` (`live_nodes=50`, `tombstones=4`, `total_changes=100`, `checkpoints=5`, `peak_rss` ~`16.0 MiB` (`16.05 MiB` / `16,826,368 B` observed in representative debug smoke run), `doc.automerge=10,568 B`, `.weft=14,414 B`, `sync_state=34 B`, `sync_payload=10,784 B` over `2` rounds, `sync_full_payload=10,825 B`, `order_key` med=`3 B` / max=`4 B`).
- **Dependency Boundary Isolation (`NFR-008`, `Confirmed`):**
  - `cargo tree -p weft-core` confirmed **zero** occurrences of `tauri`, `tokio`, `tungstenite`, `mdns-sd`, `proptest`, or `criterion`. Direct `weft-core` dependencies match `automerge 0.12.0`, `base64 0.22.1`, `serde 1.0.230`, `serde_json 1.0.157`, `thiserror 2.0.21`, and `uuid 1.29.3`.

---

## 3. Stage 6b Deliverables Summary (`M6`: `weft-sync`)

| Plan Task | Commit | Delivered Modules & Verification Focus | Key Contracts Implemented |
|---|---|---|---|
| **Task 1** | `e16aff4` | Workspace wiring (`Cargo.toml`, `Cargo.lock`), `crates/weft-sync/Cargo.toml`, `crates/weft-sync/src/{lib,protocol,diagnostics}.rs`, `tests/protocol_and_diagnostics_tests.rs` (`5` tests) | `WS_PATH` (`/weft/v1`), `MAX_SYNC_ROUNDS` (`128`), `DEFAULT_IO_TIMEOUT_MS` (`10_000`), `DEFAULT_MAX_MESSAGE_BYTES` (`16 MiB`), 7-variant tagged `ControlFrame`, IPv6 bracket handling (`strip_ipv6_brackets`, `format_endpoint`, `format_ws_url`), `build_ws_config`, `SyncDiagnosticEvent`, `SyncDiagnosticSink`, `NoopDiagnosticSink`, `weft_error_code`, and `format_redacted_line` (`NFR-010`, [[Persistence-and-Transport]] §§4, 6) |
| **Task 2** | `343bf15` | `crates/weft-sync/src/{client,server,session}.rs`, `tests/lan_sync_integration_tests.rs` (`6` tests) | `LanSyncClient` (`weft_core::SyncTransport`), `LanSyncServer<S>` & `LanSyncServerHandle` (`local_addr`, `shutdown`, `shutdown_and_wait`), `/weft/v1` HTTP 404 handshake guard (`accept_hdr_async_with_config`), bounded `connect_timeout_ms` / `io_timeout_ms`, `Ping`/`Pong` flush-and-skip, lock-free-over-I/O service calls, and alternating half-duplex `peer_quiescent` loop (`run_half_duplex_sync_loop`) calling `SyncRoundHandler::finalize(converged)` ([[Synchronization-Design]], [[Component-Design]] §3) |
| **Task 3** | `63f6ed7` | `crates/weft-sync/tests/fault_and_concurrency_tests.rs` (`7` tests) plus `src/{client,session}.rs` edge-case refinements | Unreachable-port & silent-handshake non-blocking guards (`TEST-013`, `TEST-046`), slow-peer concurrent `WeftService` mutations, mid-exchange TCP reset recovery (`TransportInterrupted { partial_state_saved: true }` across `FsLocalStore` restart, `TEST-020`, `TEST-036`), pre-payload `empty_for_sync` eviction, corrupt `sync_states/<peer_key_hex>.bin` recovery over live WS, wrong-path/malformed-JSON/oversized-frame/read-timeout wire guards (`TEST-047`), and canary redaction audit (`TEST-042`) |
| **Task 4** | `ea60f7d` | `crates/weft-sync/src/{mdns.rs,bin/lan_probe.rs}`, `src/mdns.rs` (`4` unit tests), `src/bin/lan_probe.rs` (`2` unit tests), `tests/mdns_and_probe_tests.rs` (`6` tests) | `MDNS_SERVICE_TYPE` (`_weft._tcp.local.`), `DiscoveredPeer`, `PeerRegistry`, `sanitize_instance_label`, `select_preferred_ip`, `MdnsDiscovery` (`new_enabled`, `new_enabled_with_sink`, `new_disabled`, `snapshot_peers`, in-place `shutdown(&mut self)` & `Drop`) advertising TXT `version=1` only with `MulticastUnavailable` fallback (`TEST-017`, `ASM-05`), and isolated Track B loopback probe binary `lan_probe` (`--nodes`, `--changes`, `--seed`, [[Performance-Evaluation]] §3.2) |

*(Task 5 synchronizes vault documentation in `docs/06-implementation/*`, [[00-Home]], [[Open-Questions-and-Assumptions]], and [[Change-Log]] on `stage-6b-weft-sync` with zero modifications to `crates/weft-core/`, `crates/weft-eval/`, `spikes/`, or [[Evaluation-Results]].)*

---

## 4. Verified Stage 6b Rust Gate Outputs (`2026-12-10`)

- **Toolchain (`Confirmed`):** `rustc 1.98.1 (48a229cea 2026-09-01)` / `cargo 1.98.1 (797e8a9bc 2026-08-05)` on Windows (`x86_64-pc-windows-msvc`).
- **Formatting & Lints (`Confirmed`):**
  - `cargo fmt --all -- --check`: exit `0`.
  - `cargo clippy --workspace --all-targets -- -D warnings`: exit `0` (`0` warnings across library, integration test, benchmark, and binary targets).
- **Workspace Test Suite (`cargo test --workspace`, `dev` debug profile, `Confirmed`):**
  - `weft-core`: `37` passed, `0` failed (`archive_and_fs_store_tests`: `4`, `attribution_tests`: `4`, `document_projection_tests`: `10`, `order_key_tests`: `4`, `semantic_diff_tests`: `5`, `service_and_sync_tests`: `5`, `types_and_boundaries`: `5`).
  - `weft-eval`: `15` passed, `0` failed (`lib` unit: `1`, `bin/probe` unit: `1`, `convergence_proptest`: `9`, `diff_accuracy_eval`: `1`, `workload_and_probe_tests`: `3`).
  - `weft-sync`: `30` passed, `0` failed (`lib` unit (`mdns::tests`): `4`, `bin/lan_probe` unit: `2`, `fault_and_concurrency_tests`: `7`, `lan_sync_integration_tests`: `6`, `mdns_and_probe_tests`: `6`, `protocol_and_diagnostics_tests`: `5`; total across workspace = `82` passed, `0` failed, `0` ignored).
- **Track B Loopback `lan_probe` Smoke Verification (`Confirmed`, `dev` profile):**
  - `cargo run -p weft-sync --bin lan_probe -- --nodes 50 --changes 100`: exited `0`, running an isolated temporary `FsLocalStore` + `LanSyncServer` + `LanSyncClient` `127.0.0.1` session and reporting `W_50_100` (`seed=6288509782882342465`, `live_nodes=50`, `total_changes=100`, `initial_wall_ms=91.059`, `initial_rounds=2`, `initial_bytes_sent=84`, `initial_bytes_received=4201`, `tail_wall_ms=221.445`, `tail_rounds=3`, `tail_bytes_sent=3441`, `tail_bytes_received=6358`, `wall_time_ms=312.504`, `bytes_sent=3525`, `bytes_received=10559`, `converged=true`, `doc_automerge_bytes=7140`). *(Debug-profile loopback smoke check; full `--release` Track B loopback & two-host matrix remains pending Stage 7 in [[Evaluation-Results]].)*
- **Dependency Boundary Isolation (`NFR-008`, `Confirmed`):**
  - `cargo tree -p weft-core --locked`: exited `0` with **zero** occurrences of `tauri`, `tokio`, `tungstenite`, `mdns-sd`, `proptest`, or `criterion`.
  - `cargo tree -p weft-eval --locked`: exited `0` with **zero** occurrences of `tokio`, `tokio-tungstenite`, `mdns-sd`, `tauri`, `wry`, `tao`, or `webview`.
  - `cargo tree -p weft-sync --locked`: exited `0` with **zero** occurrences of `tauri`, `wry`, `tao`, or `webview`; locked transport pins match `tokio 1.54.1`, `tokio-tungstenite 0.30.0` (with transitive `tungstenite 0.30.0`), `mdns-sd 0.22.1`, `futures-util 0.3.34`, `serde 1.0.230`, `serde_json 1.0.157`, and `weft-core 0.1.0`.

---

## 5. Stage 6c Deliverables Summary (`M7a`: `apps/desktop`)

| Plan Task | Commit | Delivered Modules & Verification Focus | Key Contracts Implemented |
|---|---|---|---|
| **Task 1** | `1faf7da` | `.gitignore`, `PRODUCT.md`, `.impeccable/surfaces/apps-desktop-src-app-tsx.md`, `docs/superpowers/plans/2026-12-10-stage-6c-desktop-app.md`, `crates/weft-core/src/service.rs`, `crates/weft-core/tests/service_and_sync_tests.rs` (`+1` test -> `38` `weft-core` tests), `apps/desktop/{package.json,pnpm-lock.yaml,pnpm-workspace.yaml,tsconfig.json,vite.config.ts,vitest.config.ts,index.html}`, `apps/desktop/src/{main.tsx,App.tsx,types/ipc.ts,types/types.test.ts}` (`3` tests) | Added read-only `WeftService::checkpoint_baseline_heads`, froze frontend dependencies in `apps/desktop/pnpm-lock.yaml`, recorded Impeccable surface brief (`seed:21027340773bf123`), and mirrored [[Component-Design]] §5 IPC DTOs in TypeScript |
| **Task 2** | `1067cfc` | Workspace `Cargo.toml` / `Cargo.lock`, `apps/desktop/src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,icons/*}`, `apps/desktop/src-tauri/src/{main,lib,error,state,commands}.rs`, `apps/desktop/src-tauri/tests/ipc_smoke_tests.rs` (`3` tests) | Implemented `weft-desktop`: `AppState` (`StudyMode::{Review, SilentMerge}`, `WorkspaceSnapshot`, `600` ms per-doc debounced flush coordinator `schedule_debounced_flush`, `WindowEvent::CloseRequested` & `RunEvent::Exit` shutdown hooks), frameless `decorations: false` window (`1280x820`, min `960x620`), `IpcError` redaction across all 17 `WeftError` variants + `parse_heads_hex` (`NFR-010`), atomic `.weft` export, and all 22 `#[tauri::command]` IPC handlers |
| **Task 3** | `72b516a`, `087a7c5` | `apps/desktop/src/styles/{tokens.css,app.css}`, `src/api/{weftClient.ts,previewMock.ts}`, `src/components/{TitleBar,SettingsPopover,FirstRunProfileModal,WorkspaceSidebar,DocumentTree,NodeEditor}.tsx`, `src/App.tsx`, `src/main.tsx`, `src/__tests__/workspace.test.tsx` (`8` tests at Task 3 fix; `9` total after Task 5) | Delivered Slate-Teal Light-first + `[data-theme="dark"]` design tokens (zero external fonts, `NFR-003`), `34px` custom frameless `TitleBar`, `FirstRunProfileModal`, `SettingsPopover` (`StudyMode`, Light/Dark theme, `display_name`), WAI-ARIA `DocumentTree`, `NodeEditor` (`68ch` plain text + `"Checkpoint / Add rationale note"`), per-node serialized `edit_node_body` queue + `700` ms auto-commit reconciliation (`087a7c5`), and `window.__TAURI_INTERNALS__`-guarded `previewMock` |
| **Task 4** | `0eb8189` | `apps/desktop/src/components/{ReviewDigestPanel,TombstoneModal,LanSyncModal}.tsx`, `src/App.tsx`, `src/components/DocumentTree.tsx`, `src/styles/app.css`, `src/api/previewMock.ts`, `src/__tests__/review_and_sync.test.tsx` (`4` tests at Task 4; `5` total after Task 5) | Delivered `Review`-only `ReviewDigestPanel` (cleanly unmounted in `SilentMerge`, segmented Weft Provenance Thread rails, all 7 `SemanticFacet` badges, `Compound / Conflict` indicator, `Move` ancestor trails, `Edit` excerpts, `"Unknown actor (<short-id>)"` & `"No rationale note provided"` fallbacks, 7 facet filters, snapshot-locked `"Mark reviewed"`), `TombstoneModal` (`FR-029`), and `LanSyncModal` (`set_doc_shared`, manual IPv4/IPv6 `host:port`, mDNS toggle/picker, `fetch_peer_catalog`, non-blocking `PeerUnreachable`/`TransportInterrupted` alerts) |
| **Task 5** | `a74cafb`, `b1cf6a2` | `DESIGN.md`, `.impeccable/design.json`, `.gitignore`, `apps/desktop/src/components/{DocumentTree,LanSyncModal,ReviewDigestPanel,TombstoneModal,WorkspaceSidebar,NodeEditor,SettingsPopover}.tsx`, `apps/desktop/src/App.tsx`, `apps/desktop/src/styles/app.css`, `apps/desktop/src/api/previewMock.ts`, `apps/desktop/src/__tests__/{workspace,review_and_sync}.test.tsx` | Fixed Impeccable audit findings (single-line document title ellipsis truncation, `1024x700` compact above-fold fit, aligned `32px`/`26px` input & button heights, collapsed-parent Weft Provenance Thread rollup in `Review`, stale-async guards in `ReviewDigestPanel` / `LanSyncModal`), inspected 6 Playwright preview captures in `.impeccable/review/` (gitignored), and authored `DESIGN.md` + `.impeccable/design.json` |
| **Task 6** | Doc sync | `docs/06-implementation/{Development-Log,Known-Limitations}.md`, `docs/00-project/{Open-Questions-and-Assumptions,Change-Log}.md`, `docs/00-Home.md` | Recorded Stage 6c deliverables, verified full Rust/frontend/Impeccable gates, resolved `OQ-06` (`Cargo.lock` & `pnpm-lock.yaml`), and updated vault notes while preserving `spikes/move-tree-spike/` and [[Evaluation-Results]] untouched |
| **Task 7** | `76be882` | `DESIGN.md`, `apps/desktop/src/styles/{tokens,app}.css`, `apps/desktop/src/App.tsx`, `apps/desktop/src/components/{TitleBar,SettingsPopover,FirstRunProfileModal,WorkspaceSidebar,DocumentTree,NodeEditor,ReviewDigestPanel,TombstoneModal,LanSyncModal}.tsx`, `apps/desktop/src/__tests__/{workspace,review_and_sync}.test.tsx` (copy-only assertion updates) | Final frontend UI pass before the Stage 6 freeze (`unslop` skill, 21st.dev Tree View and Diff Review references for structure only): 4px spacing grid, `4/6/8/12px` radii, single `ease-out` motion curve (`140/180/280` ms) with full `prefers-reduced-motion` opt-out, `36px` `TitleBar` with ghost `LAN Sync` trigger, `720px` centred editor column with borderless title/body, boxless `NodeEditor` toolbar and explicit save-state indicator, `DocumentTree` rotating caret + indent guides + typeahead, `ReviewDigestPanel` filter counts + rename/move trails + `Mark reviewed` scope note, tightened modal/popover copy; no new dependencies, no IPC/DTO or Rust changes, `Review`/`SilentMerge` parity preserved |
| **Task 8** | `9d46215` | `DESIGN.md`, `.impeccable/design.json`, `apps/desktop/index.html`, `apps/desktop/src/styles/{tokens,app}.css`, `apps/desktop/src/{App.tsx,theme.ts,outline.ts}`, `apps/desktop/src/components/{ContextMenu.tsx,textEditMenu.ts,sectionMenu.ts,TitleBar,SettingsPopover,WorkspaceSidebar,DocumentTree,NodeEditor,ReviewDigestPanel}.tsx`, `apps/desktop/src/__tests__/workspace.test.tsx` (`+2` tests -> `19` frontend tests) | Second `unslop` pass superseding the `76be882` freeze (21st.dev Graphite Mono Soft theme for the neutral ramp; shadcn/cnippet context-menu and table-row-actions references for menu structure only; 21st `check` `0` findings): one neutral graphite ramp in both themes with ink-filled primary actions and teal reserved for focus/caret/selection, diff-convention facet hues on neutral dot chips; theme defaults to the OS (`System`/`Light`/`Dark`, resolved before first paint, legacy `weft.theme` key dropped); in-app menus replace the webview context menu on document rows, outline rows, the editor canvas, review cards, the title bar, text fields and selections (`Shift+F10`/Menu key, arrow keys, typeahead, focus return); row and header `⋯` menus in Documents and Outline (Export/Import moved there; add-below and branch expand/collapse added); no new dependencies, no IPC/DTO or Rust changes, `Review`/`SilentMerge` parity preserved |
| **Task 9** | `d65bdc2` | `DESIGN.md`, `.impeccable/{design,config}.json`, `apps/desktop/index.html`, `apps/desktop/public/fonts/**` (Inter, Literata, Atkinson Hyperlegible Next, OpenDyslexic Latin-subset WOFF2 + `OFL.txt`), `apps/desktop/src-tauri/capabilities/default.json` (`+core:webview:allow-set-webview-zoom`), `apps/desktop/src/{App.tsx,preferences.ts,themeTransition.ts}`, `apps/desktop/src/api/weftClient.ts`, `apps/desktop/src/components/{SettingsDialog,ContextMenu}.tsx` (`SettingsPopover.tsx` removed), `apps/desktop/src/styles/{tokens,app}.css`, `apps/desktop/src/__tests__/{workspace,review_and_sync}.test.tsx` (`+1` test -> `20` frontend tests) | Settings, reading and motion pass superseding the `9d46215` freeze: centred Settings dialog with cross-section search (`Ctrl+,`; Appearance, Accessibility, Profile, Review, Local network, Keyboard shortcuts, About); separate interface font (`System`/Inter/Atkinson Hyperlegible Next/OpenDyslexic) and document font (`Match interface`/Literata/Monospace/Atkinson/OpenDyslexic) applied through `--font-sans` vs `--font-document`; document text size; zoom `67`–`200%` via native webview zoom with `Ctrl` + scroll, `Ctrl` `=`/`-`/`0` and a transient level indicator; Accessibility motion/contrast/relaxed spacing/dyslexia switch/always-visible row actions, all per-installation in `localStorage` and applied before first paint; theme change as a View Transition "water droplet" radial reveal from the click point (instant under reduced motion). Fonts self-hosted (no CDN, `NFR-003` intact). Document rename/delete deferred past Stage 7 ([[Known-Limitations]] §15). No Rust source, IPC/DTO or dependency changes |


**Superseded (`2026-12-17`):** the frozen baseline is now Stage 6d's `86b547b` (§7). The paragraph below records the Stage 6c freeze as it stood.

**Stage 6c frozen code baseline (historical):** `d65bdc29dbd0ca96e8e9b7edc24cce31b6af13ec` (`d65bdc2`) on `stage-6c-desktop-app`. It supersedes the `9d46215` freeze (Task 8) and the earlier `76be882` freeze, both of which predate the Task 9 settings, fonts, zoom and accessibility work. This is the last commit that changes code, lockfiles, bundled assets or `DESIGN.md`; commits after it on the branch are documentation-only. Stage 7 builds, benchmarks, probes, and usability sessions must check out `d65bdc2` (`git checkout d65bdc2`) and install with the frozen lockfiles (`cargo build --locked`, `pnpm --dir apps/desktop install --frozen-lockfile`). Rust sources, `Cargo.lock` and `apps/desktop/pnpm-lock.yaml` are byte-identical across `76be882`, `9d46215` and `d65bdc2`; the only `src-tauri` change since `9d46215` is one capability permission (`core:webview:allow-set-webview-zoom`) in `capabilities/default.json`.
---

## 6. Verified Stage 6c Gate Outputs (`2026-12-16`, re-run at frozen baseline `d65bdc2`)

- **Toolchain (`Confirmed`):** `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)` on Windows (`x86_64-pc-windows-msvc`); `pnpm 12.11.2`; `node v24.21.0`.
- **Rust Formatting & Lints (`Confirmed`):**
  - `cargo fmt --all -- --check`: exit `0`.
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`: exit `0` (`0` warnings across all workspace crates including `weft-desktop`, rebuilt at `d65bdc2` to validate the added capability permission).
- **Workspace Test Suite (`cargo test --workspace`, `dev` debug profile, `Confirmed`):**
  - `weft-core`: `38` passed, `0` failed (`archive_and_fs_store_tests`: `4`, `attribution_tests`: `4`, `document_projection_tests`: `10`, `order_key_tests`: `4`, `semantic_diff_tests`: `5`, `service_and_sync_tests`: `6`, `types_and_boundaries`: `5`).
  - `weft-desktop` (`apps/desktop/src-tauri`): `3` passed, `0` failed (`tests/ipc_smoke_tests.rs`).
  - `weft-eval`: `15` passed, `0` failed (`lib` unit: `1`, `bin/probe` unit: `1`, `convergence_proptest`: `9`, `diff_accuracy_eval`: `1`, `workload_and_probe_tests`: `3`).
  - `weft-sync`: `30` passed, `0` failed (`lib` unit (`mdns::tests`): `4`, `bin/lan_probe` unit: `2`, `fault_and_concurrency_tests`: `7`, `lan_sync_integration_tests`: `6`, `mdns_and_probe_tests`: `6`, `protocol_and_diagnostics_tests`: `5`).
  - **Workspace Total:** `38 + 3 + 15 + 30 = 86` passed, `0` failed, `0` ignored.
- **Frontend Typecheck, Unit/Integration Suite & Production Build (`Confirmed`):**
  - `pnpm --dir apps/desktop typecheck` (`tsc --noEmit`): exit `0`.
  - `pnpm --dir apps/desktop test` (`vitest run`, `vitest v5.1.2`): exit `0` — `3` test files, `20` passed, `0` failed (`src/types/types.test.ts`: `3`, `src/__tests__/review_and_sync.test.tsx`: `5`, `src/__tests__/workspace.test.tsx`: `12`, including app-menu routing, `Shift+F10` invocation, row `⋯` menus, the system-theme default, and the Settings dialog: search, interface/document fonts, accessibility preferences and persistence, `Ctrl+,`, focus return, `Ctrl` `=`/`-`/`0` and `Ctrl` + scroll zoom).
  - `pnpm --dir apps/desktop build` (`tsc --noEmit && vite build`, `vite v6.4.6`): exit `0` (`dist/index.html` `2.72 kB` including the pre-paint theme and display-preference script, `dist/assets/index-dn4-L3pZ.css` `59.31 kB`, `dist/assets/index-CxIJOeAJ.js` `381.91 kB`, plus `dist/fonts/**` copied from `public/fonts` at `d65bdc2`).
- **Impeccable Audit & Visual Preview Verification (`Confirmed`):**
  - `.\.agent\skills\impeccable\scripts\impeccable.cmd detect --json apps/desktop/src`: `[]` (`0` findings, exit `0`), with one scoped, reasoned project ignore in `.impeccable/config.json` (`overused-font` = `inter` in `tokens.css` only: Inter is an opt-in interface font; the default stays the platform system font).
  - In Task 9 (`d65bdc2`), the live app was exercised over `vite` dev in the browser-preview harness (`previewMock`) at `1440x900` in light and dark: Settings via the title bar and `Ctrl+,` (focus to search, `Esc` closes and returns focus to the trigger), search filtering, interface font OpenDyslexic with document font Literata (chrome vs title/body/excerpts/rationale verified; all five `@font-face` files load from `/fonts`), Accessibility with increased contrast and always-visible row actions, `Ctrl` + scroll zoom to `125%` with the level indicator, and the droplet theme change in Chromium (View Transition `ready`/`finished`, radial reveal from the click point captured mid-animation). The 21st.dev `check` tool reported `0` errors and `0` warnings on `themeTransition.ts` and the settings/zoom/droplet styles (two informational hard-coded-colour notes: the switch thumb, since moved to a `--switch-thumb` token, and the mask's alpha `#000`).
  - In Task 8 (`9d46215`), the live app was exercised over the running `tauri dev` Vite server in the browser-preview harness (`previewMock`) at `1440x900` with the OS colour scheme emulated as light and as dark: `System` theme resolution and live switching, `SettingsPopover` (`System`/`Light`/`Dark`), right-click menus on an outline row, a document row `⋯`, a review card, the title bar and the section body (Edit menu with a selection), empty workspace, `SilentMerge`, and `LanSyncModal`; no regressions found. The 21st.dev `check` tool reported `0` findings on `ContextMenu.tsx` and the menu/row styles.
  - In Task 7 (`76be882`), the live app was exercised over `vite` dev in the browser-preview harness (`previewMock`) at `1440x900` and `1024x700`: Light/Dark, `SettingsPopover`, `LanSyncModal`, `TombstoneModal`, `FirstRunProfileModal`, empty workspace, add child/rename/delete-confirm flows, `Conflict` digest filter, collapsed drawer, `SilentMerge` (no drawer, pips, or badges), and `DocumentTree` keyboard focus/typeahead/`Enter` selection; no regressions found.
  - In Task 5 (`b1cf6a2`), 6 standalone Playwright preview screenshots (`desktop-review-light.png`, `desktop-review-dark.png`, `desktop-silent-merge.png`, `desktop-lan-sync.png`, `desktop-tombstone.png` at `1440x900` and `desktop-compact.png` at `1024x700`) were captured in gitignored `.impeccable/review/` over `vite preview` and visually inspected via `read_file`.
- **Dependency Boundary Isolation (`NFR-008`, `Confirmed`):**
  - `cargo tree -p weft-core --locked`: exit `0`, **zero** occurrences of `tauri`, `tokio`, `tungstenite`, `mdns-sd`, `proptest`, or `criterion`.
  - `cargo tree -p weft-eval --locked`: exit `0`, **zero** occurrences of `tokio`, `tokio-tungstenite`, `mdns-sd`, `tauri`, `wry`, `tao`, or `webview`.
  - `cargo tree -p weft-sync --locked`: exit `0`, **zero** occurrences of `tauri`, `wry`, `tao`, or `webview`.
  - Stage 6c `Cargo.lock` Tauri pins (`tauri 2.13.0`, `tauri-build 2.8.0`, `tauri-plugin-dialog 2.9.0`) and `apps/desktop/pnpm-lock.yaml` frontend pins are recorded in [[Open-Questions-and-Assumptions]] (`OQ-06`).

---

## 7. Stage 6d Deliverables Summary (`M7a.1`: Document Rename & Local Delete)

Stage 6c was merged into `main` by the user on `2026-12-17` (PR #4, merge commit `d37079c`). Stage 6d is built on `stage-6d-document-lifecycle`, cut from that merge, following [[2026-12-17-stage-6d-document-lifecycle]] and [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]].

| Plan Task | Commit | Delivered Modules & Verification Focus | Key Contracts Implemented |
|---|---|---|---|
| **Task 1** | `ac709fd` | `docs/superpowers/plans/2026-12-17-stage-6d-document-lifecycle.md`, `docs/02-requirements/*`, `docs/03-planning/{Work-Breakdown-Structure,Milestones-and-Roadmap,Risk-Register}.md`, `docs/04-architecture/{Architecture-Overview.md,Architecture-Decisions/ADR-0009-Document-Lifecycle-Rename-and-Local-Delete.md}`, `docs/05-quality-and-evaluation/Test-Strategy.md`, vault indexes | `FR-033`, `FR-034`, `UC-037`..`UC-039`, `AC-045`..`AC-047`, `ADR-0009`, `WBS-5.6`, `M7a.1`, `RISK-13`, planned `TEST-049`..`TEST-053`; no code changes |
| **Task 2** | `c2545d5` | `crates/weft-core/src/{document,service,traits,fs_store,memory_store}.rs`, `tests/document_lifecycle_tests.rs` (`10` tests), `tests/service_and_sync_tests.rs` (test store forwards `delete_document`), `docs/04-architecture/{Data-Model,Component-Design,Persistence-and-Transport,Synchronization-Design}.md` | `WeftDocument::set_title`; `WeftService::rename_document` (trim, blank refused, pending edits flushed into their own change, attributed commit, atomic persist, same title commits nothing); `LocalStore::delete_document` (`FsLocalStore` directory rename to `<id>.deleting.<pid>.<counter>` as the commit point, best-effort removal, sweep in `new`/`list_document_ids`; `InMemoryStore` removes every entry); `WeftService::delete_document` (unshare, flush pending, store delete, drop in-memory state; share flag restored on failure); in-flight sessions write nothing after a delete; re-sync is a fresh join (`TEST-049`, `TEST-050`, `TEST-052`) |
| **Task 3** | `f120347` | `crates/weft-core/src/{types,diff,service,lib}.rs`, `tests/semantic_diff_tests.rs` (`+5` tests), `tests/document_lifecycle_tests.rs` (`+1` test), `tests/types_and_boundaries.rs`; `crates/weft-eval/src/diff_accuracy.rs` (Category G), `tests/diff_accuracy_eval.rs`, `tests/convergence_proptest.rs` (`RenameDocument` action, `multi_replica_10_action_convergence_and_continuous_invariants`); `docs/04-architecture/{Review-and-Semantic-Diff-Design,Component-Design}.md`, `docs/05-quality-and-evaluation/{Diff-Accuracy-Evaluation,Correctness-Evaluation}.md` | `DocumentRenameEntry` and `DiffDigest::document_rename` (`#[serde(default)]`), `review_item_count()`/`is_empty()`; `root.title` writes in Δ detected with old/new title, contributors, conflict flag (several authors, concurrent values, or a lost/reverted title), `FR-025` own-rename exclusion and rationale matching; `ReviewState::Unreviewed` counts it. Observed `diff_accuracy_eval` (`SC-A01..SC-G04`, `28` scenarios): `Micro-F1=1.0000 (TP=66, FP=0, FN=0)`; `Conflict-Flag F1=1.0000 (TP=16, FP=0, FN=0, TN=35)`; `88/88` auxiliary oracles; Category G scored exactly (`TEST-050`, `TEST-051`) |
| **Task 4** | `c2884b5` | `apps/desktop/src-tauri/src/{commands,lib}.rs`, `tests/ipc_smoke_tests.rs` (`+1` test); `apps/desktop/src/types/ipc.ts`, `src/api/{weftClient,previewMock}.ts`; `docs/04-architecture/Component-Design.md` §5.2 | Two `#[tauri::command]`s (24 in total): `rename_document` commits pending debounced edits first and returns the stored title; `delete_document` cancels the debounce timer, deletes, and clears `active_doc_id` when the open document is removed. TypeScript `DocumentRenameEntry` and `DiffDigest.document_rename`; `weftClient.renameDocument`/`deleteDocument`; preview mock support (seeded document rename in the Architecture Specification digest). Loopback test: rename with a pending edit, redacted blank/unknown errors, peer catalog and peer copy carry the new title, peer rename reviewed as one item, delete of the open document with a pending edit leaves no files (also after the debounce window), the peer keeps its copy, and Sync re-downloads it as a fresh join (`TEST-052`) |
| **Task 5** | `86b547b` | `apps/desktop/src/components/{WorkspaceSidebar,DeleteDocumentDialog,ReviewDigestPanel,ContextMenu}.tsx`, `src/App.tsx`, `src/styles/app.css`, `src/__tests__/workspace.test.tsx` (`+4` tests); `DESIGN.md`, `.impeccable/design.json`; `docs/04-architecture/Component-Design.md` §5.3 | Document row right-click and `⋯` menus gain `Rename…` (`F2`) and `Delete…` (`Delete`, `⌘⌫` on macOS), last and red; the same keys work on a focused row. Inline rename reuses the New document form in place of the row (`Enter` saves, `Escape` cancels and returns focus, blank refused with `Document title cannot be blank.`, unchanged title writes nothing). `DeleteDocumentDialog` (`alertdialog`, workspace inert, Cancel focused first) names the document, says it is removed from this computer only, peers keep copies, it can't be undone, and that a shared document is unshared first; `Export .weft first…` in a sunken panel. Deleting the open document lands on the next document below, else above, else the empty state, with focus on that row or `New document`; late saves for a deleted document fail quietly. The review digest shows a peer's document rename as its own first card (counted in the summary and the `Rename`/`Conflict` filters). `pnpm test` `24` passed; Impeccable detector `[]`; 21st `check` `0` findings; verified in the `weft-desktop-web` preview (`TEST-053`) |
| **Task 6** | Doc sync | `docs/06-implementation/{Development-Log,Known-Limitations}.md`, `docs/00-project/Change-Log.md`, `docs/00-Home.md`, `docs/superpowers/plans/2026-12-17-stage-6d-document-lifecycle.md` | All gates re-run at `86b547b` (below); browser preview verified; new frozen Stage 6 code baseline recorded |

**Frozen Stage 6 code baseline (Stage 7 reproducibility):** `86b547bfdce19b935c654a2293c9db70bb93e62e` (`86b547b`) on `stage-6d-document-lifecycle`, Stage 6d's final code commit. It replaces the Stage 6c freeze `d65bdc2` (§5), which had neither document rename nor delete. Commits after it on the branch are documentation-only. Stage 7 builds, benchmarks, probes and usability sessions must check out `86b547b` and install with the frozen lockfiles (`cargo build --locked`, `pnpm --dir apps/desktop install --frozen-lockfile`). `Cargo.lock`, `apps/desktop/pnpm-lock.yaml`, every `Cargo.toml`, `apps/desktop/package.json`, `crates/weft-sync`, `spikes/` and [[Evaluation-Results]] are byte-identical between `d37079c` and `86b547b` (no new dependencies). The branch is not pushed or merged yet.

**Commit hashes (`2026-12-17`):** every Stage 6c and Stage 6d hash in this log is the one on `main` after the user-approved rewrite that removed co-author trailers from six Stage 6c commit messages; file trees are unchanged. The old→new map is in [[Change-Log]].

### 7.1 Verified Stage 6d Gate Outputs (`2026-12-17`, at `86b547b`)

- **Toolchain (`Confirmed`):** `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)` on Windows (`x86_64-pc-windows-msvc`); `pnpm 12.11.2`; `node v24.21.0`.
- **Rust formatting & lints (`Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0` (`0` warnings).
- **Workspace test suite (`cargo test --workspace --locked`, `Confirmed`):** exit `0`.
  - `weft-core`: `54` passed (`archive_and_fs_store_tests`: `4`, `attribution_tests`: `4`, `document_lifecycle_tests`: `11`, `document_projection_tests`: `10`, `order_key_tests`: `4`, `semantic_diff_tests`: `10`, `service_and_sync_tests`: `6`, `types_and_boundaries`: `5`).
  - `weft-desktop`: `4` passed (`ipc_smoke_tests`, including `document_rename_and_local_delete_over_ipc_and_loopback_sync`).
  - `weft-eval`: `15` passed (`lib` unit: `1`, `bin/probe` unit: `1`, `convergence_proptest`: `9` with the `RenameDocument` action, `diff_accuracy_eval`: `1`, `workload_and_probe_tests`: `3`).
  - `weft-sync`: `30` passed (unchanged).
  - **Workspace total:** `54 + 4 + 15 + 30 = 103` passed, `0` failed, `0` ignored.
  - `diff_accuracy_eval` (`SC-A01..SC-G04`, `28` scenarios): `Micro-F1=1.0000 (TP=66, FP=0, FN=0)`; `Conflict-Flag F1=1.0000 (TP=16, FP=0, FN=0, TN=35)`; `88/88` auxiliary oracles; `1` solo-local node excluded (`0` leaked). *(Self-authored ground-truth corpus metric; see [[Known-Limitations]] §7.)*
- **Benchmark smoke (`Confirmed`):** `cargo bench -p weft-eval --bench core_benchmarks -- --test` exit `0`, all `27` smoke cases `Success`.
- **Dependency boundaries (`NFR-008`, `Confirmed`):** `cargo tree -p weft-core --locked` exit `0` with **zero** occurrences of `tauri`, `tokio`, `tungstenite`, `mdns`, `proptest` or `criterion`; `weft-eval` has no `tauri`/`wry`/`tao`/`webview`/`tokio`/`tungstenite`/`mdns`; `weft-sync` has no `tauri`/`wry`/`tao`/`webview`.
- **Frontend (`Confirmed`):** `pnpm --dir apps/desktop typecheck` exit `0`; `pnpm --dir apps/desktop test` exit `0`, `3` files, `24` passed (`types.test.ts`: `3`, `review_and_sync.test.tsx`: `5`, `workspace.test.tsx`: `16`, including document menus, `F2`/`Delete`, inline rename, the delete confirmation, deleting the open document and the document-title digest card); `pnpm --dir apps/desktop build` exit `0` (`dist/index.html` `2.78 kB`, `index-D0uX7o2U.css` `60.05 kB`, `index-BRVKlDfF.js` `391.81 kB`).
- **Design checks (`Confirmed`):** `.\.agent\skills\impeccable\scripts\impeccable.cmd detect --json apps/desktop/src` returned `[]`; 21st `check` on `DeleteDocumentDialog.tsx`, the sidebar rename form and the new CSS returned `0` errors, `0` warnings, `0` suggestions.
- **Browser preview (`Confirmed`):** the `weft-desktop-web` launch config (`vite` dev, `previewMock`) was exercised in dark and light: the document row right-click and `⋯` menus (`Rename…` `F2`, `Delete…` `Delete`, red and last), `F2` inline rename (blank refused, `Enter` saves, title bar, row and breadcrumb update, focus back on the row), the `Delete` key confirmation (Cancel focused, `Escape` returns to the row, `Export .weft first…` → `Saved a .weft copy.`), deleting the open document (landed on the next document with focus on its row), deleting the last document (empty state, focus on `New document`), and the `Document title` digest card; no console errors. One layout fix came out of it: the three-button footer wrapped at `480px`, so `Export .weft first…` moved into a sunken inline panel. The preview server was stopped afterwards.

---

## 8. UX Polish Before Stage 7 (`ux-polish`)

Stage 6d was merged into `main` by the user on `2026-12-17` (PR #5, merge commit `38b371a` after the rewrite below). The polish pass runs on `ux-polish`, cut from that `main`, one commit per item. It changes only `apps/desktop` (frontend and window configuration) and its docs: no `weft-core`, `weft-sync` or `weft-eval` code, no IPC command, no new npm or Cargo dependency, and `Cargo.lock` and `apps/desktop/pnpm-lock.yaml` are unchanged.

| Item | Commit | Delivered Modules & Verification Focus | Behaviour |
|---|---|---|---|
| **Item 1** | `1be4633` (docs) | `main` history; `docs/00-Home.md`, `docs/00-project/Change-Log.md`, this log, [[Known-Limitations]] §15, [[2026-12-17-stage-6d-document-lifecycle]] | By user decision, the `Co-Authored-By: Claude` trailer was removed from six Stage 6c commit messages (`git filter-branch --msg-filter` over `3987d30..main`; trees, authors and dates unchanged) and `main` was force-pushed with the user's approval. Fourteen hashes changed; the vault uses the new ones and [[Change-Log]] keeps the old→new map. |
| **Item 2** | `feat(desktop): steady zoom indicator` | `apps/desktop/src/components/ZoomIndicator.tsx` (new), `src/App.tsx`, `src/styles/app.css`, `src/__tests__/workspace.test.tsx` (`+1` test); `DESIGN.md` | The zoom pill stays mounted and updates in place, so a run of `Ctrl` + scroll or `Ctrl` `=`/`-` steps no longer re-pops it: it eases in on the first step (`160ms`), eases out `1.6s` after the last (`140ms`), and holds while hovered or focused. Native zoom (`Webview::setZoom`) scales the whole webview, the pill included, and lands a moment after React renders; `usePageZoom` waits for the webview's `resize` (with a `250ms` fallback) before reporting the applied level, and the pill counter-scales by it (`zoom: 1 / level`), so it keeps one size at every zoom in the same frame as the page. Its offset follows the title bar, its level text has a fixed `4ch` width, and `Reset` dims at `100%` instead of disappearing, so the pill never changes width. A separate `role="status"` region announces `Zoom 110%`. The browser preview's CSS `zoom` on `#root` now applies in a layout effect. Reduced motion makes the fades instant. |

---

## 9. Pending Work Beyond Stage 6d (Stage 7)

- **Reproducibility anchor:** every Stage 7 artefact must record that it was produced from the frozen Stage 6 code baseline `86b547b` (§7, Stage 6d; it replaced `d65bdc2`); a code change after the freeze requires a new recorded baseline.

- **Document rename & delete:** moved ahead of Stage 7 by user decision (`2026-12-17`) and built as Stage 6d (§7), which re-recorded the frozen Stage 6 code baseline as `86b547b`. Stage 7 starts only after the user says everything is polished.

- **Stage 7 Empirical & Usability Campaign (`WBS-6.1`–`WBS-6.5`, `WBS-7.1`–`WBS-7.2`, `M7b`–`M7c`):**
  - Full `--release` `criterion 0.8.2` sweeps (`50/500/2000` × `100/1000/10000`), full `--release` Track C `probe` matrix, and `--release` Track B `lan_probe` loopback + physical two-host LAN matrix (`NFR-009`).
  - `PROPTEST_CASES >= 1000` frozen-baseline correctness run (`WBS-6.1`).
  - Cross-OS native Tauri builds & heterogeneous LAN interoperability verification across Windows, macOS, and Linux (`TEST-041`, `NFR-009`).
  - Ethics-gated (`OQ-05`) 8–12 volunteer within-subjects usability study (`Review` vs. `SilentMerge`, [[Usability-Study-Plan]]) and BIT304 final report synthesis.
  - [[Evaluation-Results]] explicitly stays `Pending Stage 7 Execution` until Stage 7 runs.
