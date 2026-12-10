---
title: Stage 6 Implementation Development Log
status: Active
created: 2026-12-10
updated: 2026-12-10
tags:
  - weft
  - stage-6
  - stage-6a
  - stage-6b
  - implementation
  - development-log
related:
  - "[[00-Home]]"
  - "[[Change-Log]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Known-Limitations]]"
  - "[[2026-12-10-stage-6a-weft-core-and-eval]]"
  - "[[2026-12-10-stage-6b-weft-sync]]"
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
  - "[[Test-Strategy]]"
  - "[[Correctness-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Evaluation-Results]]"
  - "[[Milestones-and-Roadmap]]"
---

# Stage 6 Implementation Development Log

> **Status:** `Active` (**Stage 6a `weft-core` / `weft-eval` & Stage 6b `weft-sync` Complete** on branches `stage-6a-weft-core-and-eval` [merged `d3fcd1f`] and `stage-6b-weft-sync`; Stage 6c `apps/desktop` and the full `--release` Stage 7 empirical evaluation campaign in [[Evaluation-Results]] remain `Pending Stage 7 Execution`.)

This note records the concrete implementation deliverables, architectural alignments, and observed verification gate outputs for Stage 6a ([[2026-12-10-stage-6a-weft-core-and-eval]]) and Stage 6b ([[2026-12-10-stage-6b-weft-sync]]).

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

## 5. Pending Work Beyond Stage 6b

- **Stage 6c (`WBS-5.5`, Plan 5):** `apps/desktop` Tauri `2.13.0` + React/TypeScript/Vite frontend (`pnpm-lock.yaml` freeze for `OQ-06`) designed with `impeccable`.
- **Stage 7 Empirical & Usability Campaign (`WBS-6.1`–`WBS-6.5`, `M7b`):** Full `--release` `criterion` sweeps (`50/500/2000` x `100/1000/10000`), full `probe --release` matrix, `--release` Track B `lan_probe` loopback + physical two-host LAN matrix (`NFR-009`), `PROPTEST_CASES >= 1000`, cross-OS verification, and `OQ-05`-gated volunteer study. [[Evaluation-Results]] explicitly stays `Pending Stage 7 Execution` until Stage 7 executes.
