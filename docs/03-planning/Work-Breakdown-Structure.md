---
title: Work Breakdown Structure
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-4
  - planning
  - wbs
  - vertical-slice
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[2026-12-09-weft-design]]"
  - "[[2026-12-09-stage-0-to-2-foundations-research-requirements]]"
  - "[[2026-12-09-stage-3-to-5-architecture-planning-evaluation]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Risk-Register]]"
  - "[[Definition-of-Done]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[2026-12-17-stage-6d-document-lifecycle]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[2026-12-21-stage-6e-prosemirror-editor]]"
  - "[[2026-12-21-stage-6f-live-collaboration]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Work Breakdown Structure

> **Status:** `Proposed` (Defines the hierarchical work breakdown `WBS-0`..`WBS-7` across Stages 0–7 and Plans 1–5; completed Stages 0–3 reflect verified vault deliverables while Stages 5–7 execution items remain `Proposed` pending implementation and Stage 7 evaluation.)

This Work Breakdown Structure decomposes Weft from initial repository setup (`WBS-0`) through research (`WBS-1`), requirements (`WBS-2`), architecture (`WBS-3`), planning (`WBS-4`), evaluation-protocol design and incremental vertical-slice product implementation (`WBS-5`), empirical and usability evaluation (`WBS-6`), and final synthesis (`WBS-7`).

---

## 1. Hierarchical WBS & Vertical-Slice Flow

```mermaid
flowchart TB
  ROOT["Weft FYP Delivery (WBS-0..WBS-7)"]
  ROOT --> W0["WBS-0: Stage 0 Baseline (Plan 1)"]
  ROOT --> W1["WBS-1: Stage 1 Research and API Validation (Plan 1)"]
  ROOT --> W2["WBS-2: Stage 2 Requirements and RTM (Plan 1)"]
  ROOT --> W3["WBS-3: Stage 3 Architecture, ADRs, and Spike (Plan 2)"]
  ROOT --> W4["WBS-4: Stage 4 Planning and Risk Management (Plan 2)"]
  ROOT --> W5["WBS-5: Stage 5 Protocols and Stage 6 Vertical Slices (Plans 2-5)"]
  ROOT --> W6["WBS-6: Stage 7a Technical and Usability Evaluation (Plan 5)"]
  ROOT --> W7["WBS-7: Stage 7b Synthesis and Final Report (Plan 5)"]

  W5 --> W50["WBS-5.0: Stage 5 Evaluation Protocols (Plan 2)"]
  W5 --> W51["WBS-5.1: weft-core Model and Atomic Store (Plan 3)"]
  W5 --> W52["WBS-5.2: weft-eval proptest Convergence (Plan 3)"]
  W5 --> W53["WBS-5.3: weft-sync LAN Transport (Plan 4)"]
  W5 --> W54["WBS-5.4: last_seen, Semantic Diff, and Rationale (Plans 3-4)"]
  W5 --> W55["WBS-5.5: Tauri Desktop UI via impeccable (Plan 5)"]
  W5 --> W56["WBS-5.6: Document Rename and Local Delete (Stage 6d)"]
  W5 --> W57["WBS-5.7: Section Body Editor and Rich Text (Stage 6e)"]
  W5 --> W58["WBS-5.8: Live Collaboration over LAN and Internet (Stage 6f)"]

  W50 --> W51
  W51 --> W52
  W51 --> W53
  W52 --> W54
  W53 --> W54
  W54 --> W55
  W55 --> W56
  W56 --> W57
  W57 --> W6
  W6 --> W7
```

*Figure 1: Hierarchical WBS structure and strict vertical-slice sequencing from pure Rust core (`WBS-5.1`–`WBS-5.4`) to desktop shell (`WBS-5.5`), empirical evaluation (`WBS-6`), and final reporting (`WBS-7`).*

---

## 2. Top-Level WBS Elements (`WBS-0`..`WBS-7`)

