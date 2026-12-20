---
title: Requirements Traceability Matrix
status: Proposed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-2
  - stage-5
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
  - "[[Architecture-Overview]]"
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
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Definition-of-Done]]"
  - "[[Test-Strategy]]"
  - "[[Correctness-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Usability-Study-Plan]]"
  - "[[Evaluation-Results]]"
---

# Requirements Traceability Matrix

> **Status:** `Proposed` (Stage 0–5 baseline counts, bidirectional parity checks, `ADR-0001`..`ADR-0010` mappings, `WBS-0`..`WBS-7` / `M0`..`M7c` bindings (including Stage 6d `WBS-5.6` / `M7a.1` and Stage 6e `WBS-5.7` / `M7a.2`), and `TEST-001`..`TEST-059` verification mappings are `Confirmed` by automated cross-reference audit; forward bindings to `Proposed` requirements, Stage 6 product code `WBS-5.1`–`WBS-5.7`, unresolved `OQ-05` / `OQ-06` gates, and Stage 7 execution in [[Evaluation-Results]] remain `Proposed` / `Pending Stage 7 Execution`.)

This matrix anchors Weft's Stage 0–5 engineering baseline (`OBJ-2`), linking every approved project objective (`OBJ-1`..`OBJ-7`) from [[Project-Charter]] through canonical actors (`ACT-1`..`ACT-5`), actor-goal use cases (`UC-001`..`UC-042`), atomic requirements (`FR-001`..`FR-036`, `NFR-001`..`NFR-012`), acceptance criteria (`AC-001`..`AC-051`), architecture/ADRs (`ADR-0002`..`ADR-0010`), and verification protocols (`TEST-001`..`TEST-059`) to Stage 7 evaluation evidence. Stage 6d (`2026-12-17`) added `FR-033`, `FR-034`, `UC-037`..`UC-039`, `AC-045`..`AC-047`, `ADR-0009` and `TEST-049`..`TEST-053`. Stage 6e (`2026-12-21`) amended `FR-006`, `UC-005` and `AC-006` and added `FR-035`, `FR-036`, `UC-040`..`UC-042`, `AC-048`..`AC-051`, `ADR-0010` and `TEST-054`..`TEST-059`.

```mermaid
flowchart LR
  OBJ["Objectives (OBJ-1..OBJ-7)"] --> ACT["Actors (ACT-1..ACT-5)"]
  ACT --> UC["Use Cases (UC-001..UC-042)"]
  UC --> REQ["Requirements (FR-001..036 / NFR-001..012)"]
  REQ --> AC["Acceptance Criteria (AC-001..AC-051)"]
  AC --> ADR["Architecture and ADRs (ADR-0002..ADR-0010)"]
  ADR --> VER["Tests and Protocols (TEST-001..TEST-059)"]
  VER --> EV["Evaluation Results (Pending Stage 7 Execution)"]
```

*Figure 1: End-to-end Stage 0–7 traceability chain linking requirements and acceptance criteria through Stage 3 ADRs and Stage 5 verification protocols to Stage 7 empirical execution.*

---

## 1. Objective-to-Use-Case & Requirement Coverage (`OBJ-1`..`OBJ-7`)

Every approved objective in [[Project-Charter]] maps explicitly to project stakeholders/actors, Stage 1–2 deliverables, requirements, and target evaluation evidence:

