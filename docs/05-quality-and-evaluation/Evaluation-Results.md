---
title: Evaluation Results
status: Pending Stage 7 Execution
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-5
  - stage-7
  - evaluation-results
  - pending
related:
  - "[[00-Home]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Definition-of-Done]]"
  - "[[Test-Strategy]]"
  - "[[Correctness-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Usability-Study-Plan]]"
---

# Evaluation Results

> **Status:** `Pending Stage 7 Execution` — **Zero empirical measurements, benchmark timings, diff-accuracy scores, or usability study results have been executed on the production implementation yet.** Production crates (`weft-core`, `weft-sync`, `weft-eval`, `apps/desktop`) will be built in Stage 6 (`WBS-5.1`–`WBS-5.5`) and evaluated in Stage 7 (`WBS-6.1`–`WBS-6.5`, `M7b`–`M7c`). Every placeholder cell below explicitly awaits observed Stage 7 outputs—zero numbers are fabricated or extrapolated.

*(Pre-implementation context only: the isolated Stage 3c throwaway prototype in `spikes/move-tree-spike/` passed its 5 spike checks including 256 `proptest` cases on `2026-12-09`; those spike figures are documented in [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]] and [[ADR-0004-Rationale-Batch-Metadata-Schema]] and are **not** substitutes for production `weft-core` / `weft-eval` Stage 7 results.)*

---

## 1. Production Verification & Cross-OS Gate Summary ([[Test-Strategy]])