| WBS ID | Stage & Plan | Work Package | Primary Deliverables | Upstream Dependencies | Scope / Req Coverage | Completion Criterion |
|---|---|---|---|---|---|---|
| **WBS-0** | Stage 0 / Plan 1 | Repository Baseline & Vault Governance | `.gitignore`, `README.md`, [[00-Home]], `docs/00-project/*` ([[Project-Charter]], [[Scope-and-Boundaries]], [[Stakeholders-and-Actors]], [[Project-Glossary]], [[Documentation-Conventions]], [[Open-Questions-and-Assumptions]], [[Change-Log]], [[Repository-Baseline]], [[Project-Outline-Reference]]) | [[2026-12-09-weft-design]] | `OBJ-1`–`OBJ-7` foundation | Git baseline committed; `.obsidian/` vault rules enforced; all Stage 0 exit checks in [[00-Home]] pass. |
| **WBS-1** | Stage 1 / Plan 1 | Literature, Related Systems & Crate API Validation | [[Research-Plan]], [[Source-Register]] (`SRC-01`–`SRC-28`), [[Literature-Review]], [[Related-Systems-Review]] | `WBS-0` | `OBJ-1` | Every `SRC-*` verified via live search with `2026-12-09` access date; 6-system matrix and Problem-Gap Statement complete. |
| **WBS-2** | Stage 2 / Plan 1 | Requirements Engineering & Traceability | [[Requirements-Overview]], [[Functional-Requirements]] (`FR-001`..`FR-032`), [[Non-Functional-Requirements]] (`NFR-001`..`NFR-012`), [[Acceptance-Criteria]] (`AC-001`..`AC-044`), [[Use-Case-Catalogue]] (`UC-001`..`UC-036`), [[Use-Case-Diagram]], [[Requirements-Traceability-Matrix]] | `WBS-1` | `OBJ-2`, `FR-001`..`FR-032`, `NFR-001`..`NFR-012` | 36 distinct actor-goal use cases (`>= 30`), 0 orphan IDs, 0 out-of-scope leaks, and 100% valid wikilinks. |
| **WBS-3** | Stage 3 / Plan 2 | Layered Architecture, ADRs, Spike & Subsystem Specs | [[Architecture-Overview]], [[System-Context]], [[Component-Design]], `ADR-0001`..`ADR-0008` ([[ADR-0001-Template]] through [[ADR-0008-LAN-Transport-and-Frontend-Stack]]), `spikes/move-tree-spike/`, [[Data-Model]], [[Synchronization-Design]], [[Review-and-Semantic-Diff-Design]], [[Identity-and-Attribution]], [[Persistence-and-Transport]] | `WBS-2` | `OBJ-2`, `OBJ-3`, `OQ-01`..`OQ-04`, `OQ-07`, `OQ-08` | Core/UI boundary verified; all Stage 3 `OQ-*` items resolved in ADRs; spike passes deterministic tests + `>= 256` 3-replica `proptest` cases. |
| **WBS-4** | Stage 4 / Plan 2 | Project Planning & Risk Management | [[Work-Breakdown-Structure]], [[Milestones-and-Roadmap]], [[Risk-Register]] (`RISK-01`..`RISK-12`), [[Definition-of-Done]] | `WBS-3` | `OBJ-2`–`OBJ-7` governance | All Stage 4 docs pass zero-placeholder, zero-fabricated-date, complete `WBS-0..7` / `RISK-01..12`, and wikilink audits. |
| **WBS-5** | Stages 5a & 6 / Plans 2–5 | Evaluation Protocol Design & Vertical-Slice Implementation | Stage 5 evaluation suite (`WBS-5.0`) plus production Cargo + Tauri implementation (`WBS-5.1`..`WBS-5.5`) | `WBS-4` | `FR-001`..`FR-047`, `NFR-001`..`NFR-015` | All sub-packages (`WBS-5.0`..`WBS-5.8`) satisfy [[Definition-of-Done]] workspace checks and mapped `AC-001`..`AC-065`. |
| **WBS-6** | Stage 7a / Plan 5 | Empirical, Cross-OS & Usability Evaluation Execution | Headless `proptest`, graduated `criterion` benchmarks, diff-accuracy F1 run, Windows/macOS/Linux matrix, and ethics-gated usability study (`WBS-6.1`..`WBS-6.5`) | `WBS-5` (`WBS-6.5` also gated on `OQ-05`) | `OBJ-5`, `OBJ-6`, `NFR-001`, `NFR-005`, `NFR-006`, `NFR-009`, `NFR-012` | Reproducible outputs logged in [[Evaluation-Results]] with zero fabricated data and verified ethics clearance prior to `WBS-6.5`. |
| **WBS-7** | Stage 7b / Plan 5 | Synthesis, Limitations & BIT304 Final Report | Populated [[Evaluation-Results]], trade-off/limitation synthesis, and final BIT304 report submission package (`OQ-05` template) | `WBS-6` | `OBJ-7` | All `OBJ-1`..`OBJ-7` evidence linked in [[Requirements-Traceability-Matrix]]; honest trust/scope boundaries and study results reported. |

---

## 3. Detailed Decomposition of `WBS-5`, `WBS-6`, and `WBS-7`