| Objective ID | Objective Summary ([[Project-Charter]]) | Stakeholders & Actors | Covered Use Cases | Covered FRs & NFRs | Verification & Evaluation Evidence |
|---|---|---|---|---|---|
| **OBJ-1** | Review existing literature & related systems on CRDTs, local-first software, and collaborative change tracking; identify the gap Weft addresses. | FYP Team, Supervisor & Examiners; indirect `ACT-1`, `ACT-3`, `ACT-4` | Informs entire Stage 2 catalogue; directly anchors privacy/local-first expectations in `UC-012`, `UC-015`, `UC-020` | Stage 1 gap basis for `FR-001`..`FR-032`; directly linked to `NFR-010` | **Stage 1 (`Confirmed`):** [[Research-Plan]], [[Source-Register]] (`SRC-01`–`SRC-28`, `2026-12-09`), [[Literature-Review]], [[Related-Systems-Review]] Problem-Gap Statement. **Stage 5–7 (`Proposed`):** [[Test-Strategy]] (`TEST-042`, `AC-042` static endpoint & log-redaction audit), [[Evaluation-Results]]. |
| **OBJ-2** | Specify requirements (>= 30 use cases) and design a layered architecture with a UI-independent Rust core and Tauri desktop client. | FYP Team, Supervisor & Examiners; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4`, `ACT-5` | All `UC-001`..`UC-042` (42 UCs); directly exercises `FR-004`/`FR-032`/`NFR-008`/`NFR-009` in `UC-001`, `UC-002`, `UC-018`, `UC-019`, `UC-020`, `UC-036` | `FR-004`, `FR-032`; `NFR-008`, `NFR-009` (plus requirements suite `FR-001`..`FR-036`, `NFR-001`..`NFR-012`) | **Stage 2–4 (`Confirmed` artifacts; `Proposed` specs):** 42-UC catalogue (`UC-001`..`UC-042`), [[Use-Case-Diagram]], this RTM, [[Architecture-Overview]], [[System-Context]], [[Component-Design]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Work-Breakdown-Structure]], [[Definition-of-Done]]. **Stage 5–7 (`Proposed`):** `TEST-004`, `TEST-032`, `TEST-040`, `TEST-041` (`cargo tree -p weft-core` zero-Tauri check, `cargo test -p weft-eval`, cross-OS Windows/macOS/Linux matrix) -> [[Evaluation-Results]]. |
| **OBJ-3** | Design a data model for hierarchical documents on Automerge supporting structural operations (`add`/`create`, `edit`, `rename`, `delete`, `move`). | FYP Team; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4`, `ACT-5` | `UC-001`..`UC-015`, `UC-021`..`UC-032`, `UC-036`, `UC-040`, `UC-041` | `FR-001`..`FR-003`, `FR-005`..`FR-014`, `FR-021`..`FR-023`, `FR-035`; `NFR-001`..`NFR-004` | **Stage 3 (`Proposed` / Spike-Validated):** [[Data-Model]], [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[ADR-0005-Local-Persistence-and-Crash-Recovery]], and `spikes/move-tree-spike/` (`5/5` tests incl. 256-case `proptest`). **Stage 5–7 (`Proposed`):** `TEST-001`..`TEST-003`, `TEST-005`..`TEST-014`, `TEST-021`..`TEST-023`, `TEST-033`..`TEST-036`, `TEST-046`, `TEST-048` in [[Test-Strategy]] & [[Correctness-Evaluation]] -> [[Evaluation-Results]]. |
| **OBJ-4** | Implement the synchronization and review layer, including per-user `last-seen` state, attributed change digests, and semantic tree diff. | FYP Team; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4`, `ACT-5` | `UC-001`..`UC-020`, `UC-023`..`UC-032`, `UC-037`..`UC-039`, `UC-042` | `FR-002`, `FR-008`, `FR-012`, `FR-014`, `FR-015`..`FR-020`, `FR-023`, `FR-024`..`FR-030`, `FR-033`, `FR-034`, `FR-036`; `NFR-003`, `NFR-004`, `NFR-007`, `NFR-010` | **Stage 3 (`Proposed` / Spike-Validated):** [[Synchronization-Design]], [[Review-and-Semantic-Diff-Design]], [[Identity-and-Attribution]], [[Persistence-and-Transport]], [[ADR-0004-Rationale-Batch-Metadata-Schema]], [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]], [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]. **Stage 5–7 (`Proposed`):** `TEST-015`..`TEST-020`, `TEST-024`..`TEST-030`, `TEST-039`, `TEST-042`, `TEST-045`..`TEST-053`, `TEST-057` in [[Test-Strategy]] -> [[Evaluation-Results]]. |
| **OBJ-5** | Evaluate the system for correctness (convergence under random offline edits), performance (sync time, memory, storage growth), and diff accuracy. | FYP Team, Supervisor & Examiners; `ACT-1`, `ACT-2`, `ACT-5` | `UC-003`, `UC-008`, `UC-009`, `UC-021`, `UC-022`, `UC-023`, `UC-026`, `UC-027`, `UC-029`, `UC-036` | `FR-021`, `FR-022`, `FR-032`; `NFR-001`, `NFR-002`, `NFR-005`, `NFR-006`, `NFR-011` | **Stage 5 Protocols (`Proposed`):** [[Correctness-Evaluation]] (`TEST-033`, `TEST-034`), [[Performance-Evaluation]] (`TEST-037`, `50/500/2,000` × `100/1,000/10,000`), [[Diff-Accuracy-Evaluation]] (`TEST-038`, multi-label micro-F1 oracle), [[Test-Strategy]] (`TEST-032`, `TEST-043`). **Stage 7 (`Pending Stage 7 Execution`):** [[Evaluation-Results]]. |
| **OBJ-6** | Evaluate usability through a small user study comparing change-identification speed and accuracy against a conventional approach. | Usability Volunteers (~8–12, ethics-gated), Supervisor & Examiners, FYP Team; `ACT-1`, `ACT-3`, `ACT-5` | `UC-025`, `UC-026`, `UC-028`, `UC-033`, `UC-034`, `UC-035` | `FR-031`; `NFR-012` | **Stage 5 Protocol (`Proposed`, ethics-gated on `OQ-05`):** [[Usability-Study-Plan]] (`TEST-031` offline mode check + `TEST-044` counterbalanced `Review` vs. `SilentMerge` timing, `what`/`where`/`who`/`why` accuracy, SUS, and debrief). **Stage 7 (`Pending Stage 7 Execution`):** [[Evaluation-Results]]. |
| **OBJ-7** | Document findings, limitations, and design trade-offs of the approach. | FYP Team, Supervisor & Examiners; `ACT-1`, `ACT-2`, `ACT-3`, `ACT-5` | `UC-016`, `UC-024`, `UC-028`, `UC-029`, `UC-036` | `FR-028`; `NFR-007`, `NFR-011` (plus trust/scale/ethics constraints in [[Open-Questions-and-Assumptions]] & [[Risk-Register]]) | **Stage 3–5 Foundations (`Proposed`):** Unauthenticated LAN trust bounds in [[Identity-and-Attribution]], sample limitations in [[Usability-Study-Plan]], ambiguity taxonomy in [[Diff-Accuracy-Evaluation]], and `TEST-039`/`TEST-043`. **Stage 7 (`Pending Stage 7 Execution`):** `WBS-7.1`–`WBS-7.2` in [[Evaluation-Results]] & BIT304 final report (`OQ-05`). |

---

## 2. Full Forward Traceability Matrix (`FR-001`..`FR-036` & `NFR-001`..`NFR-012`)

Every requirement in [[Functional-Requirements]] and [[Non-Functional-Requirements]] traces strictly to upstream objectives/actors/use cases and downstream acceptance criteria, verification tests, and evaluation evidence.

### 2.1 Functional Requirements Forward Traceability (`FR-001`..`FR-036`)

> **Actor note:** For FRs whose statements name only primary or infrastructure actors, the `Actors` column records the exact union of participating `ACT-*` values from the FR specification and its linked use cases in [[Use-Case-Catalogue]].

| ID & Name | Status / Priority / Tier | Objectives (`OBJ-*`) | Actors (`ACT-*`) | Use Cases (`UC-*`) | Acceptance Criteria (`AC-*`) | Architecture & ADRs (`Stage 3`) | Planned Verification / Test (`Stage 5–6`) | Evaluation Evidence (`Stage 7 Target`) |
|---|---|---|---|---|---|---|---|---|
| **FR-001:** Create Local Hierarchical Document | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1`, `ACT-3` | `UC-001` | `AC-001` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[Data-Model]] | [[Test-Strategy]]: `TEST-001` (`weft-core` doc-init + UI smoke) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.5`) |
| **FR-002:** Open Existing Local Document | `Proposed` (`OQ-03`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-002`, `UC-011` | `AC-002` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-002` (`weft-core` reload + UI smoke) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.5`) |
| **FR-003:** View and Navigate Hierarchical Document Tree | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-003` | `AC-003` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[Data-Model]] | [[Test-Strategy]]: `TEST-003` (`project_tree` + UI interaction) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.5`) |
| **FR-004:** Multi-Document Workspace Isolation by `DocumentId` | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-2` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-001`, `UC-002`, `UC-019` | `AC-004` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-004` (`weft-core`/`weft-sync` isolation) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.3`) |
| **FR-005:** Add Node at Root or Beneath Parent | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-004` | `AC-005` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[Data-Model]] | [[Test-Strategy]]: `TEST-005` (`weft-core` root/child `add_node`) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-006:** Edit Node Body Text via Automerge `Text` (amended Stage 6e) | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-005` | `AC-006` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[Data-Model]], [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] | [[Test-Strategy]]: `TEST-006` (`weft-core` `Text` splice), `TEST-054` (TipTap body editor) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-007:** Rename Node Title | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-006` | `AC-007` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[Data-Model]] | [[Test-Strategy]]: `TEST-007` (`weft-core` `rename_node`) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-008:** Delete Node and Subtree via Tombstone | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1` | `UC-007` | `AC-008` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[Data-Model]] | [[Test-Strategy]]: `TEST-008`, `TEST-046` (tombstone cascade & boundary) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-009:** Move Node to Different Parent | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1` | `UC-008` | `AC-009` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[Data-Model]] | [[Test-Strategy]]: `TEST-009` (`move_node` & local cycle guard) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-010:** Reorder Sibling Nodes via Fractional `order_key` | `Proposed` (`OQ-04`) / `Should` / `Evaluation / Extended` | `OBJ-3` | `ACT-1` | `UC-009` | `AC-010` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[Data-Model]] | [[Test-Strategy]]: `TEST-010`, `TEST-048` (`reorder_node` & tied-run) | [[Correctness-Evaluation]], [[Performance-Evaluation]], [[Evaluation-Results]] |
| **FR-011:** Continuous Debounced Auto-Commit | `Proposed` (`OQ-02`) / `Must` / `MVP` | `OBJ-3` | `ACT-1`, `ACT-3` | `UC-010`, `UC-024` | `AC-011` | [[ADR-0004-Rationale-Batch-Metadata-Schema]], [[Data-Model]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-011` (debounce commit & flush) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.5`) |
| **FR-012:** Local Persistence Outside Network Dependency | `Proposed` (`OQ-03`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-010`, `UC-011` | `AC-012` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-012` (offline store & raw CRDT audit) | [[Evaluation-Results]] (`WBS-5.1`) |
| **FR-013:** Non-Blocking Offline Peer Detection | `Approved` / `Must` / `MVP` | `OBJ-3` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-012`, `UC-013` | `AC-013` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Synchronization-Design]] | [[Test-Strategy]]: `TEST-013`, `TEST-046` (timeout & lock-free concurrency) | [[Evaluation-Results]] (`WBS-5.3`, `WBS-5.5`) |
| **FR-014:** Safe Restart Reload and Storage-Error Recovery | `Proposed` (`OQ-03`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-011`, `UC-015` | `AC-014` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-014` (atomic write fault injection) | [[Evaluation-Results]] (`WBS-5.1`) |
| **FR-015:** Local `display_name` and `ActorId` Identity Configuration | `Proposed` (`OQ-07`) / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-016`, `UC-028` | `AC-015` | [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[Identity-and-Attribution]] | [[Test-Strategy]]: `TEST-015` (profile & `actors` map upsert) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.4`) |
| **FR-016:** Direct LAN Peer Connection via Manual `IP:port` | `Approved` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-4` | `UC-018` | `AC-016` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Synchronization-Design]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-016` (`LanSyncServer`/`LanSyncClient` `IP:port`) | [[Evaluation-Results]] (`WBS-5.3`, `WBS-6.4`) |
| **FR-017:** Optional mDNS LAN Peer Discovery | `Proposed` / `Could` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-4` | `UC-017` | `AC-017` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-017` (`MdnsDiscovery` toggle & fallback) | [[Evaluation-Results]] (`WBS-5.3`, `WBS-6.4`) |
| **FR-018:** Session-Shared Document Catalog Exchange and Initial Pull | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-019` | `AC-018` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Synchronization-Design]] | [[Test-Strategy]]: `TEST-018` (catalog privacy & initial pull) | [[Evaluation-Results]] (`WBS-5.3`) |
| **FR-019:** On-Demand Automerge `sync::State` Exchange and Convergence | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-013`, `UC-020` | `AC-019` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Synchronization-Design]] | [[Test-Strategy]]: `TEST-019`, `TEST-046`, `TEST-047` (sync convergence & wire turns) | [[Performance-Evaluation]], [[Evaluation-Results]] |
| **FR-020:** Interrupted Sync Transfer Persistence and Incremental Resume | `Proposed` (`OQ-03`) / `Should` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-013`, `UC-014` | `AC-020` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Synchronization-Design]] | [[Test-Strategy]]: `TEST-020`, `TEST-047` (mid-stream drop & corrupt cache resume) | [[Evaluation-Results]] (`WBS-5.3`) |
| **FR-021:** Deterministic `Text` and Title Convergence | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-1`, `ACT-2`, `ACT-5` | `UC-021` | `AC-021` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[Data-Model]] | [[Test-Strategy]]: `TEST-021` (`weft-core`/`weft-eval` convergence) | [[Correctness-Evaluation]], [[Evaluation-Results]] |
| **FR-022:** Deterministic Move-Cycle Resolution During Projection | `Proposed` (`OQ-01`) / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-1`, `ACT-2`, `ACT-5` | `UC-022` | `AC-022` | [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[Data-Model]] | [[Test-Strategy]]: `TEST-022` (cycle-break unit & `proptest`) | [[Correctness-Evaluation]], [[Evaluation-Results]] |
| **FR-023:** Concurrent Delete and Child Rescue with Conflict Flagging | `Proposed` (`OQ-01`) / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-5` | `UC-023`, `UC-029` | `AC-023` | [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Data-Model]] | [[Test-Strategy]]: `TEST-023` (delete-vs-child rescue & `Rescued` facet) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-024:** Local External `last_seen_heads` Tracking and First-Join Initialization | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-019`, `UC-025`, `UC-031` | `AC-024` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-024`, `TEST-045` (first-join init & isolation) | [[Evaluation-Results]] (`WBS-5.4`) |
| **FR-025:** Exclusion of Solo Self-Authored Edits from Catch-Up Backlog | `Proposed` (`OQ-07`) / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-025`, `UC-029` | `AC-025` | [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Identity-and-Attribution]] | [[Test-Strategy]]: `TEST-025`, `TEST-045` (solo-vs-concurrent filter) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-026:** Optional Rationale Note Checkpointing for Local Edit Batches | `Proposed` (`OQ-02`) / `Should` / `Evaluation / Extended` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-024`, `UC-028` | `AC-026` | [[ADR-0004-Rationale-Batch-Metadata-Schema]], [[Data-Model]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-026` (checkpoint `(start..end] ∩ Δ` & skip) | [[Diff-Accuracy-Evaluation]], [[Usability-Study-Plan]], [[Evaluation-Results]] |
| **FR-027:** Hybrid Semantic Diff Classification and Move-Path Context | `Proposed` (`OQ-08`) / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-3` | `UC-025`, `UC-026`, `UC-027` | `AC-027` | [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-027` (7 `SemanticFacet` classes & paths) | [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-028:** Honest Actor Attribution, Missing-Note Indicators, and Compound Conflict Flagging | `Proposed` (`OQ-07`, `OQ-08`) / `Must` / `MVP` | `OBJ-4`, `OBJ-7` | `ACT-1`, `ACT-2` | `UC-028`, `UC-029` | `AC-028` | [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Identity-and-Attribution]] | [[Test-Strategy]]: `TEST-028`, `TEST-045`, `TEST-048` (unknown/dup/compound/`Author`) | [[Correctness-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-029:** Digest-to-Node Navigation and Tombstoned Context Inspection | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1` | `UC-030` | `AC-029` | [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-029` (live nav + `TombstoneRecord` modal) | [[Usability-Study-Plan]], [[Evaluation-Results]] |
| **FR-030:** Snapshot-Locked "Mark Reviewed" Action | `Proposed` / `Must` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3`, `ACT-4` | `UC-031`, `UC-032` | `AC-030` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-030` (`target_heads` `H1` vs. `H2` lock) | [[Correctness-Evaluation]], [[Evaluation-Results]] |
| **FR-031:** Portable `.weft` Backup Export/Import and Silent-Merge Study Mode Toggle | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-6` | `ACT-1`, `ACT-3`, `ACT-5` | `UC-033`, `UC-034`, `UC-035` | `AC-031` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-031` (`.weft` v1 round-trip + `StudyMode` toggle) | [[Usability-Study-Plan]] (`OQ-05`), [[Evaluation-Results]] |
| **FR-032:** Headless Evaluation and Scenario Runner API in `weft-core` / `weft-eval` | `Proposed` / `Must` / `Evaluation / Extended` | `OBJ-2`, `OBJ-5` | `ACT-5` | `UC-036` | `AC-032` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Component-Design]] | [[Test-Strategy]]: `TEST-032` (`cargo test/bench -p weft-eval`) | [[Correctness-Evaluation]], [[Performance-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **FR-033:** Rename a Document as an Attributed, Synced Title Edit (Stage 6d) | `Proposed` / `Should` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-037`, `UC-038` | `AC-045`, `AC-046` | [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Data-Model]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-049`, `TEST-050`, `TEST-051`, `TEST-053` | [[Diff-Accuracy-Evaluation]] (Category G), [[Development-Log]] |
| **FR-034:** Delete a Document from This Computer Only (Stage 6d) | `Proposed` / `Should` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3`, `ACT-4` | `UC-039` | `AC-047` | [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]], [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[Persistence-and-Transport]], [[Synchronization-Design]] | [[Test-Strategy]]: `TEST-052`, `TEST-053` | [[Development-Log]] |
| **FR-035:** Format a Section Body with Native Automerge Rich Text (Stage 6e) | `Proposed` / `Should` / `MVP` | `OBJ-3` | `ACT-1`, `ACT-3` | `UC-040`, `UC-041` | `AC-048`, `AC-049`, `AC-050` | [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]], [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[Data-Model]], [[Component-Design]] | [[Test-Strategy]]: `TEST-055`, `TEST-056`, `TEST-058`, `TEST-059` | [[Correctness-Evaluation]], [[Development-Log]] |
| **FR-036:** Report Formatting Changes in the Review Digest as Part of `edit` (Stage 6e) | `Proposed` / `Should` / `MVP` | `OBJ-4` | `ACT-1`, `ACT-2`, `ACT-3` | `UC-042` | `AC-051` | [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-057`, `TEST-058` | [[Diff-Accuracy-Evaluation]] (Category H), [[Development-Log]] |

### 2.2 Non-Functional Requirements Forward Traceability (`NFR-001`..`NFR-012`)

| ID & Name | Status / Priority / Tier | Objectives (`OBJ-*`) | Actors (`ACT-*`) | Use Cases (`UC-*`) | Acceptance Criteria (`AC-*`) | Architecture & ADRs (`Stage 3`) | Planned Verification / Test (`Stage 5–6`) | Evaluation Evidence (`Stage 7 Target`) |
|---|---|---|---|---|---|---|---|---|
| **NFR-001:** Deterministic CRDT Convergence Under Arbitrary Sync Order | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-2`, `ACT-5` | `UC-021`, `UC-022`, `UC-023`, `UC-036` | `AC-033` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[Data-Model]] | [[Test-Strategy]]: `TEST-033` (`weft-eval` `proptest` convergence) | [[Correctness-Evaluation]], [[Evaluation-Results]] |
| **NFR-002:** Tree Structural Invariants | `Proposed` (`OQ-01`, `OQ-04`) / `Must` / `MVP` | `OBJ-3`, `OBJ-5` | `ACT-1`, `ACT-5` | `UC-003`, `UC-008`, `UC-009`, `UC-022`, `UC-023`, `UC-036` | `AC-034` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[Data-Model]] | [[Test-Strategy]]: `TEST-034` (`weft-eval` `proptest` 6 invariants) | [[Correctness-Evaluation]], [[Evaluation-Results]] |
| **NFR-003:** Offline Availability | `Approved` / `Must` / `MVP` | `OBJ-3`, `OBJ-4` | `ACT-1`, `ACT-3` | `UC-001`..`UC-012`, `UC-024`..`UC-032` | `AC-035` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Architecture-Overview]] | [[Test-Strategy]]: `TEST-035` (offline sandbox zero-network suite) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.4`) |
| **NFR-004:** Persistence Durability and Interrupted-Sync Recovery | `Proposed` (`OQ-03`) / `Should` / `Evaluation / Extended` | `OBJ-3`, `OBJ-4` | `ACT-3`, `ACT-4` | `UC-011`, `UC-013`, `UC-014`, `UC-015` | `AC-036` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-036`, `TEST-047` (crash-flush & socket-drop faults) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.3`) |
| **NFR-005:** Scalability and Graduated Performance Characterization | `Proposed` / `Must` / `Evaluation / Extended` | `OBJ-5` | `ACT-5` | `UC-036` | `AC-037` | [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Component-Design]] | [[Test-Strategy]]: `TEST-037` (3x3 `criterion` + RSS/disk probes) | [[Performance-Evaluation]], [[Evaluation-Results]] (`ASM-01`) |
| **NFR-006:** Semantic Diff Accuracy | `Proposed` (`OQ-08`) / `Must` / `MVP` | `OBJ-5` | `ACT-1`, `ACT-5` | `UC-026`, `UC-027`, `UC-029`, `UC-036` | `AC-038` | [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-038` (ground-truth multi-label F1 oracle) | [[Diff-Accuracy-Evaluation]], [[Evaluation-Results]] |
| **NFR-007:** Epistemic Honesty in Attribution and Rationale | `Proposed` (`OQ-07`) / `Must` / `MVP` | `OBJ-4`, `OBJ-7` | `ACT-1`, `ACT-2` | `UC-016`, `UC-024`, `UC-028`, `UC-029` | `AC-039` | [[ADR-0004-Rationale-Batch-Metadata-Schema]], [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[Identity-and-Attribution]] | [[Test-Strategy]]: `TEST-039`, `TEST-048` (adversarial attribution + UI audit) | [[Correctness-Evaluation]], [[Evaluation-Results]] (`ASM-02`) |
| **NFR-008:** Core/UI Architectural Separation | `Approved` / `Must` / `MVP` | `OBJ-2` | `ACT-5` | `UC-036` | `AC-040` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Architecture-Overview]], [[Component-Design]] | [[Test-Strategy]]: `TEST-040` (`cargo tree -p weft-core` + headless build) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.2`) |
| **NFR-009:** Cross-Platform Compatibility | `Approved` / `Should` / `Evaluation / Extended` | `OBJ-2` | `ACT-1`, `ACT-2`, `ACT-4` | `UC-018`, `UC-020` | `AC-041` | [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-041` (Win/macOS/Linux build & LAN matrix) | [[Evaluation-Results]] (`WBS-6.4`, `ASM-05`) |
| **NFR-010:** Local-First Privacy and Safe Diagnostics | `Proposed` / `Should` / `Evaluation / Extended` | `OBJ-1`, `OBJ-4` | `ACT-1`, `ACT-3`, `ACT-4` | `UC-012`, `UC-015`, `UC-020` | `AC-042` | [[ADR-0006-Identity-Attribution-and-Automerge-Author]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Architecture-Overview]], [[Persistence-and-Transport]] | [[Test-Strategy]]: `TEST-042` (outbound audit & log-redaction test) | [[Evaluation-Results]] (`WBS-5.1`, `WBS-5.3`) |
| **NFR-011:** Evaluation Reproducibility | `Proposed` (`OQ-06`) / `Must` / `MVP` | `OBJ-5`, `OBJ-7` | `ACT-5` | `UC-036` | `AC-043` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Component-Design]], [[Definition-of-Done]] | [[Test-Strategy]]: `TEST-043` (fixed-seed repeat + lockfile metadata) | [[Correctness-Evaluation]], [[Performance-Evaluation]], [[Evaluation-Results]] |
| **NFR-012:** Comparative Usability and Learnability | `Proposed` (`OQ-05`) / `Must` / `Evaluation / Extended` | `OBJ-6` | `ACT-1`, `ACT-5` | `UC-025`, `UC-026`, `UC-028`, `UC-035` | `AC-044` | [[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Review-and-Semantic-Diff-Design]] | [[Test-Strategy]]: `TEST-044` (ethics-gated counterbalanced study) | [[Usability-Study-Plan]] (`OQ-05`), [[Evaluation-Results]] |