| Gate / Verification Suite | Command / Protocol | Status | Observed Result & Evidence Reference |
|---|---|---|---|
| **Rust Formatting & Lints** | `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Workspace Unit, Fault & Integration Tests** | `cargo test --workspace` (`TEST-001`..`TEST-036`, `TEST-045`..`TEST-048`) | `Pending — Stage 7` | `Pending — Stage 7` |
| **Core Dependency Isolation (`NFR-008`)** | `cargo tree -p weft-core` & `cargo tree -p weft-eval` (`TEST-040`) | `Pending — Stage 7` | `Pending — Stage 7` |
| **Frontend Typecheck & Tauri Build** | `pnpm --dir apps/desktop typecheck` & `pnpm --dir apps/desktop build` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Privacy & Outbound Endpoint Audit (`NFR-010`)** | Redacted log test & static endpoint audit (`TEST-042`) | `Pending — Stage 7` | `Pending — Stage 7` |
| **Cross-Platform Matrix (`NFR-009`, `WBS-6.4`)** | Windows, macOS, Linux build & heterogeneous `IP:port` sync (`TEST-041`) | `Pending — Stage 7` | `Pending — Stage 7` |

---

## 2. Correctness & Invariant Results ([[Correctness-Evaluation]], `WBS-6.1`)

### 2.1 Execution & Reproducibility Metadata (`NFR-011`, `TEST-043`)

| Field | Recorded Value |
|---|---|
| **Frozen Git Commit SHA** | `Pending — Stage 7` |
| **Toolchain (`rustc` / `Cargo.lock`)** | `Pending — Stage 7` |
| **`proptest` Seed & Case Count** | `Pending — Stage 7` |
| **Command Executed** | `Pending — Stage 7` |

### 2.2 Convergence, Invariant & Oracle Results (`TEST-033`, `TEST-034`, `TEST-045`..`TEST-048`)

| Check / Suite | Scope | Cases Executed | Pass / Fail Outcome | Notes |
|---|---|---|---|---|
| **Multi-Replica Arbitrary-Order Convergence (`NFR-001`)** | 2–5 replicas, permuted/duplicate sync, `save`/`load` round-trip | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Interrupted-Sync Resume Convergence (`FR-020`, `NFR-004`)** | Partial frame delivery + local edits + reconnect | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Tree Structural Invariants (`NFR-002`)** | Acyclicity, reachability, disjoint tombstones, `(order_key, NodeId)` order | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Cycle Breaking & Child Rescue (`FR-022`, `FR-023`)** | 2/3-node move cycles and concurrent delete-vs-child rescue | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Solo-Edit Exclusion & Multi-Peer DAG (`FR-025`, `ADR-0007`)** | Self-edit suppression + `H_A \|\| H_C` LWW override retention | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Unknown Actor, Duplicate Name & Snapshot Lock (`NFR-007`, `FR-030`)** | `Unknown actor (<short-id>)`, `"Sam"` collision, `"Mark reviewed"` `H1` vs. `H2` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |

---

## 3. Graduated Performance & Resource Footprint ([[Performance-Evaluation]], `WBS-6.2`)

### 3.1 Benchmark Environment Metadata (`NFR-011`)

| Field | Recorded Value |
|---|---|
| **OS & Kernel / Build** | `Pending — Stage 7` |
| **CPU Model & Core Count** | `Pending — Stage 7` |
| **Physical RAM & Storage Type** | `Pending — Stage 7` |
| **Toolchain & `--release` Command** | `Pending — Stage 7` |
| **`criterion` Sampling Settings** | `Pending — Stage 7` |

### 3.2 Graduated 3x3 Workload Results (`50 / 500 / 2,000` Nodes × `100 / 1,000 / 10,000` Changes, `NFR-005`, `TEST-037`)

#### 3.2.1 Track A — Pure Headless CPU (`criterion 0.8.2`, Median / p95)

| Workload Cell | `project_tree` (Med / p95) | `compute_digest` 10% Tail (Med / p95) | `compute_digest` 50% Tail (Med / p95) | `compute_digest` 100% Tail (Med / p95) | `sync::State` In-Memory CPU | `persistence_and_archive_cpu` (`save`/`open`/`export`/`import`) |
|---|---|---|---|---|---|---|
| `W_50_100` (`50` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_50_1000` (`50` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_50_10000` (`50` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_100` (`500` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_1000` (`500` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_10000` (`500` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_100` (`2,000` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_1000` (`2,000` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_10000` (`2,000` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |

#### 3.2.2 Track B — Loopback vs. Physical Two-Host LAN Sync Wall Time (`weft-sync` + `FsLocalStore`)

| Workload Cell | Loopback (`127.0.0.1`) Wall Time (Med / p95) | Physical Two-Host LAN (`IP:port`) Wall Time (Med / p95) | Host / Network Notes |
|---|---|---|---|
| `W_50_100` (`50` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_50_1000` (`50` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_50_10000` (`50` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_100` (`500` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_1000` (`500` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_10000` (`500` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_100` (`2,000` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_1000` (`2,000` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_10000` (`2,000` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |

#### 3.2.3 Track C — Isolated Process Peak RSS, Storage & Wire Footprint

| Workload Cell | Peak RSS (MiB) | `doc.automerge` Bytes | `.weft` Bytes | `sync_states/<peer>.bin` Bytes | Total Sync Payload Bytes (`sent + received`) | `order_key` Bytes (Med / Max) |
|---|---|---|---|---|---|---|
| `W_50_100` (`50` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_50_1000` (`50` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_50_10000` (`50` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_100` (`500` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_1000` (`500` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_500_10000` (`500` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_100` (`2,000` nodes, `100` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_1000` (`2,000` nodes, `1,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `W_2000_10000` (`2,000` nodes, `10,000` changes) | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |

---

## 4. Semantic Diff Accuracy Results ([[Diff-Accuracy-Evaluation]], `WBS-6.3`, `NFR-006`, `TEST-038`)

| Facet Class / Metric | TP | FP | FN | Precision | Recall | F1 Score | Notes / Ambiguities |
|---|---|---|---|---|---|---|---|
| `Add` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `Delete` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `Rename` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `Edit` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `Move` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `Rescued` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| `CycleResolved` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Micro-Averaged Aggregate (`(NodeId, FacetLabel)`)** | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |
| **Conflict Flagging (`is_compound_or_conflict`)** | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` | `Pending — Stage 7` |

---

## 5. Ethics-Gated Usability Study Results ([[Usability-Study-Plan]], `WBS-6.5`, `NFR-012`, `TEST-044`)

| Study Dimension | Status / Placeholder Value |
|---|---|
| **Ethics Approval Reference (`OQ-05`)** | `Pending — Stage 7 (Hard Gate: OQ-05 Ethics Clearance Required)` |
| **Sample Size & Counterbalancing (`Group 1` / `Group 2`)** | `Pending — Stage 7 (Target: 8–12 consented volunteers)` |
| **Completion Time (`Review Mode` vs. `Silent-Merge Mode`)** | `Pending — Stage 7` |
| **Overall Change-Identification Accuracy (`Review` vs. `SilentMerge`, `Slots 1–6`)** | `Pending — Stage 7` |
| **Sub-Score Breakdown (`What`, `Where`, `Who`, `Why`)** | `Pending — Stage 7` |
| **Solo-Edit Control False-Positive Rate (`Slot 7`, `FR-025`, `Review` vs. `SilentMerge`)** | `Pending — Stage 7` |
| **Paired Statistical Test (`Wilcoxon signed-rank` + Order Check)** | `Pending — Stage 7` |
| **System Usability Scale (SUS, `0–100`)** | `Pending — Stage 7` |
| **Debrief Observations & Honest Limitations** | `Pending — Stage 7` |