### 3.1 `WBS-5` — Evaluation Protocols & Vertical-Slice Implementation

| Sub-WBS | Plan | Deliverable & Technical Scope | Key Interfaces & Requirements | Completion Criterion |
|---|---|---|---|---|
| **WBS-5.0** | Plan 2 (Task 6) | **Stage 5 Verification & Evaluation Protocols (`docs/05-quality-and-evaluation/`):** Author [[Test-Strategy]] (`TEST-*` mapped to every `FR-*`/`NFR-*`/`AC-*`), [[Correctness-Evaluation]], [[Performance-Evaluation]] (`50/500/2000` × `100/1000/10000`), [[Diff-Accuracy-Evaluation]], [[Usability-Study-Plan]] (`OQ-05` ethics gate), and [[Evaluation-Results]] (`Pending Stage 7 Execution`), plus sync vault indexes. | [[Acceptance-Criteria]], [[Requirements-Traceability-Matrix]], [[Open-Questions-and-Assumptions]] | Stage 0–5 vault audit passes with 100% `AC-001`..`AC-044` -> `TEST-*` coverage and zero fabricated benchmark/study figures. |
| **WBS-5.1** | Plan 3 | **`weft-core` Document Model, Projection & Persistence:** Initialize Cargo workspace and lock `Cargo.lock` (`OQ-06`). Implement `WeftDocument` flat `nodes` map, jittered fractional `order_key` ([[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]), `add`/`edit`/`rename`/`delete`/`move`/`reorder`, deterministic 3-phase `project_tree` ([[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]), `LocalProfile` & `actors` map ([[ADR-0006-Identity-Attribution-and-Automerge-Author]]), debounced auto-commit, `LocalStore` trait + `FsLocalStore` atomic write-temp-sync-rename + `.weft` archive (`ADR-0005`, [[Persistence-and-Transport]]), and privacy-safe redacted logging (`NFR-010`). | `FR-001`..`FR-015`, `FR-021`..`FR-023`, `FR-031` (`.weft`), `FR-032`, `NFR-002`, `NFR-003`, `NFR-004`, `NFR-008`, `NFR-010`, `NFR-011` | `cargo test -p weft-core` passes; `cargo clippy -p weft-core -- -D warnings` clean; `cargo tree -p weft-core` confirms zero Tauri/webview/WebSocket/mDNS crates. |
| **WBS-5.2** | Plan 3 | **`weft-eval` `proptest` Convergence & Invariant Harness:** Build headless multi-replica operation generators (concurrent `add`, `edit`, `rename`, `delete`, `move`, `reorder`, intermittent partitions), deterministic shrinking, fixed-seed logging, and assertions verifying identical canonical `ProjectedTree` convergence, acyclicity, child rescue, and order-key invariants, plus `criterion` and diff-F1 harness scaffolding. | `FR-032`, `NFR-001`, `NFR-002`, `NFR-008`, `AC-033`, `AC-034`, `AC-040` | `cargo test -p weft-eval` passes randomized multi-replica convergence suites with zero panics, zero cycles, and zero Tauri dependencies. |
| **WBS-5.3** | Plan 4 | **`weft-sync` Direct LAN Transport & Recovery:** Implement `SyncTransport` over `tokio-tungstenite 0.30.0` (`LanSyncServer`, `LanSyncClient`), manual `IP:port` connection, session-shared catalog filtering (`CatalogRequest` / `CatalogResponse`), lock-free-over-I/O `ServiceSyncSession` framed `automerge::sync::State` exchange, interrupted-transfer state persistence & resume, and optional `mdns-sd 0.22.1` subnet discovery ([[ADR-0008-LAN-Transport-and-Frontend-Stack]], [[Synchronization-Design]]). | `FR-016`..`FR-020`, `NFR-003`, `NFR-004`, `NFR-009`, `AC-016`..`AC-020` | Loopback and multi-port integration tests verify bidirectional convergence, unshared-doc isolation, offline non-blocking errors, and interrupted-sync resume. |
| **WBS-5.4** | Plans 3 & 4 | **External `last_seen`, Semantic Diff & Rationale Checkpoints:** Implement external `last_seen.json` per `(DocumentId, LocalUserId)` with first-join initialization (`synced`), solo self-edit exclusion (`FR-025`), in-document `checkpoints` rationale binding ([[ADR-0004-Rationale-Batch-Metadata-Schema]]), hybrid snapshot+DAG `compute_digest` (`add`, `delete`, `rename`, `edit`, `move` + multi-facet/multi-author `Conflict` flags per [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]), honest actor attribution (`Unknown actor (<short-id>)` & duplicate disambiguation), and snapshot-locked `mark_reviewed(doc_id, target_heads)` ([[Review-and-Semantic-Diff-Design]]). | `FR-024`..`FR-030`, `NFR-006`, `NFR-007`, `AC-024`..`AC-030`, `AC-038`, `AC-039` | Unit, multi-peer DAG, and fault-injection tests confirm solo-edit suppression, mid-review snapshot lock, rationale span attribution, and multi-label diff accuracy on known scenarios. |
| **WBS-5.5** | Plan 5 | **Desktop Client (`apps/desktop` — Tauri v2 + React/TS/Vite):** Implement thin `apps/desktop/src-tauri` IPC layer (`#[tauri::command]`) delegating to `WeftService` + `FsLocalStore` + `weft-sync`. Design and build the React/TS/Vite UI using the `impeccable` skill (`c:\Users\Yuuji\weft\.agent\skills\impeccable\SKILL.md`) with **explicit user approval** on user-facing UI/UX decisions ([[2026-12-09-weft-design]] §3.3): workspace switcher, tree editor, rationale checkpoint dialog, LAN sync & shared-catalog panel, `.weft` import/export, attributed review digest with node/tombstone navigation, and `Review` vs. `SilentMerge` study mode toggle. | `FR-001`..`FR-031`, `NFR-008`, `NFR-009`, `NFR-012`, `AC-044` | `pnpm` typecheck + build succeed; `cargo test` + `tauri` desktop build succeed; user-facing UI/UX choices explicitly approved; zero CRDT/diff logic inside frontend or `src-tauri`. |
| **WBS-5.6** | Stage 6d ([[2026-12-17-stage-6d-document-lifecycle]]) | **Document Rename & Local-Only Delete:** `WeftService::rename_document` (attributed, synced `root.title` write, last-writer-wins) with a document-level `DiffDigest::document_rename` review entry and diff-accuracy corpus Category G; `WeftService::delete_document` + `LocalStore::delete_document` (unshare, flush pending edits, atomic directory rename then removal, startup sweep); two `#[tauri::command]`s; `Rename…`/`Delete…` row menus, `F2`/`Delete` keys, inline rename, confirmation dialog with "Export .weft first…" ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]). | `FR-033`, `FR-034`, `NFR-001`, `NFR-004`, `NFR-006`, `NFR-008`, `NFR-010`, `AC-045`..`AC-047` | All Rust, frontend, boundary, Impeccable and 21st `check` gates pass; `TEST-049`..`TEST-053` pass; new frozen Stage 6 code baseline recorded in [[Development-Log]]. |
| **WBS-5.7** | Stage 6e ([[2026-12-21-stage-6e-prosemirror-editor]]) | **Section Body Editor & Native Rich Text:** Phase A replaces the body `<textarea>` with a TipTap (`3.35.3`) editor on ProseMirror over plain bodies (find decorations, minimal replace steps for remote edits, editor context menu); Phase C adds `BodyBlock` / `InlineSpan` rich bodies to `weft-core` (Automerge block markers and marks via `spans` / `update_spans`, plain until formatted, plain projection), the `formatting_changed` facet on `edit` with diff-accuracy corpus Category H, convergence proptest formatting actions, the `edit_node_body_blocks` command, the format toolbar, and links opened through `tauri-plugin-opener` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]). | `FR-006`, `FR-035`, `FR-036`, `NFR-001`, `NFR-006`, `NFR-008`, `NFR-010`, `NFR-011`, `AC-006`, `AC-048`..`AC-051` | `TEST-054`..`TEST-059` pass after `WBS-5.6`; workspace, Impeccable and 21st `check` gates green; docs updated in each commit; new frozen Stage 6 code baseline recorded in [[Development-Log]]. |
| **WBS-5.8** | Stage 6f ([[2026-12-21-stage-6f-live-collaboration]]) | **Live Collaboration over LAN and Internet:** a `live` module in `weft-sync` on `iroh` `1.7.0` (invite codes with a room secret proven per connection, full-mesh QUIC links running the Automerge sync protocol continuously, heads announcements for catch-up, presence, activity and member frames, path and RTT reporting); `weft-core` live sync steps, Automerge body cursors, a projected-tree read and the three-way `merge_body_blocks`; desktop `LiveHub`, `EventBridge` (`weft://live`, `weft://sync-applied`) and ten commands; frontend live store, remote carets with idle fade, title-bar presence and people panel, outline dots, follow, notices, invite and join dialogs, live refresh and base-aware saves; root-cause fix of the reported LAN digest bug ([[ADR-0011-Live-Collaboration-over-iroh]]). | `FR-037`..`FR-046`, `NFR-013`..`NFR-015`, `NFR-008`, `NFR-010`, `AC-052`..`AC-064` | `TEST-060`..`TEST-066` pass after `WBS-5.7`; workspace and 21st `check` gates green; docs updated; manual two-computer check recorded; new frozen Stage 6 code baseline recorded in [[Development-Log]]. |

