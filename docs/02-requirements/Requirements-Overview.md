---
title: Requirements Overview
status: Proposed
created: 2026-12-09
updated: 2026-12-27
tags:
  - weft
  - stage-2
  - requirements
  - overview
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Documentation-Conventions]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Use-Case-Diagram]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[2026-12-09-stage-0-to-2-foundations-research-requirements]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
  - "[[ADR-0013-Clashing-Edits]]"
---

# Requirements Overview

> **Status:** `Proposed` (Separates `Approved` requirements grounded in confirmed [[Project-Charter]] / [[Project-Outline-Reference]] mandates and `[User decision]` rules—with no `OQ-*`, `[Agent call]`, or `Proposed` dependencies—from `Proposed` requirements relying on `[Agent call]` mechanisms, Stage 3 open questions `OQ-01`..`OQ-08`, or `Proposed` upstream requirements.)

This note establishes the taxonomy, MoSCoW prioritization rules, release tiers, epistemic governance, and explicit exclusions governing Weft's Stage 2 requirements suite (`FR-001`..`FR-057`, `NFR-001`..`NFR-015`, and `AC-001`..`AC-075`; `FR-033`, `FR-034`, `AC-045`..`AC-047` and `UC-037`..`UC-039` added in Stage 6d; `FR-035`, `FR-036`, `AC-048`..`AC-051` and `UC-040`..`UC-042` added in Stage 6e; `FR-037`..`FR-046`, `NFR-013`..`NFR-015`, `AC-052`..`AC-064` and `UC-043`..`UC-051` added in Stage 6f; `FR-047`..`FR-052`, `AC-065`..`AC-070` and `UC-052`..`UC-054` added with the interface overhaul; `FR-053`, `FR-054`, `AC-071`, `AC-072` and `UC-055` added on `2026-12-23`; `FR-055`..`FR-057`, `AC-073`..`AC-075` and `UC-056`..`UC-058` added on `2026-12-25`). Full actor-goal specifications (`UC-001`..`UC-058`) and forward traceability live in the companion Stage 2b/2c deliverables ([[Use-Case-Catalogue]], [[Use-Case-Diagram]], and [[Requirements-Traceability-Matrix]]).

---

## 1. Requirement Categories & Artifact Structure

Weft organizes requirements into three linked specifications grounded in [[Related-Systems-Review]]'s five Automerge gaps and [[Stakeholders-and-Actors]] (`ACT-1`..`ACT-5`):

| Artifact | ID Range | Count | Scope & Purpose |
|---|---|---|---|
| [[Functional-Requirements]] | `FR-001`..`FR-057` | 57 | Atomic, testable behavioral statements (`"The system shall..."`) spanning workspace lifecycle, tree mutations, offline durability, LAN P2P sync, concurrent projection, review/semantic diff, portability/evaluation support, document rename/local delete, rich section text, live collaboration, the workspace around them, clashing edits, and installing and updating. |
| [[Non-Functional-Requirements]] | `NFR-001`..`NFR-015` | 15 | Cross-cutting quality properties covering CRDT convergence, tree structural invariants, offline availability, persistence durability, graduated scale characterization, diff accuracy, epistemic honesty, core/UI modularity, cross-platform support, local-first privacy, reproducibility, comparative usability, and live access control, latency and resource economy. |
| [[Acceptance-Criteria]] | `AC-001`..`AC-075` | 75 | Concrete `Given / When / Then` observable pass/fail criteria verifying every functional requirement (`AC-001`..`AC-032`, `AC-045`..`AC-061`, `AC-065`..`AC-075`) and non-functional requirement (`AC-033`..`AC-044`, `AC-062`..`AC-064`). |

```mermaid
flowchart LR
  OBJ["Project Objectives (OBJ-1..OBJ-7)"] --> REQ["Requirements (FR-001..054 / NFR-001..015)"]
  GAP["Stage 1 Problem Gaps (Literature & Systems)"] --> REQ
  ACT["Canonical Actors (ACT-1..ACT-5)"] --> REQ
  REQ --> AC["Observable Criteria (AC-001..072)"]
  REQ --> ADR["Stage 3 Architecture & Spike ADRs (OQ-01..08)"]
  AC --> EVAL["Stages 5-7 Verification (proptest / criterion / Diff F1 / Study)"]
```

*Figure 1: Traceability flow connecting Stage 0–1 foundations to Stage 2 requirements, acceptance criteria, Stage 3 architectural resolution, and Stage 5–7 verification.*

---

## 2. Functional Requirement Groups (`FR-001`..`FR-057`)