---

## 3. Reverse Use-Case Traceability Index (`UC-001`..`UC-042`)

Every use case in [[Use-Case-Catalogue]] traces cleanly to canonical actors, requirements, acceptance criteria, and epistemic standing with zero dangling flows:

| Use Case | Domain | Actors (`ACT-*`) | Linked FRs & NFRs | Linked ACs | Status |
|---|---|---|---|---|---|
| `UC-001` Create a new local hierarchical document | 1. Hierarchical Document Work | `ACT-1`, `ACT-3` | `FR-001`, `FR-004`; `NFR-003` | `AC-001`, `AC-004`, `AC-035` | `Proposed` |
| `UC-002` Open an existing local document from workspace | 1. Hierarchical Document Work | `ACT-1`, `ACT-3` | `FR-002`, `FR-004`; `NFR-003` | `AC-002`, `AC-004`, `AC-035` | `Proposed` |
| `UC-003` View and navigate the hierarchical document tree | 1. Hierarchical Document Work | `ACT-1` | `FR-003`; `NFR-002`, `NFR-003` | `AC-003`, `AC-034`, `AC-035` | `Proposed` |
| `UC-004` Add a node at root or beneath a parent | 1. Hierarchical Document Work | `ACT-1` | `FR-005`; `NFR-003` | `AC-005`, `AC-035` | `Approved` |
| `UC-005` Edit a node's body text | 1. Hierarchical Document Work | `ACT-1` | `FR-006`; `NFR-003` | `AC-006`, `AC-035` | `Approved` |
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
| `UC-037` Rename a document | 6. Document Lifecycle Maintenance | `ACT-1`, `ACT-3` | `FR-033`; `NFR-001`, `NFR-007`, `NFR-010` | `AC-045` | `Proposed` |
| `UC-038` Review a peer's document rename | 6. Document Lifecycle Maintenance | `ACT-1`, `ACT-2`, `ACT-3` | `FR-033`, `FR-025`, `FR-028`, `FR-030`; `NFR-006`, `NFR-007` | `AC-046` | `Proposed` |
| `UC-039` Delete a document from this computer | 6. Document Lifecycle Maintenance | `ACT-1`, `ACT-3`, `ACT-4` | `FR-034`; `NFR-004`, `NFR-010` | `AC-047` | `Proposed` |
| `UC-040` Format text in a section body | 7. Rich Section Text | `ACT-1`, `ACT-3` | `FR-035`, `FR-006`, `FR-011`; `NFR-001`, `NFR-003`, `NFR-010` | `AC-048`, `AC-049` | `Proposed` |
| `UC-041` Add, edit, or open a link in a section body | 7. Rich Section Text | `ACT-1`, `ACT-3` | `FR-035`; `NFR-010` | `AC-050` | `Proposed` |
| `UC-042` Review a peer's formatting change | 7. Rich Section Text | `ACT-1`, `ACT-2`, `ACT-3` | `FR-036`, `FR-025`, `FR-027`, `FR-028`, `FR-030`; `NFR-006`, `NFR-007` | `AC-051` | `Proposed` |