### 3.2 `WBS-6` — Stage 7a Technical, Cross-OS & Usability Evaluation

| Sub-WBS | Plan | Evaluation Activity | Gate & Protocol Basis | Completion Criterion |
|---|---|---|---|---|
| **WBS-6.1** | Plan 5 | **Correctness & Invariant Campaign:** Run full `weft-eval` `proptest` suites (seeded + high-iteration runs) covering concurrent structural/text edits, move cycles, and delete-vs-child rescue across 2–5 replicas. | [[Correctness-Evaluation]] (`WBS-5.0`), `NFR-001`, `NFR-002` | Zero falsified invariants; reproducible seed metadata and case counts recorded in [[Evaluation-Results]]. |
| **WBS-6.2** | Plan 5 | **Graduated Scale Performance Sweeps:** Execute `criterion` benchmarks and RSS/disk-footprint probes across `50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` accumulated changes (sync latency, projection time, semantic diff time, `.automerge` file size, peak RSS). | [[Performance-Evaluation]] (`WBS-5.0`), `NFR-005`, `ASM-01` | All 9 matrix points executed on documented hardware/OS baseline; observed distributions logged without extrapolation. |
| **WBS-6.3** | Plan 5 | **Semantic Diff Accuracy Scoring:** Run `weft-eval` ground-truth corpus oracle covering single-op, multi-author, move+rename+edit, and delete-vs-child scenarios; compute per-class precision, recall, F1, and compound-conflict accuracy. | [[Diff-Accuracy-Evaluation]] (`WBS-5.0`), `NFR-006`, `ADR-0007` | Full confusion/per-facet precision, recall, and F1 report generated cleanly and recorded in [[Evaluation-Results]]. |
| **WBS-6.4** | Plan 5 | **Cross-Platform Build & LAN Matrix:** Validate desktop build, local store crash-safe writes, manual `IP:port` sync, and optional mDNS behavior across Windows, macOS, and Linux hosts/VMs. | `NFR-009`, `ASM-05`, [[Persistence-and-Transport]] | Cross-OS verification table populated with observed pass/fail notes and any OS-specific firewall/mDNS caveats. |
| **WBS-6.5** | Plan 5 | **Ethics-Gated Counterbalanced Usability Study:** Upon confirmed university/supervisor ethics clearance (`OQ-05`) and informed consent, run counterbalanced within-subjects trials (`8–12` volunteers) comparing `Review` mode vs. `SilentMerge` mode on task completion time, change-identification accuracy, and NASA-TLX / SUS or post-task ratings. | **Hard Gate:** `OQ-05` Ethics Clearance + [[Usability-Study-Plan]], `NFR-012`, `FR-031`, `ASM-04` | Consent records secured offline per ethics protocol; anonymized aggregate speed/accuracy metrics and Wilcoxon/paired comparison reported honestly. |