| Group | ID Range | Domain Focus | Primary Objectives |
|---|---|---|---|
| **1. Workspace & Document Lifecycle** | `FR-001`..`FR-004` | Create/open local hierarchical documents, navigate projected tree, isolate workspaces by `DocumentId` | `OBJ-2`, `OBJ-3` |
| **2. Node & Tree Mutations** | `FR-005`..`FR-010` | `add` root/child, `edit` Automerge `Text` (TipTap body editor since Stage 6e), `rename` title, `delete` subtree tombstone, `move` reparent, sibling `order_key` reordering | `OBJ-3` |
| **3. Offline-First Durability & Recovery** | `FR-011`..`FR-014` | Continuous debounced auto-commit, zero-network local persistence, non-blocking offline detection, safe restart reload & storage-error handling | `OBJ-3`, `OBJ-4` |
| **4. Direct LAN P2P Sync & Convergence** | `FR-015`..`FR-020` | Local `display_name` + `ActorId` identity, manual `IP:port`, optional mDNS discovery, session-shared catalog pull, on-demand `sync::State` exchange, interrupted transfer resume | `OBJ-4` |
| **5. Concurrent Structural-Op Projection** | `FR-021`..`FR-023` | Deterministic `Text`/title convergence, deterministic move-cycle resolution, concurrent delete + child rescue & conflict flagging | `OBJ-3`, `OBJ-5` |
| **6. Review Layer, `last_seen` & Semantic Diff** | `FR-024`..`FR-030` | External `last_seen_heads` & first-join initialization, solo edit exclusion, optional rationale checkpointing, hybrid semantic diff (`add`/`delete`/`rename`/`edit`/`move`), honest actor/conflict attribution, jump-to-node/tombstone inspection, snapshot-locked "Mark reviewed" | `OBJ-4`, `OBJ-7` |
| **7. Evaluation & Portability Support** | `FR-031`..`FR-032` | `.weft` local backup export/import + Silent-Merge Study Mode toggle; headless evaluation & scenario runner API in `weft-core`/`weft-eval` | `OBJ-2`, `OBJ-5`, `OBJ-6` |
| **8. Document Lifecycle Maintenance (Stage 6d)** | `FR-033`..`FR-034` | Attributed, synced document rename with a document-level review digest entry; local-only document delete with crash-safe removal ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]) | `OBJ-3`, `OBJ-4` |
| **9. Rich Section Text (Stage 6e)** | `FR-035`..`FR-036` | Native Automerge marks and block markers in the section body (bold, italic, strikethrough, code, links; headings, nested lists, quotes, tables), plain until formatted; formatting changes reported as part of `edit` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]) | `OBJ-3`, `OBJ-4` |
| **10. Live Collaboration (Stage 6f)** | `FR-037`..`FR-046` | Opt-in live documents over iroh on the LAN and internet, invite codes, automatic catch-up of outline and digest, carets with first names and idle fade, outline presence and follow, people counts and connection details, activity notices and live checkpoint notes, base-aware body writes, inbound on-demand sync refresh, stop/persist/resume ([[ADR-0011-Live-Collaboration-over-iroh]]) | `OBJ-3`, `OBJ-4` |
| **11. Workspace** | `FR-047`..`FR-052` | One to four independent panes, each with its own document, section and digest; dragging, menus and shortcuts to split, move, resize and close; kept for the next start ([[ADR-0012-Split-View-Panes]]); a home page to start from; changes marked in the section; full screen, finding again, shortcuts that can be looked up, and none of the browser's own | `OBJ-2`, `OBJ-4` |
| **12. Clashing Edits** | `FR-053`..`FR-054` | Finding words that several people changed at once, showing every version in the review digest, and letting a person choose ([[ADR-0013-Clashing-Edits]]) | `OBJ-4`, `OBJ-7` |
| **13. Installing and Updating** | `FR-055`..`FR-057` | Packages for each system and processor, opening `.weft` files from the file manager, and signed updates ([[Packaging]], [[Releasing]]) | `OBJ-2` |

---

## 3. MoSCoW Prioritization Rules

Every requirement in [[Functional-Requirements]] and [[Non-Functional-Requirements]] carries one MoSCoW priority assigned against [[Project-Charter]] (`OBJ-1`..`OBJ-7`):

