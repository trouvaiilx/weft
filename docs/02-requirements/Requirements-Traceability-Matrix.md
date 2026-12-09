---
title: Requirements Traceability Matrix
status: Proposed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-2
  - traceability
  - requirements
  - audit
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Documentation-Conventions]]"
  - "[[Open-Questions-and-Assumptions]]"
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
---

# Requirements Traceability Matrix

> **Status:** `Proposed` (All Stage 0–2 artifact counts, ID mappings, and bidirectional parity checks are `Confirmed` by automated cross-reference audit; forward bindings to `Proposed` requirements, `Proposed` system actors `ACT-3`/`ACT-4`, unresolved Stage 3–7 open questions `OQ-01`..`OQ-08`, and future Stages 3–7 verification and evaluation evidence remain `Proposed` until executed.)

This matrix completes Weft's Stage 2 requirements engineering baseline (`OBJ-2`), linking every approved project objective (`OBJ-1`..`OBJ-7`) from [[Project-Charter]] through canonical actors (`ACT-1`..`ACT-5`), actor-goal use cases (`UC-001`..`UC-036`), atomic functional and non-functional requirements (`FR-001`..`FR-032`, `NFR-001`..`NFR-012`), and observable acceptance criteria (`AC-001`..`AC-044`) to planned verification tests and evaluation evidence across Stages 3–7.

```mermaid
flowchart LR
  OBJ["Objectives (OBJ-1..OBJ-7)"] --> ACT["Actors (ACT-1..ACT-5)"]
  ACT --> UC["Use Cases (UC-001..UC-036)"]
  UC --> REQ["Requirements (FR-001..032 / NFR-001..012)"]
  REQ --> AC["Acceptance Criteria (AC-001..AC-044)"]
  AC --> VER["Planned Tests (Stages 5-6)"]
  VER --> EV["Evaluation Evidence (Stage 7)"]
```

*Figure 1: End-to-end Stage 0–7 traceability chain anchored by this matrix.*

---

## 1. Objective-to-Use-Case & Requirement Coverage (`OBJ-1`..`OBJ-7`)

Every approved objective in [[Project-Charter]] maps explicitly to project stakeholders/actors, Stage 1–2 deliverables, requirements, and target evaluation evidence:

| Objective ID | Objective Summary ([[Project-Charter]]) | Stakeholders & Actors | Covered Use Cases | Covered FRs & NFRs | Verification & Evaluation Evidence |
|---|---|---|---|---|---|
| **OBJ-1** | Review existing literature & related systems on CRDTs, local-first software, and collaborative change tracking; identify the gap Weft addresses. | FYP Team, Supervisor & Examiners; indirect `ACT-1`, `ACT-3`, `ACT-4` | Informs entire Stage 2 catalogue; directly anchors privacy/local-first expectations in `UC-012`, `UC-015`, `UC-020` | Stage 1 gap basis for `FR-001`..`FR-032`; directly linked to `NFR-010` | **Stage 1 (`Confirmed`):** [[Research-Plan]], [[Source-Register]] (`SRC-01`–`SRC-28`, `2026-12-09`), [[Literature-Review]], [[Related-Systems-Review]] Problem-Gap Statement. **Stage 6–7 (`Proposed`):** `AC-042` static endpoint & log-redaction audit. |
| **OBJ-2** | Specify requirements (>= 30 use cases) and design a layered architecture with a UI-independent Rust core and Tauri desktop client. | FYP Team, Supervisor & Examiners; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4`, `ACT-5` | All `UC-001`..`UC-036` (36 UCs); directly exercises `FR-004`/`FR-032`/`NFR-008`/`NFR-009` in `UC-001`, `UC-002`, `UC-018`, `UC-019`, `UC-020`, `UC-036` | `FR-004`, `FR-032`; `NFR-008`, `NFR-009` (plus Stage 2 requirements suite `FR-001`..`FR-032`, `NFR-001`..`NFR-012`) | **Stage 2 (`Confirmed` completion; Stage 2 deliverable docs carry `Proposed` status):** 36-UC catalogue (`UC-001`..`UC-036`), [[Use-Case-Diagram]], and this RTM. **Stage 3–7 (`Proposed`):** `AC-004`, `AC-032`, `AC-040`, `AC-041`, layered architecture & ADRs, `cargo tree -p weft-core` zero-Tauri check, `cargo test -p weft-eval`, cross-OS Windows/macOS/Linux build & LAN matrix. |
| **OBJ-3** | Design a data model for hierarchical documents on Automerge supporting structural operations (`add`/`create`, `edit`, `rename`, `delete`, `move`). | FYP Team; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4`, `ACT-5` | `UC-001`..`UC-015`, `UC-021`..`UC-032`, `UC-036` | `FR-001`..`FR-003`, `FR-005`..`FR-014`, `FR-021`..`FR-023`; `NFR-001`..`NFR-004` | **Stage 3 (`Proposed`):** Data-Model & Move-Tree Projection ADRs (`OQ-01`, `OQ-03`, `OQ-04`). **Stage 5–7 (`Proposed`):** `AC-001`..`AC-003`, `AC-005`..`AC-014`, `AC-021`..`AC-023`, `AC-033`..`AC-036` via `weft-core` unit/fault-injection tests and `weft-eval` `proptest` invariants. |
| **OBJ-4** | Implement the synchronization and review layer, including per-user `last-seen` state, attributed change digests, and semantic tree diff. | FYP Team; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4`, `ACT-5` | `UC-001`..`UC-020`, `UC-023`..`UC-032` | `FR-002`, `FR-008`, `FR-012`, `FR-014`, `FR-015`..`FR-020`, `FR-023`, `FR-024`..`FR-030`; `NFR-003`, `NFR-004`, `NFR-007`, `NFR-010` | **Stage 3 (`Proposed`):** Rationale, Persistence, Identity, and Semantic Diff ADRs (`OQ-02`, `OQ-03`, `OQ-07`, `OQ-08`). **Stage 5–7 (`Proposed`):** `AC-002`, `AC-008`, `AC-012`, `AC-014`..`AC-020`, `AC-023`..`AC-030`, `AC-035`, `AC-036`, `AC-039`, `AC-042` via `weft-sync` LAN tests, `weft-core` diff/snapshot-lock tests, and UI checks. |
| **OBJ-5** | Evaluate the system for correctness (convergence under random offline edits), performance (sync time, memory, storage growth), and diff accuracy. | FYP Team, Supervisor & Examiners; `ACT-1`, `ACT-2`, `ACT-5` | `UC-003`, `UC-008`, `UC-009`, `UC-021`, `UC-022`, `UC-023`, `UC-026`, `UC-027`, `UC-029`, `UC-036` | `FR-021`, `FR-022`, `FR-032`; `NFR-001`, `NFR-002`, `NFR-005`, `NFR-006`, `NFR-011` | **Stage 5–7 (`Proposed`):** `AC-021`, `AC-022`, `AC-032`, `AC-033`, `AC-034`, `AC-037`, `AC-038`, `AC-043` executed headlessly in `weft-eval` (`proptest` convergence/invariants, 3x3 `criterion` scale matrix, precision/recall/F1 diff oracle, deterministic RNG seeds & lockfile metadata). |
| **OBJ-6** | Evaluate usability through a small user study comparing change-identification speed and accuracy against a conventional approach. | Usability Volunteers (~8–12, ethics-gated), Supervisor & Examiners, FYP Team; `ACT-1`, `ACT-3`, `ACT-5` | `UC-025`, `UC-026`, `UC-028`, `UC-033`, `UC-034`, `UC-035` | `FR-031`; `NFR-012` | **Stage 5–7 (`Proposed`, ethics-gated on `OQ-05`):** `AC-031` (`.weft` round-trip & Silent-Merge Mode toggle) + `AC-044` (within-subjects counterbalanced Review Mode vs. Silent-Merge Mode timing and `what`/`where`/`who`/`why` accuracy protocol). |
| **OBJ-7** | Document findings, limitations, and design trade-offs of the approach. | FYP Team, Supervisor & Examiners; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-5` | `UC-016`, `UC-024`, `UC-028`, `UC-029`, `UC-036` | `FR-028`; `NFR-007`, `NFR-011` (plus trust/scale/ethics constraints in [[Open-Questions-and-Assumptions]]) | **Stage 7 (`Proposed`):** `AC-028`, `AC-039`, `AC-043` verification outputs, unauthenticated-LAN & device-clock trust-boundary analysis, empirical trade-offs synthesis, and BIT304 final report (`OQ-05`). |

---

## 2. Full Forward Traceability Matrix (`FR-001`..`FR-032` & `NFR-001`..`NFR-012`)

Every requirement in [[Functional-Requirements]] and [[Non-Functional-Requirements]] traces strictly to upstream objectives/actors/use cases and downstream acceptance criteria, verification tests, and evaluation evidence.

### 2.1 Functional Requirements Forward Traceability (`FR-001`..`FR-032`)

> **Actor note:** For FRs whose statements name only primary or infrastructure actors, the `Actors` column records the exact union of participating `ACT-*` values from the FR specification and its linked use cases in [[Use-Case-Catalogue]].