---

## 4. Consistency & Scope Audit Summary

### 4.1 Verified Stage 0–5 Artifact Counts (`Confirmed`)

| Artifact Class | Canonical Location | Verified Count | Breakdown & Coverage Result |
|---|---|---|---|
| **Project Objectives** | [[Project-Charter]] | **7** (`OBJ-1`..`OBJ-7`) | **0 uncovered objectives** (7/7 covered across Stage 1–5 deliverables and Stage 7 targets) |
| **System Actors** | [[Stakeholders-and-Actors]] | **5** (`ACT-1`..`ACT-5`) | **0 unused actors** (`ACT-1`: 41 UCs, `ACT-2`: 14 UCs, `ACT-3`: 22 UCs, `ACT-4`: 9 UCs, `ACT-5`: 5 UCs; exact match with [[Use-Case-Diagram]]) |
| **Use Cases** | [[Use-Case-Catalogue]] | **42** (`UC-001`..`UC-042`) | Exceeds `>= 30` target without padding; 5 `Approved`, 37 `Proposed`; all 42 contain all 12 mandatory sections and link to FR/NFR + AC |
| **Functional Requirements** | [[Functional-Requirements]] | **36** (`FR-001`..`FR-036`) | **0 orphaned FRs**; `Must`: 25, `Should`: 10, `Could`: 1; `MVP`: 28, `Evaluation / Extended`: 8; `Approved`: 10, `Proposed`: 26; 100% bound to ADRs and `TEST-*` |
| **Non-Functional Requirements** | [[Non-Functional-Requirements]] | **12** (`NFR-001`..`NFR-012`) | **0 orphaned NFRs**; `Must`: 9, `Should`: 3, `Could`: 0; `MVP`: 7, `Evaluation / Extended`: 5; `Approved`: 4, `Proposed`: 8; 100% bound to ADRs and `TEST-*` |
| **Acceptance Criteria** | [[Acceptance-Criteria]] | **51** (`AC-001`..`AC-051`) | **0 orphaned ACs**; `AC-001`..`AC-032` map 1:1 to `FR-001`..`FR-032`; `AC-033`..`AC-044` map 1:1 to `NFR-001`..`NFR-012`; `AC-045`, `AC-046` verify `FR-033`, `AC-047` verifies `FR-034`, `AC-048`..`AC-050` verify `FR-035` and `AC-051` verifies `FR-036` |
| **Architecture Specs & ADRs** | [[Architecture-Overview]], [[Component-Design]] | **18** (8 core/subsystem + 10 ADRs) | `ADR-0001`–`ADR-0008` resolve `OQ-01`..`OQ-04`, `OQ-07`, `OQ-08`, and baseline crate pins (`OQ-06`); `ADR-0009` records the Stage 6d document lifecycle decisions; `ADR-0010` records the Stage 6e body editor and rich-text decisions; `ADR-0003`/`ADR-0004` spike-validated (`5/5` tests passing) |
| **Planning & Risk Artifacts** | [[Work-Breakdown-Structure]] | **4** (`WBS-0`..`WBS-7`, `M0`..`M7c` incl. `M7a.1` and `M7a.2`, `RISK-01`..`RISK-14`, DoD) | Vertical slices `WBS-5.1`–`WBS-5.7` and Stage 7 `WBS-6`–`WBS-7` fully gated by [[Definition-of-Done]] |
| **Verification & Evaluation Plans** | [[Test-Strategy]] | **6** (`TEST-001`..`TEST-059` + 5 protocols/templates) | 100% of `FR-001`..`FR-036`, `NFR-001`..`NFR-012`, and `AC-001`..`AC-051` bound to concrete `TEST-*` suites; [[Evaluation-Results]] explicitly `Pending Stage 7 Execution` |