| Priority | Definition in Weft | Current Allocation |
|---|---|---|
| **`Must`** | Non-negotiable capability or quality property required for Weft's core offline-first authoring, Automerge convergence, LAN P2P sync, post-merge semantic catch-up review, UI-independent Rust core, or mandatory evaluation deliverables (`OBJ-2`..`OBJ-6`), or protection against silent loss or missed updates of collaborators' changes (`FR-044`, `FR-045`). | 27 FRs, 9 NFRs |
| **`Should`** | High-value capability strengthening multi-document management, document rename and local delete, rich section text, live collaboration, split view, the home page, changes marked in the section, finding and settling clashing edits, installing, opening files and updating, an app window without browser shortcuts, live access control and performance characterization, transfer resilience, optional author rationale capture, backup portability, controlled usability comparison, cross-platform validation, or diagnostic hygiene; scheduled right after the core slice. | 26 FRs, 6 NFRs |
| **`Could`** | Optional convenience enhancement whose omission does not degrade core functionality because a mandatory fallback exists (`FR-017` optional mDNS discovery alongside mandatory manual `IP:port`; `FR-041` outline presence and follow alongside the title-bar presence of `FR-042`; `FR-049` full screen and finding again, and `FR-051` more shortcuts and a page for them, alongside the menus and buttons that do the same). | 4 FRs, 0 NFRs |
| **`Won't`** | Deliberately excluded capabilities documented in Section 5 (`Out of scope` for BIT304). | See Section 5 |

---

## 4. Release Tiers

Requirements map into three delivery tiers aligned with the 5-plan implementation roadmap (Plan 1: [[2026-12-09-stage-0-to-2-foundations-research-requirements]]):

1. **`MVP` (Core Vertical Slice):**
   - Local document creation, opening, tree navigation, core mutations (`add`, `edit`, `rename`, `delete`, `move` reparent), debounced auto-commit, external local persistence, non-blocking offline status, and safe restart recovery (`FR-001`..`FR-003`, `FR-005`..`FR-009`, `FR-011`..`FR-014`).
   - Local `display_name` + `ActorId` configuration, manual `IP:port` direct LAN sync via `sync::State`, deterministic convergence, move-cycle projection, and concurrent delete-vs-child rescue (`FR-015`, `FR-016`, `FR-019`, `FR-021`..`FR-023`).
   - External `last_seen_heads` (including first-join initialization), solo edit exclusion, hybrid semantic diff, honest actor/conflict digest, node/tombstone navigation, and snapshot-locked "Mark reviewed" (`FR-024`, `FR-025`, `FR-027`..`FR-030`).
   - Attributed, synced document rename and local-only document delete (`FR-033`, `FR-034`, Stage 6d).
   - Native rich text in section bodies and formatting changes in review (`FR-035`, `FR-036`, Stage 6e).
   - Opt-in live collaboration over LAN and internet with invites, carets, presence and notices; base-aware body writes; and the inbound on-demand sync refresh (`FR-037`..`FR-046`, `NFR-013`, Stage 6f).
   - Up to four independent editor panes, a home page, changes marked in the section, and the window's shortcuts (`FR-047`..`FR-052`, interface overhaul of `2026-12-22`).
   - Clashing edits in the review digest, with a choice between their versions (`FR-053`, `FR-054`, `2026-12-23`).
   - Packages, opening `.weft` files from the file manager, and updates from inside the app (`FR-055`..`FR-057`, `2026-12-25`).
   - Core correctness, tree invariant, offline availability, diff-accuracy measurement, epistemic honesty, core/UI separation, and reproducibility qualities (`NFR-001`..`NFR-003`, `NFR-006`..`NFR-008`, `NFR-011`).
2. **`Evaluation / Extended` (Complete Study & Empirical Validation Release):**
   - Multi-document workspace isolation, fractional sibling reordering, optional mDNS discovery, session-shared catalog pull, interrupted sync transfer resume, optional rationale note checkpointing, `.weft` local export/import, Silent-Merge Study Mode toggle, and headless `weft-eval` runner API (`FR-004`, `FR-010`, `FR-017`, `FR-018`, `FR-020`, `FR-026`, `FR-031`, `FR-032`).
   - Interrupted-sync durability guarantees, graduated scale benchmarks (`50 / 500 / 2,000` nodes; `100 / 1,000 / 10,000` changes), Windows/macOS/Linux cross-platform matrix, privacy log redaction, ethics-gated usability study, and live latency and room-scale resource characterization (`NFR-004`, `NFR-005`, `NFR-009`, `NFR-010`, `NFR-012`, `NFR-014`, `NFR-015`).
3. **`Out of Scope` (Excluded):**
   - Retained explicitly outside the system boundary as `Won't`.

---