### 3.3 `WBS-7` — Stage 7b Synthesis & Final BIT304 Report

| Sub-WBS | Plan | Deliverable & Scope | Dependencies | Completion Criterion |
|---|---|---|---|---|
| **WBS-7.1** | Plan 5 | **Evaluation Synthesis & Traceability Closure:** Populate [[Evaluation-Results]] with verified Stage 7 runs (`WBS-6.1`–`WBS-6.5`), update [[Requirements-Traceability-Matrix]] verification statuses, and retire/resolve remaining `Open question` / `Assumption` entries in [[Open-Questions-and-Assumptions]]. | `WBS-6` | 100% of `OBJ-1`..`OBJ-7`, `FR-001`..`FR-036`, and `NFR-001`..`NFR-012` linked to observed verification evidence. |
| **WBS-7.2** | Plan 5 | **Findings, Limitations & BIT304 Final Report:** Synthesize architectural trade-offs (Approach 1 flat map vs. nested CRDTs, post-merge review vs. pre-merge staging, unauthenticated LAN trust boundary `ASM-02`, absence of selective revert) and format the final report per the university BIT304 template (`OQ-05`). | `WBS-7.1`, `OQ-05` report template | Final report deliverables completed with zero fabricated evidence and verified alignment with [[Project-Charter]] (`OBJ-7`). |