### 4.2 Cross-Reference & Scope Hygiene Findings (`Confirmed`)

1. **Zero Orphaned or Dangling Identifiers:** Bidirectional verification confirms 100% parity between `FR-001`..`FR-036` <-> `UC-001`..`UC-042`, `NFR-001`..`NFR-012` <-> `UC-001`..`UC-042`, `AC-001`..`AC-051` -> `FR/NFR` & `UC`, `ADR-0002`..`ADR-0010` -> `FR/NFR`, and `TEST-001`..`TEST-059` -> `FR/NFR` & `AC`.
2. **Stage 0–5 Identifier Harmonization:** Harmonized three-digit `UC-001..`, four-digit `ADR-0001..`, `WBS-0..7`, `M0..M7`, `RISK-01..12`, and `TEST-001..` in [[Documentation-Conventions]] and synchronized [[00-Home]], [[Open-Questions-and-Assumptions]], and [[Change-Log]].
3. **Zero Out-of-Scope Leaks:** Automated scans confirm zero occurrences of excluded capabilities from [[Scope-and-Boundaries]] and [[Requirements-Overview]] §5 (`cloud relay`, `user account`, `selective revert`, `infer why`, `pre-merge gate`) inside [[Functional-Requirements]], [[Use-Case-Catalogue]], or Stage 3–5 specs, and zero `Admin`/`Auth` actors in [[Use-Case-Diagram]].
4. **Testability & Non-Fabrication Guard:** Zero unqualified vague adjectives (`fast`, `seamless`, `user-friendly`, `efficient`, `secure`) appear in `FR-001`..`FR-036`; zero arbitrary numeric latency/throughput pass thresholds are invented ahead of `criterion` characterization (`NFR-005`, `ASM-01`); zero calendar deadlines appear in [[Milestones-and-Roadmap]]; and [[Evaluation-Results]] holds zero fabricated Stage 7 measurements.
5. **Vault Wikilink Integrity:** Every internal Obsidian wikilink across `docs/00-*` through `docs/05-*` resolves cleanly against existing `.md` notes inside `docs/`.