| ID & Name | Status / Priority / Tier | Objectives (`OBJ-*`) | Actors (`ACT-*`) | Use Cases (`UC-*`) | Acceptance Criteria (`AC-*`) | Planned Verification / Test | Evaluation Evidence (Stage 3–7 Target) |
|---|---|---|---|---|---|---|---|
| **FR-001:** Create Local Hierarchical Document | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1`, `ACT-3` | `UC-001` | `AC-001` | Automated `weft-core` doc-init test + desktop UI smoke test | Stage 6 `weft-core` unit test log & Stage 7 MVP functional checklist |
| **FR-002:** Open Existing Local Document | `Proposed` (`OQ-03`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-002`, `UC-011` | `AC-002` | Automated `weft-core` persistence reload test + desktop integration test | Stage 3 Persistence ADR + Stage 6 reload suite log |
| **FR-003:** View and Navigate Hierarchical Document Tree | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-003` | `AC-003` | Automated `weft-core` tree-projection test + desktop UI interaction check | Stage 6 projection & UI navigation test pass records |
| **FR-004:** Multi-Document Workspace Isolation by `DocumentId` | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-2` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-001`, `UC-002`, `UC-019` | `AC-004` | Automated multi-document isolation test in `weft-core` / `weft-sync` | Stage 6 cross-document state-isolation test log |
| **FR-005:** Add Node at Root or Beneath Parent | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-004` | `AC-005` | Automated `weft-core` root/child `add` mutation test | Stage 6 `weft-core` unit suite + Stage 7 `proptest` & diff-accuracy corpus |
| **FR-006:** Edit Node Plain-Text Body via Automerge `Text` | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-005` | `AC-006` | Automated `weft-core` Automerge `Text` splice mutation test | Stage 6 `weft-core` unit suite + Stage 7 `proptest` & diff-accuracy corpus |
| **FR-007:** Rename Node Title | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-006` | `AC-007` | Automated `weft-core` `title` rename isolation unit test | Stage 6 `weft-core` unit suite + Stage 7 `proptest` & diff-accuracy corpus |
| **FR-008:** Delete Node and Subtree via Tombstone | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1` | `UC-007` | `AC-008` | Automated `weft-core` tombstone projection & metadata-retention test | Stage 6 `weft-core` unit suite + Stage 7 `proptest` & diff-accuracy corpus |
| **FR-009:** Move Node to Different Parent | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-008` | `AC-009` | Automated `weft-core` structural move & local cycle-rejection test | Stage 6 `weft-core` unit suite + Stage 7 `proptest` & diff-accuracy corpus |
| **FR-010:** Reorder Sibling Nodes via Fractional `order_key` | `Proposed` (`OQ-04`) / `Should` / `Evaluation / Extended` | `OBJ-3` | `ACT-1` | `UC-009` | `AC-010` | Automated `weft-core` fractional-ordering & concurrent tie-break test | Stage 3 Data-Model ADR + Stage 6 sibling-order test results |
| **FR-011:** Continuous Debounced Auto-Commit | `Proposed` (`OQ-02`) / `Must` / `MVP` | `OBJ-3` | `ACT-1`, `ACT-3` | `UC-010`, `UC-024` | `AC-011` | Automated `weft-core` / desktop timer-debounce commit integration test | Stage 3 Rationale ADR + Stage 6 auto-commit timing & flush test log |
| **FR-012:** Local Persistence Outside Network Dependency | `Proposed` (`OQ-03`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-010`, `UC-011` | `AC-012` | Automated offline persistence & raw Automerge schema inspection test | Stage 3 Persistence ADR + Stage 6 raw CRDT schema verification log |
| **FR-013:** Non-Blocking Offline Peer Detection | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-012`, `UC-013` | `AC-013` | Automated `weft-sync` timeout/refused-connection test + UI responsiveness check | Stage 6 `weft-sync` offline-failure test report |
| **FR-014:** Safe Restart Reload and Storage-Error Recovery | `Proposed` (`OQ-03`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-011`, `UC-015` | `AC-014` | Automated fault-injection persistence test in `weft-core` | Stage 3 Persistence ADR + Stage 6 atomic-rollback fault-injection report |
| **FR-015:** Local `display_name` and `ActorId` Identity Configuration | `Proposed` (`OQ-07`) / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-016`, `UC-028` | `AC-015` | Automated `weft-core` identity-binding & `actors` map test | Stage 3 Identity ADR + Stage 6 identity-binding test log |
| **FR-016:** Direct LAN Peer Connection via Manual `IP:port` | `Approved` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-4` | `UC-018` | `AC-016` | Automated `weft-sync` loopback/LAN TCP/WebSocket pairing test | Stage 6 `weft-sync` integration tests + cross-device LAN test log |
| **FR-017:** Optional mDNS LAN Peer Discovery | `Proposed` / `Could` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-4` | `UC-017` | `AC-017` | Automated/controlled `weft-sync` mDNS toggle test + subnet smoke test | Stage 6 `weft-sync` mDNS on/off verification log |
| **FR-018:** Session-Shared Document Catalog Exchange and Initial Pull | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-019` | `AC-018` | Automated `weft-sync` catalog-filtering & initial-pull test | Stage 6 `weft-sync` catalog privacy & pull test log |
| **FR-019:** On-Demand Automerge `sync::State` Exchange and Convergence | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-013`, `UC-020` | `AC-019` | Automated `weft-sync` two-peer divergence & `sync::State` convergence test | Stage 6 `weft-sync` sync suite + Stage 7 `criterion` sync-latency profile |
| **FR-020:** Interrupted Sync Transfer Persistence and Incremental Resume | `Proposed` (`OQ-03`) / `Should` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-013`, `UC-014` | `AC-020` | Automated `weft-sync` mid-stream disconnect & reconnect convergence test | Stage 3 Persistence ADR + Stage 6 interrupted-sync recovery report |
| **FR-021:** Deterministic `Text` and Title Convergence | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-1`, `ACT-2`, `ACT-5` | `UC-021` | `AC-021` | Automated `weft-core` / `weft-eval` bidirectional convergence test | Stage 6–7 `weft-eval` `proptest` convergence report |
| **FR-022:** Deterministic Move-Cycle Resolution During Projection | `Proposed` (`OQ-01`) / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-1`, `ACT-2`, `ACT-5` | `UC-022` | `AC-022` | Automated `weft-core` & `weft-eval` `proptest` cycle-breaking invariant test | Stage 3 Move-Tree Spike & ADR + Stage 7 `proptest` acyclicity evidence |
| **FR-023:** Concurrent Delete and Child Rescue with Conflict Flagging | `Proposed` (`OQ-01`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-5` | `UC-023`, `UC-029` | `AC-023` | Automated `weft-core` delete-vs-child rescue unit test + diff conflict assertion | Stage 3 Move-Tree ADR + Stage 7 `proptest` & diff-oracle conflict rates |
| **FR-024:** Local External `last_seen_heads` Tracking and First-Join Initialization | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-019`, `UC-025`, `UC-031` | `AC-024` | Automated `weft-core` first-join checkpoint initialization & isolation test | Stage 6 `weft-core` review-state tests + Stage 7 walkthrough log |
| **FR-025:** Exclusion of Solo Self-Authored Edits from Catch-Up Backlog | `Proposed` (`OQ-07`) / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-025`, `UC-029` | `AC-025` | Automated `weft-core` solo-vs-concurrent diff filtering test | Stage 3 Identity ADR + Stage 6 diff-filtering test results |
| **FR-026:** Optional Rationale Note Checkpointing for Local Edit Batches | `Proposed` (`OQ-02`) / `Should` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-024`, `UC-028` | `AC-026` | Automated `weft-core` rationale-checkpoint test + peer digest round-trip test | Stage 3 Rationale ADR + Stage 7 usability study `why` observation log |
| **FR-027:** Hybrid Semantic Diff Classification and Move-Path Context | `Proposed` (`OQ-08`) / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-3` | `UC-025`, `UC-026`, `UC-027` | `AC-027` | Automated `weft-core` semantic-diff classification test suite | Stage 3 Semantic Diff ADR + Stage 7 `weft-eval` precision/recall/F1 tables |
| **FR-028:** Honest Actor Attribution, Missing-Note Indicators, and Compound Conflict Flagging | `Proposed` (`OQ-07`, `OQ-08`) / `Must` / `MVP` | `OBJ-4`, `OBJ-7` | `ACT-1`, `ACT-2` | `UC-028`, `UC-029` | `AC-028` | Automated `weft-core` attribution-edge-case & compound-conflict tests | Stage 3 Identity & Diff ADRs + Stage 7 attribution & limitations evaluation |
| **FR-029:** Digest-to-Node Navigation and Tombstoned Context Inspection | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1` | `UC-030` | `AC-029` | Desktop UI / `weft-core` navigation state & tombstone-inspection test | Stage 6 desktop integration check + Stage 7 usability task observations |
| **FR-030:** Snapshot-Locked "Mark Reviewed" Action | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-031`, `UC-032` | `AC-030` | Automated `weft-core` `target_heads` snapshot-locking regression test | Stage 6 `weft-core` state-machine test log |
| **FR-031:** Portable `.weft` Backup Export/Import and Silent-Merge Study Mode Toggle | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-6` | `ACT-1`, `ACT-3`, `ACT-5` | `UC-033`, `UC-034`, `UC-035` | `AC-031` | Automated `.weft` archive round-trip test + desktop UI mode-toggle check | Stage 6 archive round-trip log + Stage 7 usability study condition setup (`OQ-05`) |
| **FR-032:** Headless Evaluation and Scenario Runner API in `weft-core` / `weft-eval` | `Proposed` / `Must` / `Evaluation / Extended` | `OBJ-2`, `OBJ-5` | `ACT-5` | `UC-036` | `AC-032` | Automated `cargo test -p weft-eval` & `cargo bench -p weft-eval` execution | Stage 5 Evaluation Plan + Stage 7 automated `weft-eval` artifact bundle |

### 2.2 Non-Functional Requirements Forward Traceability (`NFR-001`..`NFR-012`)

| ID & Name | Status / Priority / Tier | Objectives (`OBJ-*`) | Actors (`ACT-*`) | Use Cases (`UC-*`) | Acceptance Criteria (`AC-*`) | Planned Verification / Test | Evaluation Evidence (Stage 3–7 Target) |
|---|---|---|---|---|---|---|---|
| **NFR-001:** Deterministic CRDT Convergence Under Arbitrary Sync Order | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-2`, `ACT-5` | `UC-021`, `UC-022`, `UC-023`, `UC-036` | `AC-033` | `weft-eval` randomized multi-replica `proptest` permutation suite | Stage 7 `proptest` pass summary & seed log (zero counterexamples) |
| **NFR-002:** Tree Structural Invariants | `Proposed` (`OQ-01`, `OQ-04`) / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-1`, `ACT-5` | `UC-003`, `UC-008`, `UC-009`, `UC-022`, `UC-023`, `UC-036` | `AC-034` | `weft-eval` `proptest` acyclicity, reachability, tombstone, & sort-order assertions | Stage 3 Move-Tree & Data-Model ADRs + Stage 7 `proptest` invariant evidence |
| **NFR-003:** Offline Availability | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-001`..`UC-012`, `UC-024`..`UC-032` | `AC-035` | Automated offline sandbox integration suite with network transport disabled | Stage 6 offline integration test log (0 outbound sockets, 0 blocking) |
| **NFR-004:** Persistence Durability and Interrupted-Sync Recovery | `Proposed` (`OQ-03`) / `Should` / `Evaluation / Extended` | `OBJ-3`, `OBJ-4` | `ACT-3`, `ACT-4` | `UC-011`, `UC-013`, `UC-014`, `UC-015` | `AC-036` | Fault-injection persistence & forced socket-drop tests in `weft-core` / `weft-sync` | Stage 3 Persistence ADR + Stage 6 crash/drop recovery test log |
| **NFR-005:** Scalability and Graduated Performance Characterization | `Proposed` / `Must` / `Evaluation / Extended` | `OBJ-5` | `ACT-5` | `UC-036` | `AC-037` | Parameterized `criterion` 3x3 workload matrix (`50`/`500`/`2,000` nodes x `100`/`1,000`/`10,000` changes) | Stage 7 `criterion` median/p95 sync/diff timings, RSS memory, & byte growth tables (`ASM-01`) |
| **NFR-006:** Semantic Diff Accuracy | `Proposed` (`OQ-08`) / `Must` / `MVP` | `OBJ-5` | `ACT-1`, `ACT-5` | `UC-026`, `UC-027`, `UC-029`, `UC-036` | `AC-038` | `weft-eval` ground-truth semantic-diff scoring harness across isolated & compound scenarios | Stage 3 Semantic Diff ADR + Stage 7 precision, recall, F1, & conflict-detection report |
| **NFR-007:** Epistemic Honesty in Attribution and Rationale | `Proposed` (`OQ-07`) / `Must` / `MVP` | `OBJ-4`, `OBJ-7` | `ACT-1`, `ACT-2` | `UC-016`, `UC-024`, `UC-028`, `UC-029` | `AC-039` | Automated adversarial attribution/missing-note unit tests + UI & limitations audit | Stage 3 Identity ADR + Stage 7 trust-boundary & limitations section (`ASM-02`) |
| **NFR-008:** Core/UI Architectural Separation | `Approved` / `Must` / `MVP` | `OBJ-2` | `ACT-5` | `UC-036` | `AC-040` | `cargo tree -p weft-core` dependency audit + headless `weft-eval` execution | Stage 3 Architecture doc + Stage 6/7 CI `cargo tree` & headless build logs |
| **NFR-009:** Cross-Platform Compatibility | `Approved` / `Should` / `Evaluation / Extended` | `OBJ-2` | `ACT-1`, `ACT-2`, `ACT-4` | `UC-018`, `UC-020` | `AC-041` | Cross-OS build matrix & bidirectional LAN sync tests across Windows, macOS, Linux | Stage 6/7 multi-OS build & heterogeneous LAN sync test log (`ASM-05`) |
| **NFR-010:** Local-First Privacy and Safe Diagnostics | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-1`, `OBJ-4` | `ACT-1`, `ACT-3`, `ACT-4` | `UC-012`, `UC-015`, `UC-020` | `AC-042` | Outbound socket endpoint audit + automated diagnostic log-redaction test | Stage 6 log-redaction test & network audit log |
| **NFR-011:** Evaluation Reproducibility | `Proposed` (`OQ-06`) / `Must` / `MVP` | `OBJ-5`, `OBJ-7` | `ACT-5` | `UC-036` | `AC-043` | Repeat-run fixed-seed `weft-eval` determinism check + locked `Cargo.lock` / `pnpm-lock.yaml` | Stage 7 reproducible benchmark artifact bundle with OS/CPU/crate metadata |
| **NFR-012:** Comparative Usability and Learnability | `Proposed` (`OQ-05`) / `Must` / `Evaluation / Extended` | `OBJ-6` | `ACT-1`, `ACT-5` | `UC-025`, `UC-026`, `UC-028`, `UC-035` | `AC-044` | Ethics-approved within-subjects study protocol (`~8–12` volunteers, Review vs. Silent-Merge) | Stage 5 Study Protocol + `OQ-05` Ethics Clearance + Stage 7 paired speed/accuracy analysis (`ASM-04`) |

---

## 3. Reverse Use-Case Traceability Index (`UC-001`..`UC-036`)

Every use case in [[Use-Case-Catalogue]] traces cleanly to canonical actors, requirements, acceptance criteria, and epistemic standing with zero dangling flows:

| Use Case | Domain | Actors (`ACT-*`) | Linked FRs & NFRs | Linked ACs | Status |
|---|---|---|---|---|---|
| `UC-001` Create a new local hierarchical document | 1. Hierarchical Document Work | `ACT-1`, `ACT-3` | `FR-001`, `FR-004`; `NFR-003` | `AC-001`, `AC-004`, `AC-035` | `Proposed` |
| `UC-002` Open an existing local document from workspace | 1. Hierarchical Document Work | `ACT-1`, `ACT-3` | `FR-002`, `FR-004`; `NFR-003` | `AC-002`, `AC-004`, `AC-035` | `Proposed` |
| `UC-003` View and navigate the hierarchical document tree | 1. Hierarchical Document Work | `ACT-1` | `FR-003`; `NFR-002`, `NFR-003` | `AC-003`, `AC-034`, `AC-035` | `Proposed` |
| `UC-004` Add a node at root or beneath a parent | 1. Hierarchical Document Work | `ACT-1` | `FR-005`; `NFR-003` | `AC-005`, `AC-035` | `Approved` |
| `UC-005` Edit a node's plain-text body content | 1. Hierarchical Document Work | `ACT-1` | `FR-006`; `NFR-003` | `AC-006`, `AC-035` | `Approved` |
| `UC-006` Rename a node's title | 1. Hierarchical Document Work | `ACT-1` | `FR-007`; `NFR-003` | `AC-007`, `AC-035` | `Approved` |
| `UC-007` Delete a node and its subtree | 1. Hierarchical Document Work | `ACT-1` | `FR-008`; `NFR-003` | `AC-008`, `AC-035` | `Approved` |
| `UC-008` Move a node to a different parent | 1. Hierarchical Document Work | `ACT-1` | `FR-009`; `NFR-002`, `NFR-003` | `AC-009`, `AC-034`, `AC-035` | `Proposed` |
| `UC-009` Reorder a node among its siblings | 1. Hierarchical Document Work | `ACT-1` | `FR-010`; `NFR-002`, `NFR-003` | `AC-010`, `AC-034`, `AC-035` | `Proposed` |
| `UC-010` Author and restructure a document offline | 2. Offline & Local-First Resilience | `ACT-1`, `ACT-3` | `FR-011`, `FR-012`; `NFR-003` | `AC-011`, `AC-012`, `AC-035` | `Proposed` |
| `UC-011` Reopen persisted documents and review state after restart | 2. Offline & Local-First Resilience | `ACT-1`, `ACT-3` | `FR-002`, `FR-012`, `FR-014`; `NFR-003`, `NFR-004` | `AC-002`, `AC-012`, `AC-014`, `AC-035`, `AC-036` | `Proposed` |
| `UC-012` Detect unavailable peer or LAN connectivity without blocking editing | 2. Offline & Local-First Resilience | `ACT-1`, `ACT-4` | `FR-013`; `NFR-003`, `NFR-010` | `AC-013`, `AC-035`, `AC-042` | `Proposed` |
| `UC-013` Resume synchronization after connectivity returns | 2. Offline & Local-First Resilience | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `FR-013`, `FR-019`, `FR-020`; `NFR-004` | `AC-013`, `AC-019`, `AC-020`, `AC-036` | `Proposed` |
| `UC-014` Recover from an interrupted synchronization transfer | 2. Offline & Local-First Resilience | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `FR-020`; `NFR-004` | `AC-020`, `AC-036` | `Proposed` |
| `UC-015` Handle local storage failure safely without corruption | 2. Offline & Local-First Resilience | `ACT-1`, `ACT-3` | `FR-014`; `NFR-004`, `NFR-010` | `AC-014`, `AC-036`, `AC-042` | `Proposed` |
| `UC-016` Configure local display name and peer identity | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-3` | `FR-015`; `NFR-007` | `AC-015`, `AC-039` | `Proposed` |
| `UC-017` Discover peers on LAN via optional mDNS | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-2`, `ACT-4` | `FR-017` | `AC-017` | `Proposed` |
| `UC-018` Connect directly to a peer via manual IP and port | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-2`, `ACT-4` | `FR-016`; `NFR-009` | `AC-016`, `AC-041` | `Proposed` |
| `UC-019` Browse and pull a session-shared document from a connected LAN peer | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `FR-004`, `FR-018`, `FR-024` | `AC-004`, `AC-018`, `AC-024` | `Proposed` |
| `UC-020` Trigger an on-demand synchronization session | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `FR-019`; `NFR-009`, `NFR-010` | `AC-019`, `AC-041`, `AC-042` | `Proposed` |
| `UC-021` Converge concurrent plain-text edits across offline replicas | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-2`, `ACT-5` | `FR-021`; `NFR-001` | `AC-021`, `AC-033` | `Approved` |
| `UC-022` Resolve concurrent move cycles deterministically during projection | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-2`, `ACT-5` | `FR-022`; `NFR-001`, `NFR-002` | `AC-022`, `AC-033`, `AC-034` | `Proposed` |
| `UC-023` Rescue a concurrently added or moved child under a deleted parent | 3. Peer Sync & Structural Convergence | `ACT-1`, `ACT-2`, `ACT-5` | `FR-023`; `NFR-001`, `NFR-002` | `AC-023`, `AC-033`, `AC-034` | `Proposed` |
| `UC-024` Attach an optional rationale note to a recent local edit batch | 4. Review, `last-seen` & Attribution | `ACT-1`, `ACT-3` | `FR-011`, `FR-026`; `NFR-003`, `NFR-007` | `AC-011`, `AC-026`, `AC-035`, `AC-039` | `Proposed` |
| `UC-025` View unreviewed remote changes since local `last-seen` checkpoint | 4. Review, `last-seen` & Attribution | `ACT-1`, `ACT-3` | `FR-024`, `FR-025`, `FR-027`; `NFR-003`, `NFR-012` | `AC-024`, `AC-025`, `AC-027`, `AC-035`, `AC-044` | `Proposed` |
| `UC-026` Inspect semantic diff details for add, delete, rename, edit, and move | 4. Review, `last-seen` & Attribution | `ACT-1` | `FR-027`; `NFR-003`, `NFR-006`, `NFR-012` | `AC-027`, `AC-035`, `AC-038`, `AC-044` | `Proposed` |
| `UC-027` Inspect old and new tree paths for a moved node | 4. Review, `last-seen` & Attribution | `ACT-1` | `FR-027`; `NFR-003`, `NFR-006` | `AC-027`, `AC-035`, `AC-038` | `Proposed` |
| `UC-028` Inspect author attribution and optional rationale note | 4. Review, `last-seen` & Attribution | `ACT-1`, `ACT-2` | `FR-015`, `FR-026`, `FR-028`; `NFR-003`, `NFR-007`, `NFR-012` | `AC-015`, `AC-026`, `AC-028`, `AC-035`, `AC-039`, `AC-044` | `Proposed` |
| `UC-029` Inspect compound or multi-author conflicting changes on a node | 4. Review, `last-seen` & Attribution | `ACT-1`, `ACT-2` | `FR-023`, `FR-025`, `FR-028`; `NFR-003`, `NFR-006`, `NFR-007` | `AC-023`, `AC-025`, `AC-028`, `AC-035`, `AC-038`, `AC-039` | `Proposed` |
| `UC-030` Navigate from a digest entry to the affected node or tombstoned context | 4. Review, `last-seen` & Attribution | `ACT-1` | `FR-029`; `NFR-003` | `AC-029`, `AC-035` | `Proposed` |
| `UC-031` Mark reviewed changes to advance local `last-seen` to the reviewed snapshot | 4. Review, `last-seen` & Attribution | `ACT-1`, `ACT-3` | `FR-024`, `FR-030`; `NFR-003` | `AC-024`, `AC-030`, `AC-035` | `Proposed` |
| `UC-032` Preserve mid-review newly arrived changes as unreviewed after advancing `last-seen` | 4. Review, `last-seen` & Attribution | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `FR-030`; `NFR-003` | `AC-030`, `AC-035` | `Proposed` |
| `UC-033` Export a local document to a portable `.weft` backup file | 5. Data Portability & Evaluation Support | `ACT-1`, `ACT-3` | `FR-031` | `AC-031` | `Proposed` |
| `UC-034` Import or restore a document from a local `.weft` backup file | 5. Data Portability & Evaluation Support | `ACT-1`, `ACT-3` | `FR-031` | `AC-031` | `Proposed` |
| `UC-035` Toggle Silent-Merge Study Mode for controlled usability evaluation | 5. Data Portability & Evaluation Support | `ACT-1`, `ACT-5` | `FR-031`; `NFR-012` | `AC-031`, `AC-044` | `Proposed` |
| `UC-036` Execute reproducible convergence, benchmark, and diff-accuracy suites | 5. Data Portability & Evaluation Support | `ACT-5` | `FR-032`; `NFR-001`, `NFR-002`, `NFR-005`, `NFR-006`, `NFR-008`, `NFR-011` | `AC-032`, `AC-033`, `AC-034`, `AC-037`, `AC-038`, `AC-040`, `AC-043` | `Proposed` |

---

## 4. Consistency & Scope Audit Summary

### 4.1 Verified Stage 0–2 Artifact Counts (`Confirmed`)

| Artifact Class | Canonical Location | Verified Count | Breakdown & Coverage Result |
|---|---|---|---|
| **Project Objectives** | [[Project-Charter]] | **7** (`OBJ-1`..`OBJ-7`) | **0 uncovered objectives** (7/7 covered across Stage 1–2 artifacts and evaluation targets) |
| **System Actors** | [[Stakeholders-and-Actors]] | **5** (`ACT-1`..`ACT-5`) | **0 unused actors** (`ACT-1`: 35 UCs, `ACT-2`: 12 UCs, `ACT-3`: 16 UCs, `ACT-4`: 8 UCs, `ACT-5`: 5 UCs; exact match with [[Use-Case-Diagram]]) |
| **Use Cases** | [[Use-Case-Catalogue]] | **36** (`UC-001`..`UC-036`) | Exceeds `>= 30` target without padding; 5 `Approved`, 31 `Proposed`; all 36 contain all 12 mandatory sections and link to FR/NFR + AC |
| **Functional Requirements** | [[Functional-Requirements]] | **32** (`FR-001`..`FR-032`) | **0 orphaned FRs**; `Must`: 25, `Should`: 6, `Could`: 1; `MVP`: 24, `Evaluation / Extended`: 8; `Approved`: 10, `Proposed`: 22 |
| **Non-Functional Requirements** | [[Non-Functional-Requirements]] | **12** (`NFR-001`..`NFR-012`) | **0 orphaned NFRs**; `Must`: 9, `Should`: 3, `Could`: 0; `MVP`: 7, `Evaluation / Extended`: 5; `Approved`: 4, `Proposed`: 8 |
| **Acceptance Criteria** | [[Acceptance-Criteria]] | **44** (`AC-001`..`AC-044`) | **0 orphaned ACs**; `AC-001`..`AC-032` map 1:1 to `FR-001`..`FR-032`; `AC-033`..`AC-044` map 1:1 to `NFR-001`..`NFR-012` |

### 4.2 Cross-Reference & Scope Hygiene Findings (`Confirmed`)

1. **Zero Orphaned or Dangling Identifiers:** Bidirectional verification confirms 100% parity between `FR-001`..`FR-032` <-> `UC-001`..`UC-036`, `NFR-001`..`NFR-012` <-> `UC-001`..`UC-036` (including `NFR-003`'s range `UC-001`..`UC-012`, `UC-024`..`UC-032`), and `AC-001`..`AC-044` -> `FR/NFR` & `UC`.
2. **Stage 0–2 Identifier Harmonization:** Harmonized legacy two-digit UC prefix notation in [[Documentation-Conventions]] to canonical three-digit `UC-001..` (`UC-001`..`UC-036`) and synchronized `OQ-01..OQ-08` and Stage 2 links in [[00-Home]].
3. **Zero Out-of-Scope Leaks:** Automated scans confirm zero occurrences of excluded capabilities from [[Scope-and-Boundaries]] and [[Requirements-Overview]] §5 (`cloud relay`, `user account`, `selective revert`, `infer why`, `pre-merge gate`) inside [[Functional-Requirements]] or [[Use-Case-Catalogue]], and zero `Admin`/`Auth` actors in [[Use-Case-Diagram]].
4. **Testability & Non-Fabrication Guard:** Zero unqualified vague adjectives (`fast`, `seamless`, `user-friendly`, `efficient`, `secure`) appear in `FR-001`..`FR-032`, and zero arbitrary numeric latency/throughput pass thresholds are invented ahead of `criterion` characterization (`NFR-005`, `ASM-01`).
5. **Vault Wikilink Integrity:** Every internal Obsidian wikilink across `docs/00-*`, `docs/01-*`, and `docs/02-*` resolves cleanly against existing `.md` notes inside `docs/`.

### 4.3 Handoff to Stage 3 Architecture & ADRs (`Proposed` Open Questions)

All remaining `Proposed` requirements and assumptions feed explicitly into Stage 3 Architecture Decision Records and downstream evaluation gates in [[Open-Questions-and-Assumptions]]:

| Open Item | Affected Requirements & UCs | Target Resolution Stage / Artifact |
|---|---|---|
| `OQ-01` (Move-tree cycle tie-breaking & delete-vs-child rescue) | `FR-022`, `FR-023`, `NFR-002`; `UC-022`, `UC-023` | Stage 3 Move-Tree Projection Spike & ADR |
| `OQ-02` (Automerge `v0.12.0` rationale-batch metadata schema) | `FR-011`, `FR-026`; `UC-010`, `UC-024`, `UC-028` | Stage 3 Rationale ADR |
| `OQ-03` (Local persistence backend & crash-safe flush order) | `FR-002`, `FR-012`, `FR-014`, `FR-020`, `NFR-004`; `UC-002`, `UC-010`..`UC-015`, `UC-031` | Stage 3 Persistence ADR |
| `OQ-04` (Fractional `order_key` & sibling tie-breaking) | `FR-010`, `NFR-002`; `UC-009` | Stage 3 Data-Model ADR |
| `OQ-05` (University ethics approval & BIT304 report template) | `NFR-012`; `UC-035`, `AC-044` | Supervisor / Ethics Clearance prior to Stage 5–7 human study |
| `OQ-06` (Pinned `Cargo.lock` & `pnpm-lock.yaml` dependency versions) | `NFR-011`; `UC-036`, `AC-043` | Stage 3 / Stage 6 workspace lockfile setup |
| `OQ-07` (`automerge v0.12.0` `ActorId` vs. `Author` binding) | `FR-015`, `FR-025`, `FR-028`, `NFR-007`; `UC-016`, `UC-025`, `UC-028`, `UC-029` | Stage 3 Identity & Attribution ADR |
| `OQ-08` (Compound semantic diff facet aggregation & F1 scoring) | `FR-027`, `FR-028`, `NFR-006`; `UC-026`..`UC-029` | Stage 3 Semantic Diff ADR |

**Stage 0–2 Exit Verdict:** `Confirmed` complete across `docs/00-Home.md`, `docs/00-project/`, `docs/01-research/`, and `docs/02-requirements/`. **Ready for Stage 3 Architecture & ADRs.**
