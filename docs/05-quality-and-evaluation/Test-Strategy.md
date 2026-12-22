---
title: Test Strategy
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-5
  - quality
  - test-strategy
  - verification
  - traceability
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Definition-of-Done]]"
  - "[[Risk-Register]]"
  - "[[Correctness-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Usability-Study-Plan]]"
  - "[[Evaluation-Results]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Test Strategy

> **Status:** `Proposed` (Defines Weft's five-tier verification pyramid, workspace quality gates, and exhaustive `TEST-001`..`TEST-066` traceability matrix covering 100% of `FR-001`..`FR-046`, `NFR-001`..`NFR-015`, and `AC-001`..`AC-064` ahead of Stage 6 implementation `WBS-5.1`–`WBS-5.8` and Stage 7 execution `WBS-6.1`–`WBS-6.5`.)

Weft's test architecture leverages the strict core/UI separation established in [[Architecture-Overview]] and [[Component-Design]]: all domain, CRDT, projection, diff, attribution, and local-store logic is verifiable headlessly in `crates/weft-core` and `crates/weft-eval` without instantiating Tauri, while network framing (`crates/weft-sync`), desktop IPC (`apps/desktop`), and human evaluation (`OQ-05`) occupy isolated outer verification tiers.

---

## 1. Five-Tier Verification Pyramid

```mermaid
flowchart TB
  L5["Tier 5: Ethics-Gated Usability Study (Usability-Study-Plan, WBS-6.5, OQ-05)"]
  L4["Tier 4: Desktop IPC, Boundary Audits, and Cross-OS LAN Smoke (apps/desktop, NFR-008/009/010)"]
  L3["Tier 3: Headless Evaluation Suites (weft-eval: proptest, criterion, Diff F1 Oracle)"]
  L2["Tier 2: Persistence Fault-Injection and LAN Transport Integration (FsLocalStore, weft-sync)"]
  L1["Tier 1: Pure Core Unit and Edge-Case Tests (weft-core: WeftDocument, project_tree, compute_digest)"]

  L1 --> L2
  L2 --> L3
  L3 --> L4
  L4 --> L5
```

*Figure 1: Weft five-tier verification pyramid mapping fast deterministic core unit tests at the base up through fault-injection, headless `weft-eval` suites, cross-platform desktop smoke checks, and ethics-gated usability trials.*

| Verification Tier | Primary Crate / Target | Execution Mode | Scope & Confidence Provided |
|---|---|---|---|
| **Tier 1: Core Unit & Edge-Case** | `crates/weft-core` | Automated `cargo test -p weft-core` | Tests `WeftDocument` mutations (`add`, `edit`, `rename`, `delete`, `move`, `reorder`), fractional `order_key` generation, 3-phase `project_tree` cycle/rescue rules, `compute_digest` facets, `last_seen_heads` isolation, `.weft` v1 encode/decode, and `LocalProfile` validation in milliseconds. |
| **Tier 2: Fault-Injection & Transport Integration** | `crates/weft-core`, `crates/weft-sync`, `FsLocalStore` | Automated `cargo test -p weft-sync` & `weft-core` fault harnesses | Verifies atomic temp-file + `sync_all` + handle-close + rename under simulated disk/permission errors, Windows NTFS transient lock handling, stale `*.tmp.*` startup cleanup, loopback WebSocket `CatalogRequest`/`SyncTurnIdle`/`SyncEnd` exchanges, mid-stream socket drops, unreachable peer timeouts, and `MdnsDiscovery` toggles. |
| **Tier 3: Headless Empirical Suites** | `crates/weft-eval` (`ACT-5`) | Automated `cargo test -p weft-eval` & `cargo bench -p weft-eval` | Runs randomized multi-replica `proptest` state machines ([[Correctness-Evaluation]]), 3x3 graduated `criterion 0.8.2` performance sweeps + RSS/disk probes ([[Performance-Evaluation]]), and ground-truth multi-label precision/recall/F1 diff scoring ([[Diff-Accuracy-Evaluation]]). |
| **Tier 4: Boundary Audits, Desktop IPC & Cross-OS Smoke** | `apps/desktop`, Cargo/pnpm workspace | Automated CI gates + Windows/macOS/Linux test checklist | Enforces `cargo fmt`, `cargo clippy -- -D warnings`, `cargo tree -p weft-core` zero-Tauri/zero-transport audit (`AC-040`), redacted log inspection (`AC-042`), `pnpm` typecheck/build, Tauri IPC tree/digest/study-mode smoke tests, and multi-OS manual `IP:port` LAN sync verification (`NFR-009`). |
| **Tier 5: Human-Subject Usability Study** | `apps/desktop` (`Review` vs. `SilentMerge`) | Manual counterbalanced trials (strictly gated on `OQ-05`) | Evaluates task completion time, `what`/`where`/`who`/`why` identification accuracy, SUS, and qualitative debrief across 8–12 consented volunteers ([[Usability-Study-Plan]]). |

---

## 2. Workspace Quality Gates & Non-Fabrication Rules (`Definition-of-Done`)

Every Stage 6 pull request / task commit and Stage 7 release freeze enforces the mandatory gates from [[Definition-of-Done]]:

1. **Pre-Stage 6 Spike Regression Baseline:** `cargo test --manifest-path spikes/move-tree-spike/Cargo.toml` continues passing while `crates/weft-core` replaces the throwaway spike in Plan 3 (`WBS-5.1`).
2. **Rust Formatting & Strict Lints:** `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` must exit `0` with zero warnings.
3. **Core Dependency Isolation (`NFR-008`, `AC-040`):** `cargo tree -p weft-core` and `cargo tree -p weft-eval` must contain zero `tauri`, `wry`, `tao`, or webview crates, and `cargo tree -p weft-core` must contain zero `tokio`, `tokio-tungstenite`, or `mdns-sd` crates.
4. **Frontend Typecheck & Build:** `pnpm --dir apps/desktop typecheck` and `pnpm --dir apps/desktop build` must exit `0`.
5. **No Arbitrary Numeric Pass Thresholds (`NFR-005`):** Performance benchmarks record empirical distributions across `50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes without inventing arbitrary millisecond gates ahead of measurement. All observed results remain `Pending Stage 7 Execution` in [[Evaluation-Results]] until executed against the frozen Stage 6 build.

---

## 3. Master Verification & Test Traceability Matrix (`TEST-001`..`TEST-066`)

`TEST-001`..`TEST-032` map 1:1 to `FR-001`..`FR-032` (`AC-001`..`AC-032`), `TEST-033`..`TEST-044` map 1:1 to `NFR-001`..`NFR-012` (`AC-033`..`AC-044`), and `TEST-045`..`TEST-048` bind cross-cutting Stage 3 ADR edge cases (`H_A || H_C` multi-peer DAGs, `ServiceSyncSession` lock-free concurrency, `SyncTurnIdle` mutual-quiescence wire protocol, and equal-key/`Author` corner cases). `TEST-049`..`TEST-053` (Stage 6d) verify `FR-033` and `FR-034` (`AC-045`..`AC-047`). `TEST-054`..`TEST-059` (Stage 6e) verify the amended `FR-006` (`AC-006`), `FR-035` and `FR-036` (`AC-048`..`AC-051`). `TEST-060`..`TEST-066` (Stage 6f) verify `FR-037`..`FR-046` and `NFR-013`..`NFR-015` (`AC-052`..`AC-064`); the cross-network behaviour of `AC-052` and the Stage 7 measurements of `AC-063`/`AC-064` are outside the automated suites (§5).

| Test ID | Test Suite / Target Path | Tier & Method | Mapped Reqs & ACs | WBS / Milestone | Observable Oracle / Pass Condition |
|---|---|---|---|---|---|
| **TEST-001** | `weft_core::tests::doc_lifecycle::create_local_doc` + UI smoke | Unit + Desktop Smoke | `FR-001`, `AC-001` | `WBS-5.1`, `WBS-5.5` (`M5`, `M7a`) | Creating `"Architecture Notes"` assigns unique `DocumentId`, initializes Automerge root (`title`, `nodes`, `actors`, `checkpoints`), sets `last_seen_heads = current_heads`, and renders empty root tree. |
| **TEST-002** | `weft_core::tests::doc_lifecycle::open_and_reload_persisted_doc` | Integration + Desktop Smoke | `FR-002`, `AC-002` | `WBS-5.1`, `WBS-5.5` (`M5`, `M7a`) | Reopening persisted `DocumentId` loads `doc.automerge`, restores external `last_seen_heads` with zero network I/O, materializes live `ProjectedTree`, and reports accurate `ReviewState`. |
| **TEST-003** | `weft_core::tests::projection::live_tree_and_tombstone_hiding` + UI check | Unit + Desktop Smoke | `FR-003`, `AC-003` | `WBS-5.1`, `WBS-5.5` (`M5`, `M7a`) | `project_tree` renders only non-tombstoned nodes in `(order_key, NodeId)` sibling order, hides tombstoned subtrees, and UI expands/collapses and displays selected `title`, `body`, and ancestor path. |
| **TEST-004** | `weft_core::tests::workspace::multi_doc_isolation` | Integration | `FR-004`, `AC-004` | `WBS-5.1`, `WBS-5.3` (`M5`, `M6`) | Mutating, syncing, and marking reviewed on `DocA` leaves `DocB`'s `doc.automerge`, `sync_states`, `last_seen.json`, and `ProjectedTree` byte-for-byte unchanged. |
| **TEST-005** | `weft_core::tests::mutations::add_root_and_child_nodes` | Unit | `FR-005`, `AC-005` | `WBS-5.1` (`M5`) | Adding `R1` at root (`None`) and `C1` under `ParentA` allocates distinct UUID `NodeId`s, initializes Automerge `Text` `body`, `deleted = false`, valid base-62 `order_key`, and live parent pointers. |
| **TEST-006** | `weft_core::tests::mutations::edit_node_body_automerge_text` | Unit | `FR-006`, `AC-006` | `WBS-5.1` (`M5`) | Inserting, replacing, and deleting characters updates `NodeRecord.body` (`ObjType::Text`) with `\n` normalization while preserving `NodeId`, `title`, `parent_id`, and `order_key`. |
| **TEST-007** | `weft_core::tests::mutations::rename_node_preserves_subtree` | Unit | `FR-007`, `AC-007` | `WBS-5.1` (`M5`) | Renaming `N1` updates `title` to `"Specification"` while keeping `N1.id`, `body`, `parent_id`, and child nodes unchanged (`InvalidOperation`/`NodeTombstoned` guards intact). |
| **TEST-008** | `weft_core::tests::mutations::delete_subtree_tombstone_preservation` | Unit | `FR-008`, `AC-008` | `WBS-5.1` (`M5`) | Deleting `P` sets `deleted = true` across `P` and live descendants `C`, `G` in one transaction, omits them from live tree, and preserves `TombstoneRecord` (`title`, `body`, `last_parent_id`). |
| **TEST-009** | `weft_core::tests::mutations::move_node_and_reject_local_cycle` | Unit | `FR-009`, `AC-009` | `WBS-5.1` (`M5`) | Moving `A` (with child `A1`) under `B` preserves `NodeId`/`title`/`body` and subtree; moving `A` under `A` or `A1` returns `WeftError::InvalidMoveCycle` with unchanged CRDT `heads`. |
| **TEST-010** | `weft_core::tests::fractional_order::reorder_single_node_mutation` | Unit | `FR-010`, `AC-010` | `WBS-5.1` (`M5`) | Moving `S3` between `S1` and `S2` generates valid base-62 non-`'0'`-terminated `order_key` (`S1 < S3 < S2`) and mutates only `S3.order_key` when `S1.order_key < S2.order_key`. |
| **TEST-011** | `weft_core::tests::autocommit::debounced_flush_and_checkpoint_boundary` | Integration | `FR-011`, `AC-011` | `WBS-5.1`, `WBS-5.5` (`M5`, `M7a`) | Mutations commit automatically on debounce expiration (or before sync/checkpoint/export) advancing `current_heads` with local `ActorId` and `Change::message() == None` (`ADR-0004`). |
| **TEST-012** | `weft_core::tests::persistence::offline_local_store_excludes_last_seen_from_crdt` | Integration | `FR-012`, `AC-012` | `WBS-5.1` (`M5`) | With network disabled, saving doc, `LocalProfile`, `sync::State`, and `last_seen_heads` succeeds with zero sockets; raw `AutoCommit` root keys confirm zero `last_seen` or `LocalUserId` keys in CRDT. |
| **TEST-013** | `weft_sync::tests::errors::unreachable_peer_non_blocking_timeout` + UI check | Integration + Desktop Smoke | `FR-013`, `AC-013` | `WBS-5.3`, `WBS-5.5` (`M6`, `M7a`) | Connecting to closed or blackhole port times out promptly returning `WeftError::PeerUnreachable` without blocking concurrent `WeftService` local edits or freezing UI. |
| **TEST-014** | `weft_core::tests::persistence_faults::atomic_rollback_and_restart_reload` | Fault Injection | `FR-014`, `AC-014` | `WBS-5.1` (`M5`) | Injecting write/permission faults during temp write or rename returns `WeftError::PersistenceError`, leaves prior valid `doc.automerge`/`last_seen.json` intact, sweeps stale `*.tmp.*`, and reloads cleanly. |
| **TEST-015** | `weft_core::tests::identity::profile_actors_upsert_and_blank_guard` | Unit | `FR-015`, `AC-015` | `WBS-5.1`, `WBS-5.4` (`M5`) | Configuring `"Alice"` persists `LocalProfile` (`LocalUserId` + `ActorId`), rejects blank names, enforces `MissingLocalProfile`, and upserts `root.actors` upon create/edit without polluting read-only opens. |
| **TEST-016** | `weft_sync::tests::lan_sync::manual_ip_port_connect_and_pair` | Integration | `FR-016`, `AC-016` | `WBS-5.3` (`M6`) | `LanSyncServer::bind` exposes active port; `LanSyncClient` connects to manual `IP:port` with mDNS disabled and completes WebSocket handshake over loopback/LAN. |
| **TEST-017** | `weft_sync::tests::mdns::mdns_toggle_on_off_and_manual_fallback` + `review_and_sync.test.tsx` (LAN peer list) | Integration + LAN Smoke + Vitest | `FR-017`, `AC-017` | `WBS-5.3` (`M6`) | `MdnsDiscovery::new_enabled` advertises `_weft._tcp.local.` and discovers peers when multicast is allowed; `new_disabled` / blocked multicast returns empty list without impacting manual `IP:port`. The open LAN Sync window drops a peer that leaves and lists one that returns without a click, and says when a document is no longer shared (`FR-018`). |
| **TEST-018** | `weft_sync::tests::catalog::shared_catalog_excludes_private_docs_and_pulls` | Integration | `FR-018`, `AC-018` | `WBS-5.3` (`M6`) | `CatalogRequest` returns `SharedDocSummary` strictly for docs marked `set_doc_shared(true)` omitting `DocPrivate`; pulling `DocShared` initializes local replica; `SyncStart` rejects unshared docs. |
| **TEST-019** | `weft_sync::tests::lan_sync::on_demand_bidirectional_convergence` | Integration | `FR-019`, `AC-019` | `WBS-5.3` (`M6`) | Diverged Peer A and Peer B run `WeftService::sync_with_peer`, exchange `sync::State` frames to mutual quiescence (`SyncEnd`), and converge to identical `current_heads` without pre-merge gates. |
| **TEST-020** | `weft_sync::tests::faults::interrupted_transfer_persist_and_resume` | Fault Injection | `FR-020`, `AC-020` | `WBS-5.3` (`M6`) | Dropping socket after partial binary rounds flushes received changes + `sync::State`, returns `WeftError::TransportInterrupted`, and subsequent reconnect converges to identical `current_heads` with zero lost/duplicate nodes. |
| **TEST-021** | `weft_eval::tests::convergence::concurrent_text_and_title_order_invariant` | Unit + Property-Based | `FR-021`, `AC-021` | `WBS-5.2` (`M5`) | Concurrent overlapping `edit_node_body` and `rename_node` updates converge to identical `body` and `title` across both `A -> B` and `B -> A` sync orders. |
| **TEST-022** | `weft_eval::tests::projection::concurrent_move_cycle_deterministic_break` | Unit + Property-Based | `FR-022`, `AC-022` | `WBS-5.1`, `WBS-5.2` (`M5`) | Concurrent `X -> Y` and `Y -> X` (and 3-node cycles) converge to identical cycle-free `ProjectedTree`, preserve both nodes, set `cycle_broken = true`, and emit `CycleResolved`. |
| **TEST-023** | `weft_eval::tests::projection::concurrent_delete_parent_rescues_new_and_moved_child` | Unit + Property-Based | `FR-023`, `AC-023` | `WBS-5.1`, `WBS-5.2` (`M5`) | Deleting `P` concurrently with adding `C_new` or moving `M` under `P` hides `P` + pre-existing subtree, rescues `C_new`/`M` to nearest live ancestor or root, and emits `Rescued` + `is_compound_or_conflict = true`. |
| **TEST-024** | `weft_core::tests::review_state::first_join_init_and_external_last_seen` | Unit + Integration | `FR-024`, `AC-024` | `WBS-5.4` (`M5`, `M6`) | Peer B pulling 20-node `Doc1` sets `last_seen_heads = current_heads` (`ReviewState::Synced`, 0 false unread adds) while history stays readable via `project_tree(Some(h))` and Peer A's checkpoint stays isolated. |
| **TEST-025** | `weft_core::tests::digest::solo_local_edit_exclusion_vs_multi_author` | Unit | `FR-025`, `AC-025` | `WBS-5.4` (`M5`) | Solo local edits on `N1` increment `solo_local_nodes_excluded` and omit `N1` from `DiffDigest.entries`, whereas concurrent local + remote edits on `N2` retain `N2` with all authors and conflict flag. |
| **TEST-026** | `weft_core::tests::rationale::checkpoint_roundtrip_and_optional_skip` | Unit + Integration | `FR-026`, `AC-026` | `WBS-5.1`, `WBS-5.4` (`M5`) | `"Checkpoint / Add rationale note"` validates non-empty trimmed text (`EmptyRationaleNote` if blank), replicates via `sync::State`, attaches to touched nodes in `(start..end] ∩ Δ`, and never blocks when omitted. |
| **TEST-027** | `weft_core::tests::digest::hybrid_classification_and_move_paths` | Unit | `FR-027`, `AC-027` | `WBS-5.4` (`M5`) | `compute_digest` classifies `Add`, `Delete`, `Rename` (`old_title`/`new_title`), `Edit` (`before_excerpt`/`after_excerpt`), and `Move` (`old_path`/`new_path` titles) without misclassifying moves as `Delete + Add`. |
| **TEST-028** | `weft_core::tests::attribution::unknown_duplicate_missing_note_and_compound` | Unit | `FR-028`, `AC-028` | `WBS-5.4` (`M5`) | Verifies `"Unknown actor (<short-id>)"` on unmapped `ActorId`, `"Sam (<short-id>)"` collision disambiguation, `"No rationale note provided"` fallback, and all facets/authors + `is_compound_or_conflict = true` on compound nodes. |
| **TEST-029** | `apps/desktop` IPC/UI + `weft_core::tests::digest::tombstone_context_lookup` | Unit + Desktop Smoke | `FR-029`, `AC-029` | `WBS-5.4`, `WBS-5.5` (`M7a`) | Selecting live `DiffEntry` expands ancestors and focuses tree node; selecting tombstoned `DiffEntry` renders preserved `TombstoneRecord` (`title`, `body`, prior parent path, contributors, rationale). |
| **TEST-030** | `weft_core::tests::review_state::snapshot_locked_mark_reviewed` | Unit | `FR-030`, `AC-030` | `WBS-5.4` (`M5`) | Digest frozen at `H1` while sync advances `current_heads` to `H2`; calling `mark_reviewed(doc_id, H1)` advances `last_seen_heads` strictly to `H1` so `(H1..H2]` appears in next digest. |
| **TEST-031** | `weft_core::tests::archive::weft_roundtrip` + UI `StudyMode` toggle | Unit + Desktop Smoke | `FR-031`, `AC-031` | `WBS-5.1`, `WBS-5.5` (`M5`, `M7a`) | `.weft` export strips `last_seen_heads` by default (`include_local_last_seen = false`), restores it on personal backup (`true`), validates schema v1, guards `DocumentAlreadyExists`, and `StudyMode::SilentMerge` hides `ReviewDigestPanel` over identical sync/edit stack. |
| **TEST-032** | `weft_eval` CLI & workspace headless execution (`cargo test/bench -p weft-eval`) | Integration + Oracle | `FR-032`, `AC-032` | `WBS-5.2`, `WBS-6.1`–`6.3` (`M5`, `M7b`) | All `proptest`, `criterion`, and diff-F1 suites compile and run headlessly against `weft-core` without Tauri, emitting structured metrics and convergence assertions. |
| **TEST-033** | `weft_eval::proptest_suite::multi_replica_arbitrary_sync_convergence` | Property-Based (`proptest`) | `NFR-001`, `AC-033` | `WBS-5.2`, `WBS-6.1` (`M5`, `M7b`) | Full campaign ([[Correctness-Evaluation]]) across 2–5 replicas with permuted/duplicate sync rounds asserts byte-identical `current_heads`, identical `ProjectedTree`, and identical `save`/`load` round-trips with zero counterexamples. |
| **TEST-034** | `weft_eval::proptest_suite::continuous_tree_structural_invariants` | Property-Based (`proptest`) | `NFR-002`, `AC-034` | `WBS-5.2`, `WBS-6.1` (`M5`, `M7b`) | Asserts acyclicity, live-parent reachability, disjoint tombstones, child-rescue invariants, and strict `(order_key, NodeId)` sort order after every mutation, partial sync, and converged snapshot. |
| **TEST-035** | `weft_core::tests::offline_sandbox::zero_network_full_lifecycle` | Integration | `NFR-003`, `AC-035` | `WBS-5.1`, `WBS-5.4` (`M5`) | Executes document creation, all 5 mutations, restart reload, `compute_digest` over prior history, and `mark_reviewed` with zero network adapters registered and zero blocking. |
| **TEST-036** | `weft_core` + `weft_sync` crash-flush & socket-drop resilience suite | Fault Injection | `NFR-004`, `AC-036` | `WBS-5.1`, `WBS-5.3` (`M5`, `M6`) | Simulates crashes between Stage 1 (`doc.automerge`), Stage 2 (`sync_state`), and Stage 3 (`last_seen.json`), verifying zero torn checkpoints, zero skipped unread updates, and full post-reconnect convergence. |
| **TEST-037** | `weft_eval::benches::graduated_scale_matrix` + RSS/disk probe | Benchmark (`criterion`) | `NFR-005`, `AC-037` | `WBS-5.2`, `WBS-6.2` (`M5`, `M7b`) | Executes all 9 workload points (`50/500/2,000` nodes × `100/1,000/10,000` changes) per [[Performance-Evaluation]], logging local CPU, loopback/LAN wall time, peak RSS, and `.automerge`/`.weft` byte sizes. |
| **TEST-038** | `weft_eval::diff_accuracy::ground_truth_corpus_f1_oracle` | Oracle (`weft-eval`) | `NFR-006`, `AC-038` | `WBS-5.2`, `WBS-6.3` (`M5`, `M7b`) | Replays labeled corpus A–F ([[Diff-Accuracy-Evaluation]]), outputting per-class (`Add`..`CycleResolved`) and micro-averaged Precision/Recall/F1, conflict-flag F1, and raw confusion counts. |
| **TEST-039** | `weft_core::tests::attribution::adversarial_honesty_and_ui_audit` | Unit + Audit | `NFR-007`, `AC-039` | `WBS-5.4`, `WBS-7.2` (`M5`, `M7c`) | Verifies unmapped `ActorId` fallback, duplicate disambiguation, `"No rationale note provided"`, zero intent inference, and explicit unauthenticated-LAN limitation framing. |
| **TEST-040** | Workspace manifest & `cargo tree -p weft-core` / `-p weft-eval` audit | Static Audit | `NFR-008`, `AC-040` | `WBS-5.1`, `WBS-5.2` (`M5`) | Verifies zero `tauri`/`wry`/`tao`/webview crates in `weft-core` and `weft-eval`, zero Tokio/WebSocket/mDNS crates in `weft-core`, and zero domain CRDT logic in `apps/desktop`. |
| **TEST-041** | Multi-OS build & heterogeneous LAN interop matrix (`Win`/`macOS`/`Linux`) | Cross-OS Build + LAN Manual | `NFR-009`, `AC-041` | `WBS-5.5`, `WBS-6.4` (`M7a`, `M7b`) | Compiles crates & Tauri bundle across Windows, macOS, and Linux targets; executes cross-OS `IP:port` sync with `\n`-normalized text and verifies identical converged `DiffDigest`. |
| **TEST-042** | Outbound endpoint static audit & redacted tracing assertion suite | Static Audit + Unit | `NFR-010`, `AC-042` | `WBS-5.1`, `WBS-5.3`, `WBS-5.5` (`M5`–`M7a`) | Confirms zero external telemetry/cloud endpoints and captures default tracing output across edit/error/sync flows asserting absence of node `title`, `body`, diff excerpts, and rationale `note` strings. |
| **TEST-043** | `weft_eval` repeat-run fixed-seed determinism & lockfile metadata check | Integration + Audit | `NFR-011`, `AC-043` | `WBS-5.2`, `WBS-6.1`–`6.3` (`M5`, `M7b`) | Runs `weft-eval` twice with identical seed + pinned `Cargo.lock` / `pnpm-lock.yaml` (`OQ-06`), verifying bit-identical trace replay, identical failure/metric output, and full environment metadata capture. |
| **TEST-044** | Counterbalanced within-subjects usability protocol (`Review` vs. `SilentMerge`) | Human Study (`OQ-05`) | `NFR-012`, `AC-044` | `WBS-6.5` (`M7b`, gated on `OQ-05`) | After ethics approval & consent, runs 8–12 volunteers across counterbalanced parallel scenarios, recording elapsed seconds, `what`/`where`/`who`/`why` accuracy, SUS, and paired Wilcoxon comparison. |
| **TEST-045** | `weft_core::tests::digest::multi_peer_dag_concurrent_branch_and_lww_override` | Unit (`ADR-0007`) | `FR-024`, `FR-025`, `FR-028`, `AC-024`, `AC-025`, `AC-028` | `WBS-5.4` (`M5`) | Peer B joins Peer A at `H_A`, syncs offline Peer C (`H_C || H_A` with skewed timestamps and LWW-overridden title), and confirms zero false `H_A` backlog + full Peer C attribution and conflict flag. |
| **TEST-046** | `weft_core` + `weft_sync` delete-vs-preexisting-move & lock-free concurrency | Unit + Concurrency (`ADR-0003`, `Synchronization-Design`) | `FR-008`, `FR-013`, `FR-019`, `AC-008`, `AC-013`, `AC-019` | `WBS-5.1`, `WBS-5.3` (`M5`, `M6`) | Confirms pre-existing child `C_old` moved out concurrently stays tombstoned when `P` deletes subtree (`ADR-0003` boundary), and confirms local mutations execute concurrently while `ServiceSyncSession` sleeps on mock slow I/O. |
| **TEST-047** | `weft_sync::tests::protocol::sync_turn_idle_quiescence_and_corrupt_cache_recovery` | Integration + Fault (`Persistence-and-Transport`) | `FR-019`, `FR-020`, `NFR-004`, `AC-019`, `AC-020`, `AC-036` | `WBS-5.3` (`M6`) | Exercises asymmetric client-quiescent, server-quiescent, and already-synced `SyncTurnIdle -> SyncEnd` handshakes plus corrupted `sync_states/*.bin` decode recovery without data loss. |
| **TEST-048** | `weft_core::tests::edge_cases::equal_order_key_recovery_and_author_header` | Unit (`ADR-0002`, `ADR-0006`) | `FR-010`, `FR-028`, `NFR-007`, `AC-010`, `AC-039` | `WBS-5.1`, `WBS-5.4` (`M5`) | Verifies `reorder_node` minimally normalizes tied sibling `order_key` runs (`UC-009` `7a`) and external Automerge commits with raw `Change::author()` without `actors` entry render `"Unknown actor (<short-id>)"`. |
| **TEST-049** | `crates/weft-core/tests/document_lifecycle_tests.rs` (rename) | Integration | `FR-033`, `AC-045` | `WBS-5.6` (`M7a.1`) | `rename_document` trims the title, rejects blank (`InvalidOperation`, heads unchanged), commits nothing for an unchanged title, commits pending edits first, writes `root.title` in a change by the local `ActorId` present in `root.actors`, persists atomically, and `list_documents` / `shared_doc_summaries` return the new title. |
| **TEST-050** | `document_lifecycle_tests.rs` (concurrent rename) + `weft-eval` `convergence_proptest` `RenameDocument` action | Integration + Property-Based | `FR-033`, `FR-021`, `NFR-001`, `AC-045`, `AC-033` | `WBS-5.6` (`M7a.1`) | Concurrent renames on two replicas converge to the same title in both sync orders; randomized schedules with document renames keep byte-identical heads and identical titles across replicas. |
| **TEST-051** | `crates/weft-core/tests/semantic_diff_tests.rs` (document rename) + `weft-eval` diff-accuracy corpus Category G | Unit + Oracle | `FR-033`, `FR-025`, `FR-028`, `FR-030`, `NFR-006`, `AC-046`, `AC-038` | `WBS-5.6` (`M7a.1`) | `DiffDigest::document_rename` reports old/new title, contributors, conflict flag on concurrent or churned renames, rationale or `NotProvided`; own renames produce no entry; `Unreviewed` counts the entry; "Mark reviewed" clears it; Category G scenarios score at the document target. |
| **TEST-052** | `document_lifecycle_tests.rs` (delete & crash ordering) | Integration + Fault Injection | `FR-034`, `NFR-004`, `AC-047`, `AC-036` | `WBS-5.6` (`M7a.1`) | `delete_document` removes `doc.automerge`, `last_seen.json` and every `sync_states/*.bin` (`FsLocalStore` and `InMemoryStore`), unshares first (inbound refused), flushes pending edits, leaves other documents untouched; a leftover `*.deleting.*` directory is never listed and is swept on restart; a failed store delete keeps the document loadable; a later outbound sync re-downloads it as `Synced`. |
| **TEST-053** | `apps/desktop/src-tauri/tests/ipc_smoke_tests.rs` + `apps/desktop/src/__tests__/workspace.test.tsx` | Desktop Integration | `FR-033`, `FR-034`, `NFR-010`, `AC-045`, `AC-047`, `AC-042` | `WBS-5.6` (`M7a.1`) | IPC rename/delete round-trip with redacted errors; `Rename…`/`Delete…` in row right-click and `⋯` menus; `F2` and `Delete` keys; inline rename (`Enter` saves, `Escape` cancels, blank refused); dialog wording and "Export .weft first…"; deleting the open document opens the next one or the empty state; renamed title shown in the title bar and LAN Sync list. |
| **TEST-054** | `apps/desktop/src/__tests__/body_editor.test.tsx` + updated `workspace.test.tsx` / `review_and_sync.test.tsx` | Desktop Integration (Vitest + jsdom shims) | `FR-006`, `NFR-003`, `AC-006` | `WBS-5.7` (`M7a.2`) | Typing, deleting and multi-line paste in the TipTap body editor reach `edit_node_body` as the same `\n`-joined string; one editor paragraph per line, lossless for empty lines and spaces; a remote body change applied while the editor is focused keeps the caret and the undo history; find matches render as decorations and closing find selects the match; Undo/Redo/Cut/Copy/Paste/Select all in the right-click menu act on the editor. |
| **TEST-055** | `crates/weft-core/tests/rich_text_tests.rs` | Unit + Integration | `FR-035`, `NFR-001`, `NFR-010`, `AC-048`, `AC-049` | `WBS-5.7` (`M7a.2`) | Block lists round-trip through Automerge `spans()` (types, levels, nesting, marks, hard breaks); unformatted writes to a plain body produce only text operations and `body_blocks = None`; the first formatted write converts in one change by the local actor; invalid types, levels, depth, marks and link schemes are rejected with nothing written; `U+FFFC` and `\r\n` are normalized; `body` equals the plain projection; `edit_node_body` on a rich body is `InvalidOperation`; formatting survives save and reload; concurrent formatting and text edits converge in both sync orders. |
| **TEST-056** | `weft-eval` `convergence_proptest` (formatting actions) + `invariants.rs` | Property-Based | `FR-035`, `FR-021`, `NFR-001`, `AC-049`, `AC-033` | `WBS-5.7` (`M7a.2`) | Randomized schedules mixing text edits, mark toggles, block type changes and list nesting keep byte-identical heads and identical `body` and `body_blocks` across replicas in every sync order. |
| **TEST-057** | `crates/weft-core/tests/semantic_diff_tests.rs` (formatting) + `weft-eval` diff-accuracy corpus Category H (`SC-H01`..`SC-H05`) | Unit + Oracle | `FR-036`, `FR-025`, `FR-027`, `FR-028`, `NFR-006`, `AC-051`, `AC-038` | `WBS-5.7` (`M7a.2`) | Bolding, block type changes and list indents set `formatting_changed`; new formatted text and deleted formatted text do not; formatting-only entries have equal plain excerpts; own formatting is excluded; Category H scores on the unchanged five labels with a `formatting_changed` auxiliary oracle and leaves Categories A–G unchanged. |
| **TEST-058** | `apps/desktop/src/__tests__/rich_text.test.ts` + `rich_body_editor.test.tsx` + `review_and_sync.test.tsx` + `apps/desktop/src-tauri/tests/ipc_smoke_tests.rs` + `crates/weft-core/tests/rich_text_tests.rs` (shared fixtures) | Unit + Desktop Integration | `FR-035`, `FR-036`, `NFR-008`, `AC-048`, `AC-051` | `WBS-5.7` (`M7a.2`) | `richText.ts` blocks ↔ ProseMirror JSON round-trips every fixture (nested lists, quotes, headings, marks, hard breaks) and its plain projection and offsets match the shared `weft-core` fixtures; toolbar buttons and shortcuts apply and report formats (`aria-pressed`); edits reach `edit_node_body_blocks`; the review card shows "Formatting changed"; the IPC command round-trips with redacted errors. |
| **TEST-059** | `rich_text_tests.rs` (link validation) + `apps/desktop/src/__tests__/links.test.tsx` + `capabilities/default.json` inspection | Unit + Desktop Integration + Static | `FR-035`, `NFR-010`, `AC-050` | `WBS-5.7` (`M7a.2`) | Only `http`, `https` and `mailto` targets are accepted by the link field and by `weft-core`; a plain click on a link does not call the opener; Ctrl/Cmd+click calls `openUrl` with the stored target; the browser preview uses `window.open` with `noopener`; the capability scopes `opener:allow-open-url` to `http://*`, `https://*` and `mailto:*`. |
| **TEST-060** | `crates/weft-core/tests/live_and_merge_tests.rs` + `body_merge.rs` unit tests | Unit + Integration | `FR-040`, `FR-044`, `NFR-001`, `AC-055`, `AC-059` | `WBS-5.8` (`M7a.3`) | A join through the live steps receives the document and starts with nothing to review; a stale editor write keeps a collaborator's concurrent edit and returns the merged body; an up-to-date write returns nothing to apply; live commits stay in memory until `persist_live`; body cursors follow concurrent inserts; an abandoned join leaves no document. A caret on deleted trailing text resolves to the end, one from another section is ignored, carets survive random concurrent edits, and a panic while the service is locked does not stop later saves (`2026-12-22`). |
| **TEST-061** | `crates/weft-sync/tests/live_tests.rs` + `live::wire` / `live::invite` unit tests (loopback, `LiveRelay::Disabled`) | Integration (two and three live nodes) | `FR-037`, `FR-038`, `FR-040`, `FR-042`, `FR-043`, `FR-046`, `NFR-013`, `AC-052`, `AC-053`, `AC-055`, `AC-057`, `AC-058`, `AC-061`, `AC-062` | `WBS-5.8` (`M7a.3`) | A join copies the document and edits flow both ways into each other's digest without a manual sync; three peers form a mesh from one invite and converge; a wrong secret is rejected and leaves nothing; presence survives concurrent edits and checkpoint notes arrive as activity and in the digest; a reset invite locks out the old code. Repeated 30 times without a failure during development. Since `2026-12-22`: someone who stops leaves the list and reconnects with the same code; a guest goes live again with the code they were given; a replaced code is reported and the new one takes over; people still on it keep working until they are alone; joining a document that is not live says so and keeps the earlier session; stopped sessions survive a restart and go with the document. |
| **TEST-062** | `apps/desktop/src-tauri/tests/live_ipc_tests.rs` | Desktop Integration (two `AppState`s) | `FR-037`..`FR-039`, `FR-043`..`FR-046`, `NFR-014`, `AC-052`..`AC-054`, `AC-058`..`AC-061`, `AC-063` | `WBS-5.8` (`M7a.3`) | Go live, preview and join over the commands; a typed edit reaches the other side in under 600 ms on loopback, emits `doc_changed` and appears in its digest; a stale-base write merges; presence reaches the other side and a checkpoint notice with its note reaches its webview; a restart resumes the same endpoint id, port and secret so the old invite works; an inbound on-demand LAN sync emits `weft://sync-applied`. Since `2026-12-22`: stop, restart and go live again continue the session; a replaced code is reported over the commands and as `code_expired`; closing the app leaves the others' list at once; a panic does not lock the workspace. |
| **TEST-063** | `apps/desktop/src/__tests__/live.test.tsx` (identity, live store, local presence, caret offsets) | Unit (Vitest) | `FR-040`..`FR-042`, `NFR-015`, `AC-055`..`AC-057`, `AC-064` | `WBS-5.8` (`M7a.3`) | First names, initials and hues are stable; a caret is idle after 4 s; the store follows engine events, caps notices at four and stops following someone who leaves; outline presence compares equal unless someone changes section or typing; presence is sent only for live documents, at most once per 50 ms, with typing; document positions map to plain offsets and back. |
| **TEST-064** | `live.test.tsx` (remote carets in `BodyEditor`) | Desktop Integration (Vitest + TipTap) | `FR-040`, `AC-055` | `WBS-5.8` (`M7a.3`) | Each collaborator's caret shows their first name, a selection highlights its text, an idle caret has the idle class, carets are `aria-hidden` and not part of the document text, and the local caret is reported as plain offsets. |
| **TEST-065** | `live.test.tsx` (the app, live) | Desktop Integration (Vitest) | `FR-039`, `FR-041`..`FR-043`, `FR-045`, `NFR-015`, `AC-054`, `AC-056`..`AC-058`, `AC-060`, `AC-064` | `WBS-5.8` (`M7a.3`) | The title bar shows people and the panel their paths and Follow; a live change fetches `get_projected_tree` and `compute_digest` without `get_workspace_snapshot`; a checkpoint raises a notice with its note; an inbound on-demand sync reloads the workspace; left, lost and changed-code notices read differently, an empty room says who comes back by themselves, and a code replaced while live opens the dialog; this user's position is sent again when a session restarts. |
| **TEST-066** | `live.test.tsx` (Go live, invite, join, merged save) + updated `workspace.test.tsx` / `review_and_sync.test.tsx` | Desktop Integration (Vitest) | `FR-037`, `FR-038`, `FR-044`, `AC-052`, `AC-053`, `AC-059` | `WBS-5.8` (`M7a.3`) | Go live opens the invite dialog with a copyable code and says where to paste it; the sidebar's Join button opens the join dialog, which previews the code, joins, and gives focus back when closed; an empty sidebar offers Join; a body save sends the editor's base and shows the merged body returned; existing flows send `base` with body saves and list "Go live…" in the document menu. Going live again shows a notice instead of the code, for this user's own session and for one they were invited to; a session no one joined shows the code; a replaced code opens a dialog that leads to a new code or a session of one's own. |

---

## 4. Risk-to-Test Coverage Mapping (`RISK-01`..`RISK-18`)

| Risk ID ([[Risk-Register]]) | Primary Mitigating Tests (`TEST-*`) | Stage Gate |
|---|---|---|
| `RISK-01` (Move-cycle / rescue corners) | `TEST-009`, `TEST-022`, `TEST-023`, `TEST-033`, `TEST-034`, `TEST-046` | `M5`, `M7b` |
| `RISK-02` (Automerge history / RSS growth) | `TEST-011`, `TEST-037` | `M5`, `M7b` |
| `RISK-03` (LAN firewall / mDNS blocking) | `TEST-016`, `TEST-017`, `TEST-041` | `M6`, `M7b` |
| `RISK-04` (Ethics `OQ-05` / template delay) | `TEST-031` (offline mode test), `TEST-044` (`OQ-05` gated) | `M7a`, `M7b` |
| `RISK-05` (Compound diff & DAG ambiguity) | `TEST-027`, `TEST-028`, `TEST-038`, `TEST-045` | `M5`, `M7b` |
| `RISK-06` (Cross-OS WebView / packaging) | `TEST-041`, `TEST-043` | `M7a`, `M7b` |
| `RISK-07` (UI scope creep / core leakage) | `TEST-040` | `M5`–`M7a` |
| `RISK-08` (Interrupted sync divergence) | `TEST-020`, `TEST-036`, `TEST-047` | `M6` |
| `RISK-09` (Windows NTFS atomic flush locks) | `TEST-014`, `TEST-036`, `TEST-041` | `M5`, `M7b` |
| `RISK-10` (Participant recruitment / order bias) | `TEST-044` (AB/BA counterbalancing + Wilcoxon) | `M7b` |
| `RISK-11` (`order_key` length growth) | `TEST-010`, `TEST-034`, `TEST-037`, `TEST-048` | `M5`, `M7b` |
| `RISK-12` (Log privacy / identity trust limits) | `TEST-015`, `TEST-028`, `TEST-039`, `TEST-042`, `TEST-048` | `M5`–`M7c` |
| `RISK-13` (Accidental local document deletion) | `TEST-052`, `TEST-053` | `M7a.1` |
| `RISK-14` (Rich-text scope growth before Stage 7) | `TEST-054`..`TEST-059`, `TEST-040` | `M7a.2` |
| `RISK-15` (Relay metadata and reachability) | `TEST-061` (relays off), manual two-computer check | `M7a.3`, `M7b` |
| `RISK-16` (Invite code leakage) | `TEST-061`, `TEST-062` (wrong secret, reset invite) | `M7a.3` |
| `RISK-17` (Full-mesh growth) | `TEST-061` (three-peer mesh), `TEST-063`, `TEST-065`; Stage 7 room-scale measurement | `M7a.3`, `M7b` |
| `RISK-18` (Live work and the study condition) | `TEST-060`..`TEST-066`, `TEST-040`, `TEST-044` (documents not live) | `M7a.3`, `M7b` |

---

## 5. Stage 6f Live Collaboration: What the Automated Suites Do Not Cover

The live tests run on loopback with relays disabled, so the gate never needs the internet (`NFR-013`, [[Definition-of-Done]]). Not covered by them, and checked manually before the Stage 6 baseline is re-recorded, with results written to [[Development-Log]]:

1. Two computers on one LAN: Go live, join, type in the same section from both, carets and idle fade, people panel shows "Local network".
2. Two computers on different networks: join through the relay ("Relay"), then a direct path if hole punching succeeds ("Direct").
3. One member offline for a while, editing, then back: their edits arrive and the queued-edit count returns to zero.
4. A restart of the inviter: the old invite still works.
5. Stop live on one computer: it leaves the other's list at once; Go live again reconnects both without a code, from the host's side and from the guest's (added `2026-12-22`).
6. New invite on the host: the guest is told the code no longer works, and joins with the new one (added `2026-12-22`).

The user's first run of live collaboration with another person (`2026-12-22`) found the faults behind items 5 and 6 and an editor crash ([[Development-Log]] §8.8). Which of items 1–4 it covered was not recorded, so the list is still to be run and written down.

Latency per path and room-scale traffic, CPU and memory (`NFR-014`, `NFR-015`) are Stage 7 measurements in [[Performance-Evaluation]]; nothing is reported before they are run.