### 4.3 Open-Question Resolution & Stage 6 Handoff (`Open-Questions-and-Assumptions`)

Stage 3 ADRs (`ADR-0002`..`ADR-0008`) and the Stage 3c move-tree spike (`spikes/move-tree-spike/`) resolved all architectural design questions (`OQ-01`..`OQ-04`, `OQ-07`, `OQ-08`), leaving two explicit governance/lockfile gates active for Stages 6–7:

| Open Item | Affected Requirements & Tests | Current Status & Stage 6–7 Gate |
|---|---|---|
| `OQ-01` (Move-tree cycle tie-breaking & child rescue) | `FR-022`, `FR-023`, `NFR-002`; `TEST-022`, `TEST-023`, `TEST-034` | `Proposed (Resolved in Stage 3 ADR; Spike-Validated)` via [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]] & `spikes/move-tree-spike/` |
| `OQ-02` (Automerge `v0.12.0` rationale-batch schema) | `FR-011`, `FR-026`; `TEST-011`, `TEST-026` | `Proposed (Resolved in Stage 3 ADR; Spike-Validated)` via [[ADR-0004-Rationale-Batch-Metadata-Schema]] & `spikes/move-tree-spike/` |
| `OQ-03` (Atomic file persistence & flush ordering) | `FR-002`, `FR-012`, `FR-014`, `FR-020`, `NFR-004`; `TEST-002`, `TEST-012`, `TEST-014`, `TEST-036` | `Proposed (Resolved in Stage 3 ADR)` via [[ADR-0005-Local-Persistence-and-Crash-Recovery]] & [[Persistence-and-Transport]] |
| `OQ-04` (Fractional `order_key` & sibling tie-breaking) | `FR-010`, `NFR-002`; `TEST-010`, `TEST-034`, `TEST-048` | `Proposed (Resolved in Stage 3 ADR)` via [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]] & [[Data-Model]] |
| `OQ-05` (University ethics approval & BIT304 report template) | `NFR-012`; `UC-035`, `AC-044`, `TEST-044` | `Open question` — Hard gate prior to human volunteer trials (`WBS-6.5`) and final report formatting (`WBS-7.2`) |
| `OQ-06` (Pinned `Cargo.lock` & `pnpm-lock.yaml` patch pins) | `NFR-011`; `UC-036`, `AC-043`, `TEST-043` | `Open question` — Baseline crates locked in [[ADR-0008-LAN-Transport-and-Frontend-Stack]]; exact lockfiles created at Stage 6 workspace init (`WBS-5.1`, `WBS-5.5`) |
| `OQ-07` (`automerge v0.12.0` `ActorId` vs. `Author` binding) | `FR-015`, `FR-025`, `FR-028`, `NFR-007`; `TEST-015`, `TEST-025`, `TEST-028`, `TEST-039`, `TEST-048` | `Proposed (Resolved in Stage 3 ADR)` via [[ADR-0006-Identity-Attribution-and-Automerge-Author]] & [[Identity-and-Attribution]] |
| `OQ-08` (Compound semantic diff facet aggregation & F1 scoring) | `FR-027`, `FR-028`, `NFR-006`; `TEST-027`, `TEST-038`, `TEST-045` | `Proposed (Resolved in Stage 3 ADR)` via [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] & [[Diff-Accuracy-Evaluation]] |

**Stage 0–5 Exit Verdict:** `Confirmed` complete across `docs/00-Home.md`, `docs/00-project/`, `docs/01-research/`, `docs/02-requirements/`, `docs/03-planning/`, `docs/04-architecture/`, and `docs/05-quality-and-evaluation/`. **Ready for Stage 6 Vertical-Slice Implementation (Plans 3–5).**
