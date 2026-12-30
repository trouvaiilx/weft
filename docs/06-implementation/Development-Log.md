---
title: Stage 6 Implementation Development Log
status: Active
created: 2026-12-10
updated: 2026-12-30
tags:
  - weft
  - stage-6
  - stage-6a
  - stage-6b
  - stage-6c
  - stage-6d
  - stage-6e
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
  - "[[2026-12-21-stage-6e-prosemirror-editor]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[ADR-0013-Clashing-Edits]]"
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
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[Test-Strategy]]"
  - "[[Correctness-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Evaluation-Results]]"
  - "[[Versioning]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[2026-12-21-stage-6f-live-collaboration]]"
---

# Stage 6 Implementation Development Log

> **Status:** `Active` (**Stage 6a `weft-core` / `weft-eval`, Stage 6b `weft-sync`, & Stage 6c `apps/desktop` Complete** on branches `stage-6a-weft-core-and-eval` [merged `d3fcd1f`], `stage-6b-weft-sync` [merged `a0d4086`], and `stage-6c-desktop-app` [merged `d37079c`, PR #4]; **Stage 6d document rename & local delete complete** (merged into `main` as `38b371a`, PR #5); **UX polish before Stage 7 complete** (merged into `main` as `44e72f3`, PR #6, §8), then **truncation tooltip fixes** (merged into `main` as `7644fbe`, PR #7, §8.3), then **the review digest list, checkpoint confirmation and pinned documents** (merged into `main` as `bf4cb04`, PR #8, §8.4), then **Stage 6e rich section text** (merged into `main` as `c0c76bf`, PR #9, §8.5), then **Stage 6f live collaboration** (merged into `main` as `595fb17`, PR #10, §8.6), then **the visible Join button** on `stage-6f-live-collaboration` (new frozen Stage 6 code baseline `55b2468`, §8.7); the full `--release` Stage 7 empirical & ethics-gated usability evaluation campaign in [[Evaluation-Results]] remains `Pending Stage 7 Execution`.)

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

**Superseded (`2026-12-17`):** the frozen baseline is now `ux-polish`'s `dc63a67` (§8.2). The paragraph below records the Stage 6d freeze as it stood.

**Stage 6d frozen code baseline (historical):** `86b547bfdce19b935c654a2293c9db70bb93e62e` (`86b547b`) on `stage-6d-document-lifecycle`, Stage 6d's final code commit. It replaces the Stage 6c freeze `d65bdc2` (§5), which had neither document rename nor delete. Commits after it on the branch are documentation-only. Stage 7 builds, benchmarks, probes and usability sessions must check out `86b547b` and install with the frozen lockfiles (`cargo build --locked`, `pnpm --dir apps/desktop install --frozen-lockfile`). `Cargo.lock`, `apps/desktop/pnpm-lock.yaml`, every `Cargo.toml`, `apps/desktop/package.json`, `crates/weft-sync`, `spikes/` and [[Evaluation-Results]] are byte-identical between `d37079c` and `86b547b` (no new dependencies). The branch is not pushed or merged yet.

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
| **Item 2** | `f186bde` | `apps/desktop/src/components/ZoomIndicator.tsx` (new), `src/App.tsx`, `src/styles/app.css`, `src/__tests__/workspace.test.tsx` (`+1` test); `DESIGN.md` | The zoom pill stays mounted and updates in place, so a run of `Ctrl` + scroll or `Ctrl` `=`/`-` steps no longer re-pops it: it eases in on the first step (`160ms`), eases out `1.6s` after the last (`140ms`), and holds while hovered or focused. Native zoom (`Webview::setZoom`) scales the whole webview, the pill included, and lands a moment after React renders; `usePageZoom` waits for the webview's `resize` (with a `250ms` fallback) before reporting the applied level, and the pill counter-scales by it (`zoom: 1 / level`), so it keeps one size at every zoom in the same frame as the page. Its offset follows the title bar, its level text has a fixed `4ch` width, and `Reset` dims at `100%` instead of disappearing, so the pill never changes width. A separate `role="status"` region announces `Zoom 110%`. The browser preview's CSS `zoom` on `#root` now applies in a layout effect. Reduced motion makes the fades instant. |
| **Item 3** | `9b2f246` | `apps/desktop/src/components/TruncationTooltip.tsx` (new), `src/App.tsx`, `WorkspaceSidebar.tsx`, `DocumentTree.tsx`, `TitleBar.tsx`, `NodeEditor.tsx`, `ReviewDigestPanel.tsx`, `LanSyncModal.tsx`, `src/styles/app.css`, `src/styles/tokens.css`, `src/__tests__/truncation_tooltip.test.tsx` (new, `6` tests), `src/__tests__/workspace.test.tsx` (`+1` test); `DESIGN.md`, `.impeccable/design.json` | A title cut off with an ellipsis shows in full in a dark pill `8px` to the right of its row, vertically centred (below inline text: title bar, breadcrumb), flipping left at the window edge. It covers document rows, outline rows, the title bar, breadcrumb segments, digest card titles and paths, and LAN Sync rows. One `TruncationTooltip` listens at the window: it opens after `400ms` of hover or keyboard focus, only when `scrollWidth > clientWidth`, moves straight to the next row while open, can be hovered, and closes on `Esc` (until the pointer or focus moves on), scroll, a press, a resize or leaving the window. It is `aria-hidden` because the full title is already each row's accessible name; document rows drop the native `title` so no second tooltip appears. New tokens: `--tooltip-bg`, `--tooltip-ink`, `--tooltip-shadow` and `--dur-exit: 120ms`. Verified in the browser preview: the pill for “Frontend polish and UX improvements” sits `8px` right of its `32px` row with the same centre. |
| **Item 4** | `90e50c6` | `apps/desktop/src/components/SidebarResizer.tsx` (new), `src/App.tsx`, `WorkspaceSidebar.tsx` (`id="workspace-sidebar"`), `src/styles/app.css`, `src/__tests__/workspace.test.tsx` (`+1` test); `DESIGN.md`, `.impeccable/design.json`, [[Component-Design]] §5.3 | The left sidebar's right edge is a WAI-ARIA window splitter (`role="separator"`, `aria-orientation="vertical"`, `aria-valuenow`/`min`/`max`, `aria-controls`). An `8px` strip on the hairline shows `col-resize` and, after `150ms` of hover, a `2px` neutral line (teal for keyboard focus). Drag with pointer capture, `←`/`→` (`16px`, `Shift` `64px`), `Home`/`End`, or double-click to reset; `200`–`480px`, kept in `localStorage` as `weft.sidebarWidth` (out-of-range values clamp, others are ignored). Dragging writes `--sidebar-width` on the grid directly and React gets the width on release, so a drag never re-renders the app. Pointer deltas are divided by the on-screen scale, so the edge tracks the pointer under the preview's CSS zoom too (native webview zoom needs no correction). The grid's sidebar column is `min(width, max(200px, 100% − drawer − 400px))`, so a narrow window holds the sidebar back and the editor keeps `400px`; the handle uses the same expression. Finding: there was no collapsible left sidebar to keep working (only the collapsible review drawer, which still works); the compact breakpoint's `240px` default stays. Verified in the browser preview at `1440×900`: drag `264→364px`, keyboard steps in sync with `aria-valuenow`, width kept across reload, held at `256px` with a `400px` editor at `960×700`, double-click back to `264px`, and at `110%` zoom the edge ended exactly under the pointer. |
| **Item 6** | `567cad5` | `apps/desktop/src/components/Presence.tsx` (new), `src/App.tsx`, `ContextMenu.tsx`, `SettingsDialog.tsx`, `LanSyncModal.tsx`, `DeleteDocumentDialog.tsx`, `TombstoneModal.tsx`, `ReviewDigestPanel.tsx`, `src/styles/app.css`, `src/__tests__/presence.test.tsx` (new, `5` tests), `src/__tests__/workspace.test.tsx` (`+1` test); `DESIGN.md`, `.impeccable/design.json`, [[Component-Design]] §5.3 | Done before Item 5 so the find dialog can reuse it. Every surface already had an entrance; none had an exit. `Presence` keeps a closing surface mounted with its last content, `inert`, under `data-presence="closing"`, and unmounts when its `*-out` keyframes finish (`getAnimations`, `400ms` cap; at once where nothing animates). A reopen mid-exit mounts afresh. app.css swaps each entrance for its reverse on `--dur-exit`: menus `weft-pop-out` towards their origin corner, modal backdrops `weft-fade-out`, panels and Settings `weft-modal-out`. The five modals (first run, Settings, LAN Sync, delete, tombstone) and the context menu use it; the menu's wrapper sits inside its portal. Dialogs read `usePresence()`, so Escape is released and focus returns as closing starts, and App's `inert` already clears in the same commit. The review drawer now slides in (`weft-drawer-in`, `280ms`) and, on collapse, slides out (`weft-drawer-out`) before the column narrows; focus moves between Collapse and Expand. Only opacity and transform animate. Verified in the browser preview: Settings closes with `weft-fade-out` + `weft-modal-out`, menus with `weft-pop-out` from `right top`, the drawer with `weft-drawer-out`, focus back on the trigger each time, and `1ms` exits with reduced motion. The hidden preview pane rendered about two frames a second, so the `120ms` timing itself could not be measured there (the `400ms` cap ended each exit). |
| **Item 5** | `5faa7d7` | `apps/desktop/src/find.ts` (new), `src/components/FindBar.tsx` (new), `FindHighlights.tsx` (new), `ParentPicker.tsx` (new), `src/App.tsx`, `NodeEditor.tsx`, `TruncationTooltip.tsx`, `src/outline.ts` (`ancestorsOf`), `src/styles/app.css`, `src/styles/tokens.css` (`--find-hit`, `--find-current`, `--find-current-edge`), `src/__tests__/find.test.ts` (new, `5` tests), `src/__tests__/workspace.test.tsx` (`+2` tests; the editor test now moves a section through the picker); `DESIGN.md`, `.impeccable/design.json`, [[Component-Design]] §5.3 | Before this item `Ctrl+F` had no handler in the app: the webview's own find bar opened, and it cannot see text inside the editor's title and body fields. `Ctrl+F` (`⌘F`) now opens a non-modal find bar over the editor's top-right corner. It searches section titles and text in outline order from the selected section as you type, ignoring case; `Enter`/`F3` and `Shift` with them step through matches, wrapping; each match selects its section and opens the outline down to it (the review digest's reveal handler, now `handleRevealNode`). Matches are amber tints in a layer behind the fields; the count (`n of m`, `No results`) is a polite live region. `Esc` returns focus where it was, or to the match, selected. The Parent `<select>` is now `ParentPicker`, an APG select-only combobox whose listbox uses the menu surface, indents the outline and ticks the current parent; focus stays on the trigger (`aria-activedescendant`), with arrows, `Home`/`End`, `PageUp`/`PageDown`, type-ahead, `Enter`/`Space`/`Alt+↑`/`Tab` to choose and `Esc` to close unchanged. The truncation tooltip now gives way to any key and never covers a control's open popup. The unused `.field-select` rules were removed. Verified in the browser preview: three matches for `snapshot` across two sections with the outline opened to `2.2`, highlights aligned with the text in both themes, `F3` wrapping and `Esc` landing on the match; the picker opened on the current parent, followed type-ahead, moved `2.2` under `1.1` on `Enter`, and closed unchanged on an outside click. |
| **Item 7** | `dc63a67` | `apps/desktop/src-tauri/tauri.conf.json`; `DESIGN.md` (Layout) | The window opened at `1280×820` wherever Windows placed it. It now opens centred (`center: true`) at `1440×900`, where the sidebar, the full `720px` editor column and the review drawer fit side by side without the compact layout. A larger default could overflow smaller screens (a `1920×1080` display at `125%` leaves about `1536×816` logical pixels), and a frameless window centred off the top would hide its own title bar, so `preventOverflow: true` clamps it to the monitor's work area first; the locked `tauri-runtime-wry 2.13.0` applies that clamp before centring. The minimum stays `960×620`: checked in the browser preview at that size, the sidebar holds at `256px` beside a `400px` editor and `304px` drawer with no page overflow, and Settings fits (`572px` tall). The native window cannot be shown in the browser preview; restarting `pnpm tauri dev` shows it. |

### 8.1 Verified Gate Outputs (`2026-12-17`, at `dc63a67`)

- **Toolchain (`Confirmed`):** `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)` on Windows (`x86_64-pc-windows-msvc`); `pnpm 12.11.2`; `node v24.21.0`.
- **Rust formatting & lints (`Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0` (`0` warnings; the window configuration is parsed by `tauri::generate_context!` at compile time).
- **Workspace test suite (`cargo test --workspace --locked`, `Confirmed`):** exit `0`; `weft-core` `54`, `weft-desktop` `4` (`ipc_smoke_tests`), `weft-eval` `15` (including `diff_accuracy_eval` and `convergence_proptest` `9`), `weft-sync` `30`; **total `103` passed**, `0` failed, `0` ignored (unchanged from §7.1: no Rust source changed).
- **Benchmark smoke (`Confirmed`):** `cargo bench -p weft-eval --bench core_benchmarks -- --test` exit `0`, all `27` smoke cases `Success`.
- **Dependency boundaries (`NFR-008`, `Confirmed`):** `cargo tree -p weft-core --locked` exit `0` with **zero** occurrences of `tauri`, `tokio`, `tungstenite` or `mdns`.
- **Frontend (`Confirmed`):** `pnpm --dir apps/desktop typecheck` exit `0`; `pnpm --dir apps/desktop test` exit `0`, `6` files, `46` passed (`types.test.ts` `3`, `find.test.ts` `5`, `presence.test.tsx` `5`, `review_and_sync.test.tsx` `5`, `truncation_tooltip.test.tsx` `6`, `workspace.test.tsx` `22`); `pnpm --dir apps/desktop build` exit `0` (`dist/index.html` `2.78 kB`, `index-BUg6_Uuz.css` `68.11 kB`, `index-DyWaQddu.js` `413.79 kB`). In one of the full runs, made while `cargo` was building, `workspace.test.tsx`'s *guards TitleBar rejections … resets emptyAddingRoot on doc change* failed once: it reads `New section title` straight after a click without waiting for the opened document to settle, so a late snapshot refresh can remount the editor first. It passed on every other run (`3/3` on an immediate re-run of the file). The race predates this pass and is left for a follow-up.
- **Design checks (`Confirmed`):** `.\.agent\skills\impeccable\scripts\impeccable.cmd detect --json apps/desktop/src` returned `[]`; 21st `check` on every changed UI file per item returned `0` errors and `0` warnings (its only notes were three informational "hardcoded colour" suggestions on the new `--find-*` token definitions in `tokens.css`, where colours are defined).
- **Browser preview (`Confirmed`):** each item was exercised in the `weft-desktop-web` launch config (`vite` dev, `previewMock`) at `1440×900`, with the minimum window checked at `960×620`; the checks are listed in each item's row above. The server was stopped afterwards. The native window (Item 7) and native exit timing (Item 6) can only be checked in `pnpm tauri dev`.

### 8.2 Frozen Stage 6 Code Baseline

**Superseded (`2026-12-17`):** the frozen baseline is now `e5eb6a0` (§8.3). The paragraph below records the polish freeze as it stood.

**Frozen Stage 6 code baseline (Stage 7 reproducibility):** `dc63a6714b3c10855c274452eb30c27b92e19660` (`dc63a67`) on `ux-polish`, the polish pass's final code commit. It replaces the Stage 6d freeze `86b547b` (§7). Commits after it on the branch are documentation-only. Stage 7 builds, benchmarks, probes and usability sessions must check out `dc63a67` and install with the frozen lockfiles (`cargo build --locked`, `pnpm --dir apps/desktop install --frozen-lockfile`). `Cargo.lock`, `apps/desktop/pnpm-lock.yaml`, every `Cargo.toml`, `apps/desktop/package.json`, `crates/`, `spikes/` and [[Evaluation-Results]] are byte-identical between `86b547b` and `dc63a67`; under `apps/desktop/src-tauri` only `tauri.conf.json` changed. The branch is not pushed or merged yet.

### 8.3 Truncation Tooltip Fixes (`fix/truncation-tooltip`, after PR #6)

`ux-polish` was merged into `main` by the user (PR #6, merge commit `44e72f3`). The user then reported three tooltip bugs, fixed in one commit on `fix/truncation-tooltip`, cut from that `main`.

| Commit | Delivered Modules & Verification Focus | Behaviour |
|---|---|---|
| `e5eb6a0` | `apps/desktop/src/components/TruncationTooltip.tsx`, `src/styles/tokens.css`, `src/styles/app.css` (comment), `src/__tests__/truncation_tooltip.test.tsx` (`+2` tests); `DESIGN.md`, `.impeccable/design.json`, [[Change-Log]] | **Expanded outline rows:** titles under an expanded root never showed the pill. The guard that keeps it off an open popup skipped any text inside `aria-expanded="true"`, and an expanded `treeitem` carries that attribute and wraps its child group. The guard now also needs `aria-haspopup` (not `"false"`), so it still stays off the open Parent picker. **Entry side:** the pill could slide in from the previous pill's side, for example a breadcrumb pill entering sideways after a sidebar one. Its entrance is a transition from a closed offset that depends on `data-side`, and the side and the open state changed in the same frame. A closed pill now jumps to the new side's resting offset with transitions off and a forced style flush before it opens. **Theme:** the pill was dark in the light theme by design; it now follows the theme (`#ffffff` with `#171717` ink and a popover-style hairline and shadow in light; dark unchanged). Both new tests fail on the old component. Verified in the browser preview: under the expanded `1. Offline-First Architecture`, `1.1 Automerge Move-Tree Model` shows its pill; after a sidebar pill closed, the breadcrumb pill's transform transition started from `translateY(-4px)` (its own side), not `translateX(-4px)`; in light the pill computed to `rgb(255, 255, 255)` with `rgb(23, 23, 23)` ink. |

**Gates at `e5eb6a0` (`2026-12-17`, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `103` passed (no Rust source changed); `cargo bench -p weft-eval --bench core_benchmarks -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core` has no `tauri`, `tokio`, `tungstenite` or `mdns`; `pnpm --dir apps/desktop typecheck` exit `0`; `pnpm --dir apps/desktop test` exit `0`, `6` files, `48` passed (`truncation_tooltip.test.tsx` now `8`); `pnpm --dir apps/desktop build` exit `0` (`index-*.css` `68.14 kB`, `index-*.js` `413.98 kB`). The browser preview server was stopped afterwards.

**Superseded (`2026-12-20`):** the frozen baseline is now `7a6ef26` (§8.4). The paragraph below records the tooltip freeze as it stood.

**Frozen Stage 6 code baseline (Stage 7 reproducibility):** `e5eb6a022ef62882ae59385ebb4466554793f974` (`e5eb6a0`) on `fix/truncation-tooltip`. It replaces `dc63a67` (§8.2). It changes only the frontend's tooltip and its tokens: `Cargo.lock`, `apps/desktop/pnpm-lock.yaml`, every `Cargo.toml`, `apps/desktop/package.json`, `crates/`, `spikes/`, `apps/desktop/src-tauri/` and [[Evaluation-Results]] are byte-identical between `dc63a67` and `e5eb6a0`. Stage 7 builds, benchmarks, probes and usability sessions must check out `e5eb6a0` (or the merge that brings it into `main`) and install with the frozen lockfiles.

### 8.4 Review Digest List, Checkpoint Confirmation & Pinned Documents (`review-and-pins`, after PR #7)

`fix/truncation-tooltip` was merged into `main` by the user (PR #7, merge commit `7644fbe`). The user then asked for three changes, made on `review-and-pins`, cut from that `main`, one commit per change with its design docs. They change only the frontend: no `weft-core`, `weft-sync`, `weft-eval` or `src-tauri` code, no IPC command, no new npm or Cargo dependency.

| Change | Commit | Delivered Modules & Verification Focus | Behaviour |
|---|---|---|---|
| **Review digest as a list, resizable, collapse beside the title** | `90c4d29` | `apps/desktop/src/components/ReviewDigestPanel.tsx`, `PanelResizer.tsx` (was `SidebarResizer.tsx`), `src/App.tsx`, `src/styles/app.css`, `src/__tests__/review_and_sync.test.tsx` (`+1` test; the rich digest and navigation tests now open rows), `src/__tests__/workspace.test.tsx` (`+1` test); `DESIGN.md`, `.impeccable/design.json`, [[Component-Design]] §5.3 | The user found the card stack cluttered: every card showed all of its chips, excerpts, contributors and rationale at once. Each change is now a two-line row on the drawer's own surface, divided by hairlines: the provenance rail, the title (struck through, with a bin glyph, for a deleted section), then facet dots with past-tense words and `by Alice`, `by Alice and Bob` or `by Alice and 2 others`; compound or multi-author changes add an amber `Conflict` pill. Each row is a disclosure button (`aria-expanded`, `aria-controls`; closed details are `inert`). Opening one grows its details in place (`160ms`) and, for a live change, selects the section in the editor; the details hold where the section sits (its parent path, or `Top level`), each facet's detail, `By` with every contributor, the rationale notes as quotes (or `No rationale note provided`), and `Go to section` or `Inspect deleted section` (the tombstone modal, which a click on the row used to open directly). `Expand all` / `Collapse all`, `↑`/`↓`/`Home`/`End` between rows, filter chips only for `All`, the active filter and facets that have changes, the solo-edit note as a footnote, and the snapshot hash beside `Mark reviewed`. The row menus are unchanged. `SidebarResizer` became `PanelResizer`, configured per side; the open drawer's left edge is now a splitter too (`Resize review digest`, `280`–`560px`, `weft.drawerWidth`, `←` widens it), and the drawer's grid column is clamped so the editor keeps `400px`. `Collapse review digest` moved to the top left, before the title. Verified in the browser preview: a row opened onto its details and moved the editor to its section; the drawer widened `360→440px` by keyboard with the width kept; light and dark themes. |
| **Animated Checkpoint saved, fading after 2.6s** | `ba487ff` | `apps/desktop/src/components/NodeEditor.tsx`, `src/styles/app.css`, `src/__tests__/workspace.test.tsx` (`+1` test); `DESIGN.md`, `.impeccable/design.json`, [[Component-Design]] §5.3 | The confirmation was a static line that stayed until the next edit. Saving now pops a green `Checkpoint saved` pill in beside the button (`360ms`: rises `4px`, overshoots to `1.04`, settles), draws its tick and rings the rationale panel once (`900ms`). After `2.6s` it leaves through `Presence` (`120ms`); another save restarts it. The `role="status"` region around it stays mounted, so each save is announced. Verified in the browser preview: the pill mounted with `weft-saved-in`, switched to `weft-saved-out` about `2.6s` later and unmounted `120ms` after that. |
| **Pinned documents** | `7a6ef26` | `apps/desktop/src/pinnedDocuments.ts` (new), `src/components/WorkspaceSidebar.tsx`, `src/App.tsx`, `src/styles/app.css`, `src/__tests__/workspace.test.tsx` (`+1` test; the menu-order assertion gains `Pin to top`); `DESIGN.md`, `.impeccable/design.json`, [[Component-Design]] §5.3 | A document's menus now offer `Pin to top` (`Unpin` once pinned), after `Open` for a document that isn't open. Pinned documents sit in their own group above the rest: a small `Pinned` label with a pin glyph, the pinned rows in list order, a hairline, then `Other documents`. Pins are kept per installation in `localStorage` (`weft.pinnedDocuments`); no IPC command, nothing written to the document or shared. Deleting a pinned document drops its pin, and the row focused after a delete is the next one as shown (pinned first). Verified in the browser preview: pinning `Usability Study Protocol` moved it under `Pinned` above `Architecture Specification`, and the pin was stored. |

**Gates (`2026-12-20`, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `103` passed (`weft-core` `54`, `weft-desktop` `4`, `weft-eval` `15`, `weft-sync` `30`; no Rust source changed); `cargo bench -p weft-eval --bench core_benchmarks --locked -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core --locked` has no `tauri`, `tokio`, `tungstenite` or `mdns`. At `7a6ef26`: `pnpm --dir apps/desktop typecheck` exit `0`; `pnpm --dir apps/desktop test` exit `0`, `6` files, `52` passed (`types.test.ts` `3`, `find.test.ts` `5`, `presence.test.tsx` `5`, `review_and_sync.test.tsx` `6`, `truncation_tooltip.test.tsx` `8`, `workspace.test.tsx` `25`); `pnpm --dir apps/desktop build` exit `0` (`index-*.css` `72.05 kB`, `index-*.js` `421.31 kB`). The two earlier commits were checked out on their own in a temporary worktree: `90c4d29` typecheck `0`, `50` passed; `ba487ff` typecheck `0`, `51` passed. `.\.agent\skills\impeccable\scripts\impeccable.cmd detect --json apps/desktop/src` returned `[]`; 21st `check` on the new list, checkpoint, pinned-group and resizer CSS and the digest row component returned `0` errors, `0` warnings and `0` suggestions. The browser preview server (`weft-desktop-web`) was stopped afterwards.

**Frozen Stage 6 code baseline (Stage 7 reproducibility):** `7a6ef2651d31a63d95ab705c5ad0bff029d0f485` (`7a6ef26`) on `review-and-pins`. It replaces `e5eb6a0` (§8.3). It changes only the frontend: `Cargo.lock`, `apps/desktop/pnpm-lock.yaml`, every `Cargo.toml`, `apps/desktop/package.json`, `crates/`, `spikes/`, `apps/desktop/src-tauri/` and [[Evaluation-Results]] are byte-identical between `e5eb6a0` and `7a6ef26`. Stage 7 builds, benchmarks, probes and usability sessions must check out `7a6ef26` (or the merge that brings it into `main`) and install with the frozen lockfiles. The branch is not pushed or merged yet.

### 8.5 Stage 6e: Rich Section Text (`M7a.2`, `stage-6e-prosemirror-editor`)

`review-and-pins` was merged into `main` by the user (PR #8, merge commit `bf4cb04`). On `2026-12-21` the user asked for a ProseMirror + TipTap editor and decided, in order: both phases in Stage 6e with Phase A first; the section body only (the title stays an `<input>`, the rationale note a `<textarea>`); bold, italic, strikethrough, inline code, links, headings 1–3, bulleted and numbered lists with nesting, and quotes; formatting reviewed as part of `edit`; the rich-text non-goal amended by a dated amendment ([[Scope-and-Boundaries]] §3.1); and one commit per task on `stage-6e-prosemirror-editor`, cut from `bf4cb04`, with nothing pushed or merged until the user says so. The design is [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]; the tasks are in [[2026-12-21-stage-6e-prosemirror-editor]].

| Task | Commit | Scope |
|---|---|---|
| **1. Plan, scope amendment and requirements** | `a760e39` | Plan; `ADR-0010`; spec §5.1a and [[Scope-and-Boundaries]] §3.1 amendments; `ASM-03`; `FR-006` amended, `FR-035`, `FR-036`; `UC-005` amended, `UC-040`..`UC-042`; `AC-006` amended, `AC-048`..`AC-051`; `ADR-0002` amendment; `WBS-5.7`; `M7a.2`; `RISK-07` amended, `RISK-14`; planned `TEST-054`..`TEST-059`; `SRC-29`..`SRC-33`; glossary terms. Docs only. |
| **2. Phase A: TipTap body editor** | `b382af0` | `apps/desktop/src/components/BodyEditor.tsx` (new), `src/plainBody.ts` (new), `src/bodyEditorRegistry.ts` (new), `src/components/{NodeEditor,FindBar,FindHighlights,ContextMenu}.tsx`, `src/components/textEditMenu.ts`, `src/styles/app.css`, `src/test/{setupDom,bodyEditor}.ts` (new: jsdom layout stand-ins for ProseMirror and editor helpers), `vitest.config.ts`, `vite.config.ts` (TipTap and ProseMirror as their own `editor` chunk), `package.json` and `pnpm-lock.yaml` (`@tiptap/core`, `react`, `pm`, `starter-kit`, `extensions` at `3.35.3`, exact); `src/__tests__/body_editor.test.tsx` (new, `10` tests, `TEST-054`); the body tests in `workspace.test.tsx` and `review_and_sync.test.tsx` now drive the editor. Docs: [[Component-Design]] §5.3, `DESIGN.md`, `.impeccable/design.json`. The body `<textarea>` is a TipTap editor over the same plain text, one paragraph per line; a merged peer edit is one minimal replace step out of the undo history, so the caret stays; find tints matches as decorations; the Edit menu runs the editor's own commands. No IPC, Rust or `src-tauri` change. Frontend `typecheck`, `test` (`7` files, `62` passed) and `build` (`index` `413.40 kB`, `editor` `428.11 kB`) pass; checked in the browser preview (typing, Enter, save, find, Undo, placeholder; no console errors). |
| **3. Phase C core** | `c46e04f` | `crates/weft-core/src/rich_text.rs` (new), `src/{types,projection,document,service,lib}.rs`, `tests/rich_text_tests.rs` (new, `14` tests, `TEST-055`), `tests/types_and_boundaries.rs`. Docs: [[Data-Model]], [[Component-Design]] §2, [[Known-Limitations]] §17 (two concurrency limits confirmed). `BodyBlock`, `BlockType`, `ParentKind`, `InlineSpan` and `InlineMarks`; `ProjectedNode.body_blocks` (`None` for a plain body, `#[serde(default)]`). `rich_text::read_body` reads a body as rich only when its text holds `U+FFFC` and `spans()` reports a block marker; `body` stays the plain projection (block texts joined with `\n`), at any heads. `normalize_blocks` refuses a bad type, heading level, nesting deeper than `6` or a link that is not `http`/`https`/`mailto` (at most `2,048` characters) with `InvalidOperation`, writing nothing and quoting no text. `WeftDocument`/`WeftService::edit_node_body_blocks`: plain content on a plain body goes through `update_text` and stays plain; anything else through `update_spans` (formats expand after, links do not); equal content writes nothing. `edit_node_body` refuses a rich body. Tests cover round trips (lists, nesting, quotes, links, hard breaks), conversion, history reads, reload from bytes, validation, and three concurrent cases that converge. `cargo fmt`, `clippy -D warnings` and `cargo test --workspace` (all pass) run. |
| **4. Review of formatting** | `db1603d` | `crates/weft-core/src/{types,diff,rich_text}.rs`, `tests/semantic_diff_tests.rs` (`+4` tests), `tests/types_and_boundaries.rs`; `crates/weft-eval/src/{diff_accuracy,invariants}.rs`, `tests/{diff_accuracy_eval,convergence_proptest}.rs`. Docs: [[Review-and-Semantic-Diff-Design]] §2.1 and §2.5, [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] amendment, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §5 (as built), [[Component-Design]] §2.2, [[Diff-Accuracy-Evaluation]] §2 (Category H), [[Correctness-Evaluation]] §2 and §4.2. `SemanticFacet::Edit.formatting_changed` (`#[serde(default)]`): characters are matched across the window by Automerge element id (`rich_text::char_formats`), not by a character diff; a formatting-only change is an `edit` with equal excerpts and no conflict flag; formatting applied and removed in one window stays churn. Block markers, their `parents` and `attrs`, and objects created inside a body in Δ are traced to the owning node. `AC-051` scenario passes (`N1`, `N2` and the list indent `true`; new and deleted bold text `false`; own formatting excluded). Corpus Category H (`SC-H01`..`SC-H05`) with a `FormattingChanged` oracle: `diff_accuracy_eval` (`33` scenarios) `Micro-F1=1.0000 (TP=73, FP=0, FN=0)`, `Conflict-Flag F1=1.0000 (TP=17, FP=0, FN=0, TN=41)`, `103/103` auxiliary oracles; Categories A–G unchanged. Convergence proptest gains a `Format` action (marks, block types, nesting, links, splits, joins) and the `Edit` and post-drop edits write rich bodies as blocks; invariant 7 checks rich bodies; all `9` proptests pass at `256` cases (`172.88 s`). `cargo fmt`, `clippy -D warnings` and `cargo test --workspace` pass. |
| **5. Desktop rich text** | `c13f2fe` | `apps/desktop/src-tauri/{Cargo.toml,capabilities/default.json,src/{commands,error,lib}.rs,tests/ipc_smoke_tests.rs}`, `Cargo.lock` (`tauri-plugin-opener` `2.7.3`); `apps/desktop/package.json`, `pnpm-lock.yaml` (`@tauri-apps/plugin-opener` `2.7.3`, exact); `apps/desktop/src/{richText,links,bodySchema}.ts` (new), `src/components/{FormatToolbar,LinkEditor}.tsx` (new), `src/components/{BodyEditor,NodeEditor,ReviewDigestPanel,ContextMenu}.tsx`, `src/{App.tsx,plainBody.ts,types/ipc.ts,api/weftClient.ts,api/previewMock.ts,styles/app.css}`; `crates/weft-core/src/document.rs` (the rich-body refusal message is fixed text), `tests/rich_text_tests.rs` (`+1`: shared fixtures), `tests/fixtures/rich_text_fixtures.json` (new); tests `rich_text.test.ts` (new, `14`), `rich_body_editor.test.tsx` (new, `8`, `TEST-058`), `links.test.tsx` (new, `8`, `TEST-059`), `review_and_sync.test.tsx` (`+1`), the body tests in `body_editor.test.tsx`, `workspace.test.tsx` and `review_and_sync.test.tsx` now send block lists, and `ipc_smoke_tests.rs` (`+1`). Docs: [[Component-Design]] §5.2 and §5.3, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §4 and §6 (as built), [[Test-Strategy]] `TEST-058`. `edit_node_body_blocks` IPC (same debounce as `edit_node_body`; `InvalidOperation` messages fixed and quoting no text, `NFR-010`); Opener plugin with `opener:allow-open-url` scoped to `http://*`, `https://*`, `mailto:*`. The body editor holds the full schema with a sticky formatting toolbar, a link editor and Ctrl/Cmd+click links; every body edit goes out as blocks; a peer's formatting-only change keeps the selection exactly. One flaky wait in the pinned-documents test (`workspace.test.tsx` read `localStorage` before the effect that writes it) now waits for the write. `cargo fmt --check`, `clippy -D warnings` and `cargo test --workspace` (`123` passed, `0` failed); frontend `typecheck`, `test` (`10` files, `93` passed) and `build` (`index` `429.71 kB`, `editor` `428.12 kB`) pass; checked in the browser preview (formatted sample, toolbar italic, refused and accepted links, saves). |
| **6. Gates and baseline** | `eea6e52`, this commit | `eea6e52`: in the browser check the formatting toolbar wrapped in the default editor column with a hairline divider starting the second line; every group now leads with a divider and the toolbar clips the one that starts a line (`FormatToolbar.tsx`, `app.css`). As-built docs in the same commit: `DESIGN.md` (formats, toolbar, link editor, placeholder), `.impeccable/design.json` (formatted body; new Formatting Toolbar and Link Editor components), `PRODUCT.md`, `README.md`, [[Architecture-Overview]], [[System-Context]] (`TB-3`: the Opener scope). This commit records the gates and the new baseline (docs only). |

**Gates (`2026-12-21`, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `123` passed, `0` failed (Rust sources as at `eea6e52`; Stage 6e added `rich_text_tests.rs` `15`, `semantic_diff_tests.rs` `+4`, `ipc_smoke_tests.rs` `+1`; `diff_accuracy_eval` `33` scenarios, `Micro-F1=1.0000`, `Conflict-Flag F1=1.0000`, `103/103` auxiliary oracles; `convergence_proptest` `9` passed at `256` cases); `cargo bench -p weft-eval --bench core_benchmarks --locked -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core -e normal --locked` has no `tauri`, `tokio`, `tungstenite`, `mdns`, `opener`, `reqwest` or `hyper`. At `eea6e52`: `pnpm --dir apps/desktop typecheck` exit `0`; `pnpm --dir apps/desktop test` exit `0`, `10` files, `93` passed; `pnpm --dir apps/desktop build` exit `0` (`index-*.css` `74.81 kB`, `index-*.js` `429.70 kB`, `editor-*.js` `428.12 kB`). `.\.agent\skills\impeccable\scripts\impeccable.cmd detect --json apps/desktop/src` returned `[]`; 21st `check` on `FormatToolbar.tsx`, `LinkEditor.tsx`, the Stage 6e CSS and the divider fix returned `0` errors, `0` warnings and `0` suggestions. Browser preview (`weft-desktop-web`, mock workspace): the formatted sample section renders headings, bold, inline code, nested bullets, a quote and a link in the dark and light themes; toolbar italic keeps the selection and saves; `Ctrl+K` refuses `javascript:` with the inline message and links a valid address, keeping the word's italic; `Shift+Tab` reaches the toolbar's single tab stop, arrows move along it with a visible focus ring; no console errors. The preview server was stopped afterwards. A native `cargo run -p weft-desktop` session (the system browser opening a link through the Opener plugin) was not run; `links.test.tsx` covers the `openUrl` call and the capability scope is checked by inspection.

**Frozen Stage 6 code baseline (Stage 7 reproducibility):** `eea6e527ed6d5b2935b321aedc162bd649b0c5b2` (`eea6e52`) on `stage-6e-prosemirror-editor`, the last code commit of Stage 6e. It replaces `7a6ef26` (§8.4). Unlike the earlier re-freezes it changes the Rust crates and the lockfiles: between `7a6ef26` and `eea6e52`, `Cargo.lock` (`tauri-plugin-opener` `2.7.3`), `apps/desktop/pnpm-lock.yaml` and `apps/desktop/package.json` (`@tiptap/*` `3.35.3`, `@tauri-apps/plugin-opener` `2.7.3`), `apps/desktop/src-tauri/` (`Cargo.toml`, capability, commands, errors, IPC smoke test), `crates/weft-core` and `crates/weft-eval` changed; `crates/weft-sync`, `spikes/` and [[Evaluation-Results]] are byte-identical. Stage 7 builds, benchmarks, probes and usability sessions must check out `eea6e52` (or the merge that brings it into `main`) and install with the frozen lockfiles (`cargo build --locked`, `pnpm --dir apps/desktop install --frozen-lockfile`). The branch is not pushed or merged yet.


### 8.6 Stage 6f: Live Collaboration over LAN and Internet (`M7a.3`, `stage-6f-live-collaboration`)

The user merged Stage 6e into `main` (PR #9, `c0c76bf`). On `2026-12-21` the user asked for hybrid LAN and internet real-time collaboration for 3–10+ people, keeping Weft offline-first, with performance as the top priority, live carets with first names that fade when idle, presence and notices, checkpoint notes reaching every digest automatically, and a fix for a reported bug: simultaneous changes did not reach each other's review digest until a manual catalog fetch and sync. The user decided: iroh peer-to-peer; live opt-in per document with on-demand sync unchanged; an invite code for everyone; and, beyond the base scope, presence in the outline, follow a collaborator, activity notices and connection details. Design: [[ADR-0011-Live-Collaboration-over-iroh]]; tasks: [[2026-12-21-stage-6f-live-collaboration]]. Work is on `stage-6f-live-collaboration`, cut from `c0c76bf`, and was committed on the user's word on `2026-12-22` as `7669ccf` (code, tests and docs in one commit).

**Root causes of the reported bug (found in the code):** (1) sync ran only on demand; (2) when a peer synced with this computer, `LanSyncServer` merged the changes but nothing told this computer's webview, so its outline and digest stayed stale until it synced back; (3) the editor saved whole bodies, so a stale editor reverted a collaborator's merged change on the next keystroke. Fixes: the live engine pushes changes; the `EventBridge` emits `weft://sync-applied` after an inbound session that changed a document; body writes carry the editor's base and are merged three ways (`merge_body_blocks`).

| Area | Files | Scope |
|---|---|---|
| **`weft-core`** | `src/body_merge.rs` (new), `src/{service,document,lib}.rs`, `tests/live_and_merge_tests.rs` (new, `6` tests, `TEST-060`) | Live steps (staged joins, per-link sync states, in-memory commits, heads, queued-edit count), Automerge body cursors, `project_tree`, `edit_node_body_blocks_from` and the three-way merge. No networking dependency. |
| **`weft-sync`** | `Cargo.toml` (`iroh` `1.7.0`, `blake3` `1`, `base64` `0.22`, `automerge` `0.12.0`), `src/live/{mod,wire,invite}.rs` (new), `src/lib.rs`, `tests/live_tests.rs` (new, `5` tests, `TEST-061`) | `LiveNode`: one iroh endpoint (minimal preset, ALPN `weft/live/1`), invite codes, room proof over the TLS exporter, full-mesh links, continuous sync, heads announcements, presence, activity, members, redial, path and RTT. Three-peer stalls seen early on (bi streams not accepted on outgoing connections, a stuck in-flight marker) were fixed; the suite then passed `30` of `30` repeated runs. |
| **Desktop shell** | `src-tauri/src/live.rs` (new), `src/{commands,state,error,lib}.rs`, `tests/live_ipc_tests.rs` (new, `2` tests, `TEST-062`), `tests/ipc_smoke_tests.rs` | `LiveHub` (lazy node, `live/` files, 100 ms live commits, resume at startup), `EventBridge` (`weft://live`, `weft://sync-applied`), ten commands (`35` in all), `edit_node_body_blocks` gains `base` and returns the merged body. |
| **Frontend** | `src/live/{liveStore,identity,presence,useIdleNow,useLiveSync}.ts`, `src/live/{LiveUi,LiveDialogs}.tsx` (new), `src/components/{BodyEditor,NodeEditor,DocumentTree,TitleBar,WorkspaceSidebar}.tsx`, `src/{App.tsx,plainBody.ts,types/ipc.ts,api/weftClient.ts,api/previewMock.ts,styles/app.css}`, `src/__tests__/live.test.tsx` (new, `14` tests, `TEST-063`..`TEST-066`), `workspace.test.tsx`, `review_and_sync.test.tsx` | Selector-based live store; carets as ProseMirror decorations with idle fade; title carets; title-bar avatars, count and people panel; outline dots; follow; notices; invite and join dialogs; live refresh (projected tree per change, digest after 600 ms quiet in `Review`); base-aware saves; `?live=demo` preview with two simulated collaborators. No new npm package. |

**21st MCP:** `find` was used to compare presence and cursor components before building; `check` on the live UI returned `0` errors, `0` warnings and two suggestions (hard-coded white and black ink on peer-coloured labels), both applied (`--peer-ink: var(--accent-ink)`).

**Browser preview (`weft-desktop-web`, `?live=demo`):** title bar shows the live dot, two avatars and `3`; the sidebar marks the live document; outline dots show, including the roll-up onto a collapsed parent; Noor's body caret carries her first name and fades after 4 s; the panel lists `Local network · 3 ms · typing` and `Relay · 84 ms · idle`; Follow moves the editor to Kai's section and shows the banner and Kai's idle title caret; Join previews and opens the shared "Hackathon Plan"; Go live opens the invite dialog; both themes; no console errors. Two fixes came from this check: overlapping idle avatars now use an opaque muted colour instead of opacity, and the Join dialog retakes initial focus when opened from a menu.

**Gates (`2026-12-21`, working tree, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test -q --workspace` exit `0`, `148` passed, `0` failed; `cargo tree -p weft-core -e normal --locked` has no `tauri`, `tokio`, `tungstenite`, `mdns`, `iroh`, `opener`, `reqwest` or `hyper`; `pnpm --dir apps/desktop typecheck` exit `0`; `pnpm --dir apps/desktop test` exit `0`, `11` files, `106` passed; `pnpm --dir apps/desktop build` exit `0` (`index-*.css` `82.87 kB`, `index-*.js` `467.16 kB`, `editor-*.js` `428.12 kB`). Not run: the manual two-computer check across networks ([[Test-Strategy]] §5) and a native `cargo run -p weft-desktop` session.

**Gates re-run at `7669ccf` (`2026-12-22`, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `148` passed, `0` failed; `cargo bench -p weft-eval --bench core_benchmarks --locked -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core -e normal --locked` has none of the crates listed above; `pnpm --dir apps/desktop typecheck` exit `0`; `pnpm --dir apps/desktop test` exit `0`, `11` files, `106` passed; `pnpm --dir apps/desktop build` exit `0` (same sizes as above); Impeccable `detect --json apps/desktop/src` returned `[]`. The manual two-computer check and a native `cargo run -p weft-desktop` session were still not run.

**Frozen Stage 6 code baseline (Stage 7 reproducibility):** `7669ccf40a9f8d92c67a375701c0d4ca750b489d` (`7669ccf`) on `stage-6f-live-collaboration`, recorded on the user's word on `2026-12-22`. It replaces `eea6e52` (§8.5). Between `eea6e52` and `7669ccf`, `Cargo.lock` (`iroh` `1.7.0` and what it brings in, `blake3`, `base64`), `crates/weft-core`, `crates/weft-sync`, `apps/desktop/src-tauri/` (sources and tests) and `apps/desktop/src` changed; `crates/weft-eval`, `spikes/`, `apps/desktop/package.json`, `apps/desktop/pnpm-lock.yaml`, the Tauri capabilities and [[Evaluation-Results]] are byte-identical. Stage 7 builds, benchmarks, probes and usability sessions must check out `7669ccf` (or its merge into `main`, `595fb17`) and install with the frozen lockfiles (`cargo build --locked`, `pnpm --dir apps/desktop install --frozen-lockfile`). The user chose to record it before the manual two-computer check ([[Test-Strategy]] §5), which is still to be run; a code fix that comes out of it needs a new recorded baseline. `7669ccf` was merged into `main` on `2026-12-22` (PR #10, `595fb17`, whose files are identical to `7669ccf`).

### 8.7 Visible Join Button (`2026-12-22`)

Committed as `55b2468`. About to share a document for the first time, the user could not find where to enter an invite code: `Join live document…` was only in the `⋯` menu beside Documents, and the invite dialog did not say where the code goes. Frontend only, no new dependency:

- **Join** is a labelled button in the Documents header, and `Join live document` sits beside `Import .weft` when there are no documents (`WorkspaceSidebar.tsx`, `app.css`). The menu entry stays. The header fits at the narrowest sidebar (`200px`).
- The invite dialog says to choose **Join** beside Documents and to keep Weft open meanwhile (`LiveDialogs.tsx`).
- **Fixed on the way:** closing the join or invite dialog dropped keyboard focus on the page, because the workspace goes inert and blurs the trigger before the dialog mounts. Both now get their trigger from `App.tsx`, as the other dialogs do; after going live, focus goes to the title bar's live button.

**Gates (`2026-12-22`, `Confirmed`):** `pnpm --dir apps/desktop typecheck` exit `0`; `test` exit `0`, `11` files, `107` passed (`+1`, the join flow, which had no test in the app; it fails without the focus fix); `build` exit `0` (`index-*.css` `82.99 kB`, `index-*.js` `468.10 kB`, `editor-*.js` `428.12 kB`); Impeccable `detect` `[]`; 21st `check` on the new header markup and CSS `0` findings. Browser preview: button, `200px` sidebar, code preview, and focus from the button, the menu and Go live; no console errors. Rust sources are unchanged from `7669ccf`, so the Rust gates were run once it was committed, below.

**Gates re-run at `55b2468` (`2026-12-22`, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --locked` over every workspace package, run per package, exit `0`, `148` passed, `0` failed (`weft-core` `87`, `weft-eval` `15`, `weft-sync` and `weft-desktop` `46`); `core_benchmarks -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core -e normal --locked` has no networking or desktop crates; the frontend gates above gave the same results again.

**Frozen Stage 6 code baseline (Stage 7 reproducibility):** `55b2468418a6183bdb1ff05dbce200bda8579215` (`55b2468`) on `stage-6f-live-collaboration`, recorded on the user's word on `2026-12-22`. It replaces `7669ccf` (§8.6). Only `apps/desktop/src` changed in code; `Cargo.lock`, `crates/`, `apps/desktop/src-tauri/`, `apps/desktop/package.json`, `apps/desktop/pnpm-lock.yaml`, `spikes/` and [[Evaluation-Results]] are byte-identical to `7669ccf`. Stage 7 builds, benchmarks, probes and usability sessions must check out `55b2468` (or the merge that brings it into `main`) and install with the frozen lockfiles. The manual two-computer check ([[Test-Strategy]] §5) is still to be run; a code fix that comes out of it needs a new recorded baseline.

### 8.8 Leaving and Returning Live, Replaced Codes, and an Editor Crash (`2026-12-22`)

On `stage-6f-live-collaboration`, committed after `f967aca` on the user's word on `2026-12-22`, code, tests and docs in one commit; not pushed. The user tried live collaboration with another person and reported two faults, asking that stopping concern only the person who stops, that going live again use the same code and find the same people (the inviter's code, for someone who joined), that a replaced code say so, and that LAN Sync be checked for the same faults.

**Fault 1, root causes:** a link that ended for any reason left its member listed as "Reconnecting…" and redialled for good, although a `Bye` had been sent; Stop live dropped the room's secret and members, so the next Go live made a new code, for guests too; nothing told a guest that a code had been replaced; and pasting another code for a document already live did nothing. **Fix** ([[ADR-0011-Live-Collaboration-over-iroh]] §7): goodbyes are honoured (and sent before the app closes), stopped sessions are remembered in `rooms.json`, Go live continues them, and a replaced code is detected and explained.

**Fault 2, root cause:** pressing Enter in a numbered list above a collaborator's caret failed with "Internal workspace lock failed during edit_node_body_blocks", and so did every later save until a restart. Automerge `0.12.0`'s debug-only self-check panics for a cursor on a deleted character at the end of a text (`op_set.rs:846`), and it did so while the live pump held the service mutex. Reproduced in `weft-core` tests with the user's exact panic; the tests also showed a second one, present in release builds too, for a caret pointing into another section (`op_set.rs:870`). **Fix** (§8 there): the self-check is off for that crate, caret lookups cannot panic, and `WeftService::lock_shared` recovers the service after any panic.

**LAN Sync, checked for the same faults:** turning discovery off and on is seen by other computers within about a second (measured once between two instances on this computer), but the open window only re-read the list on **Refresh peers**; it now does so every 2 s. Syncing a document whose owner stopped sharing it gave a generic protocol error; it now says so, and fetches the catalog again. LAN Sync keeps no session, so there is nothing to reconnect.

| Area | Files | Scope |
|---|---|---|
| **`weft-core`** | `Cargo.toml` (workspace, `[profile.dev.package.automerge]`), `src/{document,service,sync_session}.rs`, `tests/live_and_merge_tests.rs` (`+4`, `TEST-060`) | `lock_shared` with recovery; guarded cursor lookup. |
| **`weft-sync`** | `src/live/{mod,wire}.rs`, `src/server.rs`, `tests/live_tests.rs` (`+6`, `TEST-061`), `2` unit tests | Members present, away or on another code; `Bye` reasons; remembered and expired sessions; `GoneLive`/`LiveStart`; `CodeExpired`; joining asks before it opens a room. |
| **Desktop shell** | `src-tauri/src/{commands,error,lib,live,state}.rs`, `tests/live_ipc_tests.rs` (`+3`, `TEST-062`), `tests/ipc_smoke_tests.rs` | `live_go` gains `fresh` and says how it started; `LiveHub::stop` and `forget`; `AppState::close`; errors `LiveCodeExpired`, `LiveNotLive`, `NotShared`. |
| **Frontend** | `src/App.tsx`, `src/live/{LiveDialogs,LiveUi}.tsx`, `src/live/{liveStore,presence,useLiveSync}.ts`, `src/components/LanSyncModal.tsx`, `src/api/{weftClient,previewMock}.ts`, `src/types/ipc.ts`, `src/styles/app.css`, `src/__tests__/{live,review_and_sync}.test.tsx` (`+7`, `TEST-017`, `TEST-065`, `TEST-066`) | "Live again…" notice instead of the invite, the replaced-code dialog, new notices, position sent again when a session restarts, LAN peer list refresh. |

**Two test faults met on the way:** `three_peers_form_a_mesh_from_one_invite` failed once in 12 runs because the test read a body and wrote it back under two locks, so an edit arriving between them was overwritten; it now does both under one. The new restart test failed now and then while it gave the restarted peer a new identity, which the app never does; with the same identity, 12 runs of the suite had no failed dial.

**Gates (`2026-12-22`, working tree, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `163` passed, `0` failed (`+15`); `core_benchmarks -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core -e normal --locked` has no networking or desktop crates; `pnpm --dir apps/desktop typecheck` exit `0`; `test` exit `0`, `11` files, `114` passed (`+7`); `build` exit `0` (`index-*.css` `83.00 kB`, `index-*.js` `472.89 kB`, `editor-*.js` `428.12 kB`); Impeccable `detect` `[]`; 21st `check` on the new dialog reported one error, the click-outside-to-close backdrop, which every dialog here has together with `Esc` and buttons. Browser preview: join, stop, go live again (notice, no code), a replaced code (dialog at full size and at `480x640`, `Esc` returns focus to Go live, both actions). Not run: the fixes between two computers, and a native `cargo run -p weft-desktop` session.

**Baseline:** `55b2468` stays the recorded frozen Stage 6 code baseline until a new one is recorded on the user's word.

### 8.9 A Crash Right After a Live Edit No Longer Splits a Document (`2026-12-22`)

On `stage-6f-live-collaboration`, after `7a03731`, in the working tree. [[Known-Limitations]] §18 recorded the fault as not fixed: live edits were sent at once but reached this computer's disk only with the next once-a-second write. After a crash in between, the next edit reused a change number collaborators already had, and the document refused to sync for good (`duplicate seq N found for actor …`).

**Reproduced first**, in tests that failed before the fix: on the real file store, for live links and for typing during an on-demand LAN sync, and between two live nodes over loopback. The reload from disk after a panic (§8.8) had the same gap.

**Fix** ([[ADR-0011-Live-Collaboration-over-iroh]] §9, where the alternatives are compared): an edit is appended to a per-document change log before the message that carries it is generated, and the log is flushed to disk before that message leaves. The user chose this over writing the whole document before each send. Typing waits for neither the flush nor the network.

| Area | Files | Scope |
|---|---|---|
| **`weft-core`** | `src/change_log.rs` (new), `src/{fs_store,memory_store,traits,document,service,sync_session,lib}.rs`, `tests/live_crash_tests.rs` (new, `11`) and `tests/common/` (new), `tests/service_and_sync_tests.rs`, `5` unit tests (`TEST-060`) | `changes.log`; `LocalStore::append_doc_changes` and `flush_doc_changes`; `log_unsaved_edits` before every generated message; the on-demand session flushes before it sends. |
| **`weft-sync`** | `src/live/mod.rs`, `tests/live_tests.rs` (`+3`, `TEST-061`) | Link writers flush before a `Sync` frame, without the service lock. |

**Found on the way:** a log left by a crash could have kept a document from opening if an older build had edited it in between, so each log names the `doc.automerge` it extends and is ignored for any other.

**Cost, measured once while choosing the fix** (a scratch program on this Windows computer with an NVMe SSD, not Stage 7 data): appending took 25–42 µs at the median and flushing 2.0–2.3 ms, 43 ms at worst; writing the whole document instead took about 5 ms at the median, plus up to 6 ms to encode one with 20,000 changes.

**Do the tests notice?** Seven parts of the fix were taken out one at a time: the log, both flushes, the order of appending and marking as saved, the document id in the log, and the rules for unfinished joins and received edits. Each time at least one test failed.

**Gates (`2026-12-22`, working tree, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; every suite of `cargo test --workspace --locked` exit `0`, `182` passed, `0` failed (`+19`; run as five parallel groups); `core_benchmarks -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core -e normal --locked` has no networking or desktop crates; `pnpm --dir apps/desktop typecheck` exit `0`; `test` exit `0`, `11` files, `114` passed; `build` exit `0`. The frontend did not change. Not run: a crash of the real app, a real power loss, and the fix between two computers.

**Baseline:** unchanged, `55b2468`, until a new one is recorded on the user's word.

### 8.10 A Document Brought Back After a Delete Still Syncs (`2026-12-22`)

On `stage-6f-live-collaboration`, after `6e4dfd4` (§8.9), in the working tree. Found while fixing §8.9: a document deleted here and brought back as an older copy reached the same `duplicate seq` fault without any crash. This computer edited it as the same actor as before, from an earlier point in that actor's numbering.

**Reproduced first**, on the real file store, in four tests that failed before the fix: importing an older `.weft`, joining live again from someone who is behind, joining from someone who has none of this person's edits, and LAN Sync from someone who is behind.

**Fix** ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6, where the alternatives are compared): every copy that arrives by import, join or sync gets an actor of its own, stored beside the document. Documents created here, and those saved by earlier builds, are edited as the profile's actor, as before. The user approved it together with §8.9. Typing reads and writes nothing more than it did.

| Area | Files | Scope |
|---|---|---|
| **`weft-core`** | `src/{service,traits,fs_store,memory_store,document}.rs`, `tests/returning_copy_tests.rs` (new, `9`), `tests/{document_lifecycle_tests,live_crash_tests,service_and_sync_tests}.rs` (`TEST-052`, `TEST-060`) | `docs/<doc_id>/actor`; `LocalStore::save_doc_actor` and `load_doc_actor`; both of a person's actors count as their own in the digest and the document list. |
| **`weft-sync`** | `tests/live_tests.rs` | Its test store passes the two new methods on. |
| **Desktop** | `src/components/SettingsDialog.tsx` | The Actor ID row in Settings now says "Marks your edits in documents created on this device". |

**Changed on purpose:** a test that expected a peer's rename to carry the peer's profile actor now expects the actor of their copy. Someone who comes back to a document they had worked on, and edits it, is shown with a short id behind their name there ([[Known-Limitations]] §15).

**Do the tests notice?** Eight parts of the fix were taken out one at a time: the new actor on import, on a live join and on LAN Sync, storing it, using it after a name change, replacing a damaged one, and each of the two actors in the filter for one's own edits. Each time at least one test failed.

**Gates (`2026-12-22`, working tree, `Confirmed`):** `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; every suite of `cargo test --workspace --locked` exit `0`, `191` passed, `0` failed (`+9`; run as five parallel groups); `core_benchmarks -- --test` all `27` smoke cases `Success`; `cargo tree -p weft-core -e normal --locked` has no networking or desktop crates; `pnpm --dir apps/desktop typecheck` exit `0`; `test` exit `0`, `11` files, `114` passed; `build` exit `0`. Not run: the fix in the real app, or between two computers.

**Baseline:** unchanged, `55b2468`, until a new one is recorded on the user's word.

---

### 8.11 Interface Overhaul and Split View (`2026-12-22`)

On `ui-overhaul-split-view`, cut from `main` at `60e5d90`; one commit per phase, not pushed. The user asked for the interface to be redesigned throughout and for a split view, planned first ([[2026-12-22-ui-overhaul-split-view]]) and then built. Decisions about panes are in [[ADR-0012-Split-View-Panes]]; the look and behaviour are in `DESIGN.md`.

| Commit | Scope |
|---|---|
| `cd7c2fb` | Audit and plan. |
| `5282902` | **Design system:** one scale each for type, spacing, controls, corners, layers and motion in `tokens.css`; contrast raised where it fell under 4.5:1; stylesheet moved onto the tokens. |
| `552ddc8` | **Shell:** no title bar; the sidebar's top row and the pane header drag the window. The sidebar collapses to a rail, has Back and Forward, and keeps only the user's name and Settings at its foot. `tauri.macos.conf.json` keeps the native macOS controls. |
| `0e43f4c` | **Components:** editor, review digest, dialogs, menus, find bar and live controls refined onto the system. |
| `6ca2622` | **Split view:** `src/panes/`, the read-only `get_document_view` command, live refresh for every document on screen, panes kept between launches. |
| `3eeb96f` | **Dragging** documents, sections and panes, and **Open in Split View**. |
| `5044e53` | Regression tests for what panes share with the rest of the app. |
| `21ba33a` | Findings of the final review, below. |

**Final review.** Reading the branch as a whole, and using it zoomed and with reduced motion, found faults the tests had not: a refused shortcut was only read out, not shown; a pane that became narrow squeezed its text for a moment before its digest gave way; reduced motion gave every property a `1ms` transition, so sizes read right after a change were the old ones (this rule was older than the overhaul); closing the other panes left someone followed in a pane that was gone; and reopening a pane ignored the minimum size. All are fixed; each except the reduced motion rule, which jsdom cannot run, has a test. What can be done to panes moved out of `App.tsx` into `panes/usePaneCommands.ts`.

**Measured in the browser preview** (four panes, development build): 120 pointer moves of a drag made 51 DOM changes and no long task; a keystroke took a median `0.8 ms` and changed nothing in a pane on another document. These are checks against regressions, not evaluation results (`NFR-005`).

**Gates (`2026-12-22`, `Confirmed`):** at `21ba33a`, `pnpm --dir apps/desktop typecheck` exit `0`; every test file, run as four parallel groups, `16` files, `170` passed, `0` failed (`+56`); `vite build` exit `0` (`index-*.css` `94.93 kB`, `index-*.js` `514.63 kB`, `editor-*.js` `428.12 kB`; Vite notes that one chunk is over `500 kB`); `cargo fmt --all -- --check` exit `0`. At `6ca2622`, the last commit with a Rust change, `cargo clippy --workspace --all-targets -- -D warnings` exit `0` and `cargo test --workspace --locked` `192` passed, `0` failed (`+1`). Not run: the desktop window itself, on any system (everything above used the browser preview and the tests); macOS and Linux; `core_benchmarks`; Impeccable `detect`.

**Baseline:** unchanged, `55b2468`, until a new one is recorded on the user's word.

---

### 8.12 Home Page, Change Marks and Keys (`2026-12-22`)

On `ui-overhaul-split-view`, after §8.11, not pushed. The user tried the overhaul and asked for nine changes; each is a commit of its own where it could be, checked on exactly what was staged.

| Commit | Scope |
|---|---|
| `883d178` | **Cut-off text fades** instead of ending in dots. One CSS rule with a scroll timeline, so nothing is measured; `useCutOff` for the title field. |
| `8508cc8` | **Home page** (`FR-052`): where Weft starts and where New document leads. Greeting by the clock, name and starting sections, Import, Join, the last split view, recent documents. New document is marked as current only while it shows. |
| `51da097` | **Core** (`FR-036`, `FR-048`): each formatting change, where the body changed, and which ends of an excerpt were cut. New fields only, all optional when read. |
| `a0b7930` | Cut-off text keeps fading after a pane has settled into place. |
| `df997c6` | **Digest:** opening a row moves nothing in the editor; Go to section marks the changes where they are, with a key; formatting changes are listed in words. |
| `00511c9` | **Delete buttons fill** for a second before a press counts, and empty when left (`FR-034`, `FR-008`). |
| `e689d5d` | **Window keys** (`FR-049`, `FR-050`): `F11`, find next with `Ctrl+G`, and none of the browser's shortcuts or developer tools in the app window. |
| `a3839a2` | **Settings** opens on Profile, first in its list, and says less. **Keyboard shortcuts** has a page to search, by words or by pressing keys, and there are five new ones (`FR-051`). |

**Decided on the way.**

- *Filling is not deleting.* "Hover the delete button" could mean that a full button deletes by itself. It does not: a press is still needed, so resting the pointer there by accident is harmless.
- *The panes of the last session are offered, not restored.* The user asked for the app to start on the home page; the split view is one click away there until a document is opened ([[ADR-0012-Split-View-Panes]] §7).
- *Shortcuts are fixed.* The user's reference picture had a pencil on each row and a "Changed" group. Weft has nothing to change them with, so both were left out.
- *Developer tools are off in `cargo run` too.* The browser preview has them (`README.md`).

**Faults found while building.** A find match in a section that remembered another scroll position was selected but not scrolled to. A pane that settled into place ended the fade of its cut-off title, since that fade is an animation. The new `Ctrl+Shift+Enter` did nothing from inside the text, where the editor claims every `Enter`; only trying it in the preview showed this, and the test now starts there.

**Tried in the browser preview** in both themes, with one and two panes, at the smallest window size, with reduced motion, and in `SilentMerge`, which shows no digest, count or mark.

**Digest cost.** Two pairs of runs of the digest benchmark before and after `51da097` gave `390.5` against `349.3 ms` and `352.7` against `378.8 ms`: no difference beyond the noise between runs. This is a check against regressions, not an evaluation result (`NFR-005`).

**Gates (`2026-12-22`, `Confirmed`):** at `a3839a2`, `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `196` passed, `0` failed (`+4`); `typecheck` exit `0`; every frontend test file, run as three parallel groups, `223` passed, `0` failed (`+53`); `vite build` exit `0` (`index-*.css` `103.19 kB`, `index-*.js` `541.34 kB`, `editor-*.js` `428.12 kB`; one chunk over `500 kB`, as before). Not run: the desktop window itself, on any system, which `F11` and the blocked shortcuts depend on most; macOS and Linux; the full `core_benchmarks`; Impeccable `detect`.

**Baseline:** unchanged, `55b2468`, until a new one is recorded on the user's word.

### 8.13 Create, About and One Version (`2026-12-23`)

On `ui-overhaul-split-view`, after §8.12. The user asked for smaller things after trying the home page.

| Commit | Scope |
|---|---|
| `266726c` | **The home page's button says `Create`.** An arrow in a circle read as sending a message to a chatbot. **No teal on fields that open focused:** the name field there and the search fields in Settings (Keyboard shortcuts included) only darken their edge; other fields keep the halo. **The delete dialog's button** says `Export to .weft`. |
| `cb9ae80` | **One version for the codebase,** in the root `Cargo.toml`, now `0.2.0` ([[Versioning]]); it used to be written in six places. `CHANGELOG.md` says what each version brought. **About** describes a local-first app and shows the running app's version. |

**Is Weft local-first, offline or hybrid?** Local-first, which already covers working offline: the document on this computer is the original, editing never waits for a network, and LAN Sync and live editing carry copies between computers when the user chooses to share. "Hybrid" was left out. It usually means an app built with web technology, or one whose documents live partly in a cloud; the second is not true of Weft. The project's formal title keeps "Offline-First", as approved ([[Project-Outline-Reference]]).

**Found while checking.** Two frontend tests failed once while the Rust checks ran beside them, and pass on a quiet computer. Both were races in the tests, not faults in the app: one read a pin from storage before it was saved, the other gave a caret `150 ms` before it counts as idle.

**Gates (`2026-12-23`, `Confirmed`):** at `cb9ae80`, `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `196` passed, `0` failed; `typecheck` exit `0`; every frontend test file `226` passed, `0` failed (`+3`); `vite build` exit `0`. The debug build of `weft-desktop.exe` reports file and product version `0.2.0`. Tried in the browser preview in both themes; not run: the desktop window.

**Baseline:** unchanged, `55b2468`.

### 8.14 Licence and Repository Files (`2026-12-23`)

On `license-and-repo-files`, which continues `ui-overhaul-split-view`. The repository was public without a licence, which let nobody use it; the user chose PolyForm Noncommercial.

| Commit | Scope |
|---|---|
| `d8ced01` | **PolyForm Noncommercial License 1.0.0:** `LICENSE.md` is the official text, compared with the PolyForm project's own copy, behind a `Required Notice` for "The Weft Authors". Every package names it (`PolyForm-Noncommercial-1.0.0`). **Fonts:** `THIRD-PARTY-NOTICES.md` has each font's copyright, source and the SIL Open Font License 1.1. **In the app:** About links to Weft's licence and shows each font's. Both files go beside the program when it is built. |
| `f6c9a24` | **Checks on GitHub** for pull requests and `main`, and the two racing tests of §8.13 made steady. |
| `1e6cca9` | `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant 2.0), `SECURITY.md`, two issue forms and a pull request template. |

**Where the fonts came from** was not written down when they were added. Their hashes match the files of Fontsource's packages (`5.3.2` for Inter, `5.3.1` for the others), so Weft ships them unchanged. That matters for OpenDyslexic, whose name is reserved: Weft must not change those files and keep the name.

**Can the dependencies be used this way?** Yes. The `666` crates that any part of the workspace can use, on any system, and the `61` npm packages the app needs are under permissive licences, except five crates under the Mozilla Public License 2.0, which Tauri brings in and which are used unchanged.

**Gates (`2026-12-23`, `Confirmed`):** at `f6c9a24`, `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; `cargo test --workspace --locked` exit `0`, `196` passed, `0` failed; `typecheck` exit `0`; every frontend test file `227` passed, `0` failed (`+1`); `vite build` exit `0`. The debug build puts `LICENSE.md` and `THIRD-PARTY-NOTICES.md` beside `weft-desktop.exe`, whose file properties name the copyright. No installer was built.

**Baseline:** unchanged, `55b2468`.

### 8.15 Clashing Edits (`2026-12-23`)

On `clashing-edits`, cut from `main` at `7532129`; one commit per phase, not pushed. The user asked whether an algorithm or language processing could merge changes to words, numbers and punctuation with more care than character by character. The answer was plain rules that find the places and a person who decides, which the user approved ([[ADR-0013-Clashing-Edits]], [[Scope-and-Boundaries]] §3.3).

| Commit | Scope |
|---|---|
| `9c3e4e4` | **Finding:** `weft-core` reads from the history where changes met without having seen each other, compares them word by word, and adds `clashes` to each digest entry (`clash/`, `words.rs`). |
| `170d76e` | **Whole words while live:** the three-way merge of a body save no longer mixes the letters of two words or numbers. |
| `1015024` | **Settling:** `settle_clash` writes the version a person chose and notes on the section that this clash is over. Category I (`SC-I01`..`SC-I08`) and a property test in `weft-eval`. |
| `bfcd4f7` | **In the app:** `Needs a choice` on the digest row, and in it every version with its author and one button. |
| `d72899a` | **A kept version is written in one piece,** found while writing this up, see below. |

**Decided while building.**

- *Clashes are not stored.* They follow from the history, so every copy finds the same ones, and there is nothing to keep in step between computers.
- *A note says that a clash is settled.* The random test settled a clash with a choice that left the words as they were, and the question came back. The text alone cannot say that someone has decided.
- *No recommended version.* Every version has the same button. Weft does not know which is right, and a highlighted one would say that it does.
- *`Review` only.* Clashes are part of the digest. `SilentMerge` holds the same text and says nothing, as in the study design ([[Usability-Study-Plan]]).

**Faults found while building.** Two list items added at one place were taken for a clash. "It" changed to "meet" and to "$45" was called a number. Long live sessions made the digest slow (`780 ms` after `300` keystrokes by each of two people), until meetings in sentences far apart were skipped; it is about `38 ms` now, `12 ms` without the clash check. In a live merge, removing a sentence while the other person changed a number in it left a stray digit behind. And two people who kept the same version before syncing got `115` for `15`, or one sentence back as three questions. The words still double then, since both people typed them, but as a whole and with one question ([[Known-Limitations]] §22).

**Diff accuracy:** `diff_accuracy_eval` (`SC-A01`..`SC-I08`, `41` scenarios): `Micro-F1=1.0000 (TP=81, FP=0, FN=0)`; `Conflict-Flag F1=1.0000 (TP=25, FP=0, FN=0, TN=41)`; `126/126` auxiliary oracles. As before, this shows that the code follows its rules on authored scenarios, not how it does on other people's documents ([[Known-Limitations]] §7).

**Gates (`2026-12-23`, `Confirmed`):** at `d72899a` with the version raised to `0.3.0`, `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; every test of the workspace `234` passed, `0` failed; no Tauri, Tokio or network crate in `weft-core`; `typecheck` exit `0`; every frontend test file `235` passed, `0` failed; `vite build` exit `0`. The random settle test also passed `3` runs of `200` cases. Tried in the browser preview in both themes and in a narrow window. Not run: the desktop window, and two real computers.

**Baseline:** unchanged, `55b2468`. This changes `weft-core` and the digest, so Stage 7 needs a new one.

### 8.16 Production Readiness (`2026-12-25`)

On `production-readiness`, cut from `main` at `8d1246f`; not pushed. The user asked for an audit and its fixes before branding, installers and updates. The findings, open risks and results are in [[Production-Readiness]].

| Commit | Scope |
|---|---|
| `4c2b3a8` | **Work is not lost:** the workspace lock and single instance, the `Saver`, damaged documents and settings, malformed input, startup errors. |
| `d5a9a52` | **Network and window:** the LAN listener opens at the first share and refuses web pages, limits, the content policy, the live key and sessions. |
| `30d398b` | **The document list** keeps what it worked out about each document. |
| `0676b0f` | **A page for drawing errors,** with Reload. |

**Decided while building.**

- *The lock is in `weft-core`, next to the store,* so that whatever opens a workspace has to face it. The single-instance plugin alone is a convenience: it goes by the app's identifier, not by the folder.
- *The question before closing does not use the dialog plugin.* That one reports the X and Escape as its second button, so closing the question would have thrown the edits away. This showed in the real window, not in a test.
- *Nothing damaged is deleted or repaired.* It is left or renamed, so that someone can still look at it.
- *Digests are not made faster here,* only not repeated. How long one takes is part of what Stage 7 measures.

**Gates (`2026-12-25`, `Confirmed`):** at `0676b0f` with the version raised to `0.3.1`, `cargo fmt --all -- --check` exit `0`; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit `0`; every test of the workspace `249` passed, `0` failed; no Tauri, Tokio or network crate in `weft-core`; `typecheck` exit `0`; every frontend test file `239` passed, `0` failed; `vite build` exit `0`. Tried in the real window on Windows ([[Production-Readiness]] §5). Not tried: Linux, macOS, two computers.

**Baseline:** unchanged, `55b2468`.

### 8.17 Logo, Packages and Updates (`2026-12-25`)

On `packaging`, cut from `production-readiness`; merged into `main` (PR #16, `1c41bfc`) and tagged `v0.4.0` on `2026-12-26`. The user chose the logo "One Thread" from three, and asked for every processor of each system, without paid certificates. How it works is in [[Packaging]] and [[Releasing]]; [[Installing-Weft]] is for the people who use it.

| Commit | Scope |
|---|---|
| `edb921a` | **The mark,** as app icon, `.weft` file icon and in the first-run dialog and About. |
| `88fde7d` | **Opening `.weft` files** from the file manager (`FR-056`). |
| `df62f26` | **Packages** for Windows, macOS and Linux, the licences of all libraries, and a format number for the workspace (`FR-055`). |
| `36fe327` | **A fix:** the review panel scrolled sideways where scrollbars take room, as on Linux. |
| `7a645c5`, `1aa20c5` | **Updates** (`FR-057`). |
| `77572db` | **The release workflow,** the scripts that build and try the packages, and the checks on macOS, Linux and the libraries. |
| `0a22e4f` | **A fix:** fast typing could double or lose letters (`FR-044`). |
| `99e1d57` | **A fix:** Weft says so when its window cannot be opened. |

**Decided while building.**

- *Weft never takes `.weft` files from another program.* Tauri's own setting does on Windows, so the installer has its own lines for it.
- *A document that is here already is opened, not merged.* A backup merged into its own document would bring back deleted text.
- *The signature holds the version.* Otherwise whoever controls the release page could offer an old Weft with a known fault as a new one.
- *The key is only in the job that signs.* Building runs the code of several hundred libraries, so the jobs that build have neither the key nor the right to write.
- *A release starts as a draft.* A person publishes it, after trying it.

**Faults found by trying it, not by a test.**

- **Fast typing could double and lose letters,** and take out a collaborator's words. After a save the queue forgot what it had sent, while the editor went on from the older text until the next redraw; a key pressed in between was merged against that. On a fast PC the gap is a few milliseconds. It showed when a script typed into the app on Linux: `typed` had become `ttytyptypetyped`. In the code since live editing (`7669ccf`), so also in `55b2468`. `TEST-080` presses keys in every such gap. In the app itself, before and after the fix, the same sentence was typed at 7 to 9 speeds: before, some speeds went wrong on Linux and on Windows (up to 35 ms between keys on Linux); after, every one was exact, in two rounds on Linux and four on Windows.
- When the window could not be made, Weft just did not appear, because Tauri panics there. Found by starting a copy whose WebView2 was still held by an earlier one.
- Weft on Linux installed an update and then stayed open, still the old version: closing the documents is not allowed on the threads that commands run on. Found by updating an AppImage (`1aa20c5`).
- After an update Weft opened the file of its first start again and said that it was here already.
- The box "Delete the application data" of Tauri's uninstaller means every document. It says so now and asks once more.
- Debian's packages did not ask for `ca-certificates`, without which Weft cannot reach GitHub.
- Debian 12 cannot install one tool for a second processor, which the 32-bit builds need in name only.

**What was tried (`2026-12-25`).**

| | Built | Installed, opened a document, removed | Updated itself |
|---|---|---|---|
| Windows x64 | yes | yes, on Windows 11 | yes |
| Windows x86 | yes | yes, on 64-bit Windows 11 | no |
| Windows ARM64 | yes, on GitHub | yes, on GitHub: Windows 11 | no |
| macOS, both processors | yes, on GitHub | yes, on GitHub: Apple silicon and Intel, also from Finder | no |
| Linux x64 | yes | yes: Debian 12, Ubuntu 24.04, Fedora | yes, the AppImage |
| Linux x86 | yes | yes: Debian 12 | leads to the download page |
| Linux ARMv7, RISC-V | yes | installed with all it needs, not started: this computer only imitates them | leads to the download page |
| Linux ARM64 | yes, on GitHub | yes, on GitHub: Ubuntu 24.04, Fedora | no |

What says *no* is built and tried by `release.yml` on GitHub's own Macs and ARM computers, from the first pull request on (PR #16, `2026-12-26`). The Linux tests were in containers with a virtual screen, not on a desktop. A real installed Weft was offered, in turn: no release, a broken answer, no file for this computer, the same version, an older one, a missing file, one that broke off, a changed one, one with another key, one signed without a version, and one that said to be a newer version than its signature. It refused all of them and went on.

**Gates (`2026-12-25`, `Confirmed`):** `cargo fmt` and `cargo clippy --workspace --all-targets -D warnings` clean; 256 Rust tests and 259 interface tests pass; type check and build of the interface pass; `weft-core` has no Tauri, network or async library; the licence list is current; `actionlint` and `pnpm audit` find nothing. Both fixes at the end were tried on Windows x64, and the typing fix also on Linux x64. The packages of the other processors were built before them.

**The first runs on GitHub (`2026-12-26`)** built every package, tried all but those of macOS with success, and found five things that Windows on one computer could not show:

- **Weft did not start on macOS:** it said that a window `main` already exists. `99e1d57` has Weft open its window itself, but `tauri.macos.conf.json` replaces the whole list of windows, and there Tauri still opened it too. The same settings in a Windows build give the same error, and none after the fix. Weft now also leaves a window alone that Tauri has opened, and `TEST-081` compares the files. With `1c1f305` every package passes on both kinds of Mac, the one for both processors included.
- A bare `file:` address is the topmost folder on Linux and macOS, and Weft tried to open it (`d1978c2`).
- PowerShell keeps a `--` for itself, so the Windows builds were refused an argument. It is quoted now.
- `cargo-about` installs nothing without its feature `cli`, and calls that a success.
- The 32-bit test has no network on GitHub's newest Ubuntu: its Docker 29.4.2 blocks the call that 32-bit programs make for it (`actions/runner-images#14790`). It runs on Ubuntu 24.04 until that is fixed. The script also went on without a list of packages and called them broken; it stops there now and says why. The same package passes on this computer.

**Baseline:** unchanged, `55b2468`.

### 8.18 The First Release and the Repository (`2026-12-26`)

At the user's request: a release for every stable version from now on, a README for people who might use Weft, and rules for the repository. The app is unchanged.

- `README.md` says what Weft is, with pictures of the app taken with `samples/campus-hackathon-plan.weft`, and where to get it. How to use Weft moved to [[Using-Weft]], how to build and check it to `CONTRIBUTING.md`. The course and the stages are in this vault only.
- What GitHub enforces is in [[Releasing]] §5.
- **Released without the full two-computer check of live editing,** which [[Production-Readiness]] §4 asked for before a release: the user decided to release (`2026-12-26`). The README says that live editing is new, and the check stays open (§9).

### 8.19 Tables in Section Text (`2026-12-27`)

A teammate added tables on their fork (PR #18, `ac68984`, `d6ae814`). At the user's request the work was checked, corrected and improved on the same pull request. [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §8 says how it works now.

**What the check found:**

| Found | Now |
|---|---|
| A table inserted in a nested list was stored in a form the editor cannot open: the section failed when it was opened again. | A table goes after the whole list, and `weft-core` refuses one in a list, a quote or another table. |
| Two tables next to each other became one. A table pasted into a cell was taken apart. | Each table says where it starts. A cell cannot take a table. |
| When two people added a row and a column at once, the rows had different lengths, and the editor and the stored text no longer agreed on positions. | Short rows are shown with empty cells, which are stored only once used. |
| Pasted tables with merged cells put values under the wrong column. | Merged cells are split. |
| A table at the end of a section left no place to write after it. | A new table there gets a line after it, and the caret can stand before, after and between tables. |
| The toolbar grew five buttons in a table, two pairs of them with the same picture. | One button with a menu, which a right-click shows too. |
| The list of libraries did not have the new package. | It does. |

**Checked:**

- `table_tests.rs` and `tables.test.tsx` are new; `convergence_proptest.rs` changes tables at random on several copies, and every copy must end with the same table and be able to write it back. It found one more fault: a change from outside could go into the wrong one of two neighbouring tables.
- Gates pass: `267` Rust tests, `279` Vitest tests, lints, formatting, types, build and the list of libraries.
- A document with a table was opened and edited with the code of `v0.4.0` and read back. An edit in another section leaves the table whole; an edit in its section turns the cells into lines, with every word kept ([[Known-Limitations]] §17).
- In the real app window on Windows, in a test copy: insert, type, delete a row through the menu, undo, leave the section and come back, in both themes.
- Not tried: tables in a live session between two computers, and on macOS and Linux beyond the automated tests.

**Baseline:** unchanged, `55b2468`.

### 8.20 Graphite App Icon (`2026-12-27`)

The user liked the mark but found its teal tile too rounded and shiny, and asked whether the icon should have a background at all and whether it can follow light and dark mode. Four options were drawn on light and dark taskbars and docks; the user chose graphite.

- **Why it has a background:** macOS 26 puts an icon without one into a grey box, and on Windows and Linux one file has to show on light and on dark, which leaves only dull colours for a bare mark.
- **Light and dark mode:** macOS 26 draws the icon itself from `Weft.icon`, which Tauri has Apple's `actool` compile. Windows has icons for each theme only in packages of the kind its store uses, and no common standard for it was found on Linux. Changing the icon of the open window alone was left out, because it would no longer match the one in Start and on the taskbar.
- **Checked:** every size was looked at on light and on dark. On GitHub's Mac (macOS 26, Xcode 26.6) `actool` compiled the icon without a warning, and Icon Composer's own tool drew the light, dark, tinted and clear looks. `test-macos-app.sh` now checks that an installed Weft has them. On Windows the built program and its installer carry the new icon.
- **Not checked:** the icon in the dock of a Mac that a person uses.

**Also fixed: letters that vanished for a moment.** `TEST-080` failed now and then on a busy computer, in `0.4.0` as well. While someone types in a live document, each save makes a refresh that is under way out of date. After three of those, `useLiveSync.ts` showed an old one and stopped, so the last letters were gone from the screen until the refresh 0.7 seconds after the last save. They were in the document all the time. Now it never stops at an old one. A test that brings the moment about failed before the change and passes after it. The random test for tables opens one editor instead of 300, because it ran out of time on a busy computer.

**Baseline:** unchanged, `55b2468`.

### 8.21 Security Update and Co-authors (`2026-12-30`)

**`zbus` (`411bce1`).** The weekly check found `RUSTSEC-2026-0724`: `zbus` before `5.19.1` stops reading from D-Bus at a message with a header field it does not know. Another program on the same Linux computer could so cut Weft off from the desktop, where it opens links and notices that it is already running. Documents were not at risk, and Windows and macOS do not have the library. `5.19.2` fits what the Tauri plugins ask for, so `cargo audit` needs no exception.

**Two tests that failed now and then (`852189d`).** Weft was right in both.

- `a_malformed_sync_message_changes_nothing` delivered one good message after a refused one and expected the edit. Automerge chooses what to send with a Bloom filter, which about once in a hundred takes a change for one the other side has; the next messages bring it. The test now goes on with the exchange. Before, it failed in 14 of 1,200 runs; after, it passed 1,400, and in 14 of them the edit had been left out at first.
- `a_join_fetches_the_document_and_edits_flow_both_ways_into_the_digest` expected the report of a join at once. It is sent just after `join` is let go, so the test now waits for it.

**Co-authors.** The planning, the design and the rules of Weft are the work of the whole group. At the user's request, 50 commits on `main` now name the teammates who took part as co-authors. Files, authors and dates are as before, but the commits have new ids. The ids in these notes up to `fc30bdd` are the earlier ones; the tags `v0.4.0` to `v0.6.0` keep them.

**Baseline:** unchanged, `55b2468`.

---

## 9. Pending Work Beyond Stage 6d (Stage 7)

- **Reproducibility anchor:** every Stage 7 artefact must record that it was produced from the frozen Stage 6 code baseline `55b2468` (§8.7, the visible Join button; it replaced Stage 6f live collaboration's `7669ccf` (§8.6), which replaced Stage 6e rich section text's `eea6e52` (§8.5), which replaced the review digest list, checkpoint confirmation and pinned documents' `7a6ef26` (§8.4), which replaced the truncation tooltip fixes' `e5eb6a0`, which replaced the UX polish pass's `dc63a67`, which replaced Stage 6d's `86b547b`, which replaced `d65bdc2`); a code change after the freeze requires a new recorded baseline.

- **Live collaboration (Stage 6f, §8.6):** built before Stage 7 by user decision (`2026-12-21`) and committed as `7669ccf`, followed by the visible Join button `55b2468` (§8.7), the frozen baseline. The user's first test with another person led to the fixes in §8.8, the crash hazard found then is fixed in §8.9, and the same fault after a delete in §8.10; all three need a new recorded baseline. The manual two-computer check is still to be run in full.

- **Interface overhaul and split view (§8.11 to §8.14):** merged into `main` (PR #13, `7532129`). The desktop window is still to be checked, on Windows and on macOS, and it needs a new recorded baseline.

- **Clashing edits (§8.15):** on `clashing-edits`, for the user to try and merge. It needs a new recorded baseline, which should be taken once for everything since `55b2468`.

- **Document rename & delete:** moved ahead of Stage 7 by user decision (`2026-12-17`) and built as Stage 6d (§7), which re-recorded the frozen Stage 6 code baseline as `86b547b`. Stage 7 starts only after the user says everything is polished.

- **UX polish:** done before Stage 7 at the user's request on `ux-polish` (§8), frontend and window configuration only; it re-recorded the frozen Stage 6 code baseline as `dc63a67`. The user merged it into `main` (PR #6, `44e72f3`). Three tooltip bugs the user reported afterwards were fixed on `fix/truncation-tooltip` (§8.3), re-recording the baseline as `e5eb6a0`; the user merged it (PR #7, `7644fbe`). The review digest list, an animated checkpoint confirmation and pinned documents followed on `review-and-pins` (§8.4), re-recording the baseline as `7a6ef26`.

- **Stage 7 Empirical & Usability Campaign (`WBS-6.1`–`WBS-6.5`, `WBS-7.1`–`WBS-7.2`, `M7b`–`M7c`):**
  - Full `--release` `criterion 0.8.2` sweeps (`50/500/2000` × `100/1000/10000`), full `--release` Track C `probe` matrix, and `--release` Track B `lan_probe` loopback + physical two-host LAN matrix (`NFR-009`).
  - `PROPTEST_CASES >= 1000` frozen-baseline correctness run (`WBS-6.1`).
  - Cross-OS native Tauri builds & heterogeneous LAN interoperability verification across Windows, macOS, and Linux (`TEST-041`, `NFR-009`).
  - Ethics-gated (`OQ-05`) 8–12 volunteer within-subjects usability study (`Review` vs. `SilentMerge`, [[Usability-Study-Plan]]) and BIT304 final report synthesis.
  - [[Evaluation-Results]] explicitly stays `Pending Stage 7 Execution` until Stage 7 runs.