## 5. Explicit Exclusion Summary (`Won't` / `Out of scope`)

Consistent with [[Scope-and-Boundaries]], [[Stakeholders-and-Actors]], and [[2026-12-09-weft-design]] §2.2, the following capabilities are explicitly excluded and prevented from entering [[Functional-Requirements]]:

| Excluded Capability | Epistemic Status | Rationale & Canonical Reference |
|---|---|---|
| **Cloud backends & hosted sync relays** | `Out of scope` | Violates local-first ownership and no-paid-cloud constraint ([[Project-Charter]], [[2026-12-09-weft-design]] §2.2). **Amendment (`2026-12-21`, Stage 6f):** iroh's public relays may carry end-to-end encrypted traffic of live documents when no direct path exists (`FR-037`, [[ADR-0011-Live-Collaboration-over-iroh]]); Weft runs no server and stores nothing on one. |
| **User accounts, authentication, roles, or RBAC** | `Out of scope` | Trusted-LAN symmetric collaboration keeps focus on semantic change awareness ([[Stakeholders-and-Actors]] §3, `ASM-02`). **Amendment (`2026-12-21`, Stage 6f):** per-document invite codes gate live documents (`FR-038`); they are not accounts and names stay self-asserted. |
| **Real-time cursors, comments, notifications, binary attachments** | `Out of scope` | Asynchronous titled text tree sufficiently tests all five structural operations (`ASM-03`, [[2026-12-09-weft-design]] §5.1). **Amendment (`2026-12-21`, Stage 6e):** rich text left this row and is in scope as `FR-035`/`FR-036` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]); the row originally read *"Real-time cursors, comments, notifications, rich text, binary attachments"*. **Amendment (`2026-12-21`, Stage 6f):** real-time cursors and presence and in-app activity notices left this row and are in scope as `FR-040`..`FR-043`; threaded comments, push notifications and binary attachments remain excluded. |
| **Pre-merge gated review (staging branches / per-op accept-reject)** | `Out of scope` | Approved `[User decision]` favors immediate CRDT convergence paired with post-merge catch-up review ([[2026-12-09-weft-design]] §5.3). |
| **Automated selective per-change revert** | `Out of scope` | Excluded (`[User decision]`) and deferred to future work due to concurrent structural-op dependency cascades ([[2026-12-09-weft-design]] §5.4). Keeping one of several versions of the same words (`FR-054`) is not a revert: it takes back no other change ([[Scope-and-Boundaries]] §3.3). |
| **Automated intention inference (guessing *why* without rationale notes)** | `Out of scope` | Violates epistemic honesty (`[SRC-11]`, [[2026-12-09-weft-design]] §2.2); system displays explicit notes when supplied and reports absence honestly. |

---

## 6. Epistemic Labeling & Open-Question Dependencies

To prevent premature promotion of provisional design choices into confirmed facts ([[Documentation-Conventions]] §4):
- **`Approved`** marks requirements directly mandated by [[Project-Outline-Reference]] (`OBJ-1`..`OBJ-7`) or explicit `[User decision]` rules in [[2026-12-09-weft-design]] whose realizations do not rely on `[Agent call]` mechanisms, unresolved Stage 3 `OQ-*` items, or `Proposed` requirement dependencies.
- **`Proposed`** marks requirements whose mechanisms or hard dependencies rely on `[Agent call]` design choices, `Proposed` upstream requirements, or unresolved Stage 3–7 questions tracked in [[Open-Questions-and-Assumptions]]:
  - `OQ-01` (move-tree cycle tie-breaking & delete-vs-child rescue projection) -> `FR-022`, `FR-023`, `NFR-002`
  - `OQ-02` (Automerge `v0.12.0` rationale-batch metadata schema) -> `FR-011`, `FR-026`
  - `OQ-03` (atomic file vs. SQLite persistence & flush order) -> `FR-002`, `FR-012`, `FR-014`, `FR-020`, `NFR-004`
  - `OQ-04` (bounded fractional `order_key` & tie-breaking) -> `FR-010`, `NFR-002`
  - `OQ-05` (university ethics approval & BIT304 report template) -> `NFR-012`
  - `OQ-06` (pinned Rust crate & frontend lockfile versions) -> `NFR-011`
  - `OQ-07` (`automerge v0.12.0` `ActorId` vs. `Author` binding) -> `FR-015`, `FR-025`, `FR-028`, `NFR-007`
  - `OQ-08` (compound semantic diff facet aggregation & F1 scoring) -> `FR-027`, `FR-028`, `NFR-006`
