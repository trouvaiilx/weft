---
title: Weft Vault Home
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - home
  - dashboard
  - stage-0
  - stage-1
  - stage-2
  - stage-3
  - stage-4
  - stage-5
related:
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Repository-Baseline]]"
  - "[[Project-Glossary]]"
  - "[[Documentation-Conventions]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Change-Log]]"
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
  - "[[Architecture-Overview]]"
  - "[[System-Context]]"
  - "[[Component-Design]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[ADR-0001-Template]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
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
  - "[[Project-Outline-Reference]]"
  - "[[2026-12-09-weft-design]]"
  - "[[2026-12-09-stage-0-to-2-foundations-research-requirements]]"
  - "[[2026-12-09-stage-3-to-5-architecture-planning-evaluation]]"
---

# Weft — Obsidian Vault Home

**Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust**

- **Course / Team:** BIT304 Final Year Project I — `E2400077`, `E2400067`, `E2400072` (`Confirmed`)
- **Current Stage:** `Stages 0–5 Complete; Ready for Stage 6 Vertical-Slice Implementation` (Completed Stages 0–2 requirements/traceability, Stage 3 layered architecture + `ADR-0001`..`ADR-0008` + empirical `spikes/move-tree-spike/`, Stage 4 `WBS-0`..`WBS-7` / provisional `M0`..`M7c` / `RISK-01`..`RISK-12` / DoD, and Stage 5 verification & evaluation protocols `TEST-001`..`TEST-048` with [[Evaluation-Results]] explicitly `Pending Stage 7 Execution`.)

---

## 1. Stage 0 Baseline Notes

| Note | Purpose | Status |
|---|---|---|
| [[Project-Charter]] | Project identity, problem analysis, aim, and `OBJ-1`..`OBJ-7` | `Confirmed` |
| [[Scope-and-Boundaries]] | Confirmed in-scope capabilities, approved user decisions, non-goals, and anti-goals | `Confirmed` |
| [[Stakeholders-and-Actors]] | Human/academic stakeholders and canonical system actors (`ACT-1`..`ACT-5`) | `Confirmed` |
| [[Repository-Baseline]] | Verified initial Git state (`ba3479b`, `9f1a6c8`), `.obsidian/` root setup, and host toolchain versions | `Confirmed` |
| [[Project-Glossary]] | Canonical definitions for CRDT, Automerge, `last_seen_heads`, `target_heads`, tree projection, and semantic diff terms | `Confirmed` |
| [[Documentation-Conventions]] | YAML frontmatter schema, wikilink policy, ID prefixes, epistemic status labels, and Mermaid rules | `Confirmed` |
| [[Open-Questions-and-Assumptions]] | Working assumptions (`ASM-01`..`ASM-06`) and unresolved questions (`OQ-01`..`OQ-08`) | `Active` |
| [[Change-Log]] | Chronological baseline and milestone log | `Active` |

---

## 2. Stage 1 Research & Gap Validation Notes

| Note | Purpose | Status |
|---|---|---|
| [[Research-Plan]] | Research questions (`RQ-1`–`RQ-7`) mapped to `OBJ-1`–`OBJ-6`, search protocol, credibility tiers, and epistemic rules | `Confirmed` |
| [[Source-Register]] | Verified bibliography (`SRC-01`–`SRC-28`) with DOIs, URLs, `2026-12-09` access dates, and verified crate versions/licenses | `Confirmed` |
| [[Literature-Review]] | Critical synthesis across 7 themes separating `Source Evidence` from `Implication for Weft` | `Confirmed` |
| [[Related-Systems-Review]] | 6-system comparison matrix (Notion, Google Docs, Obsidian, Yjs, Raw Automerge, Git) and `OBJ-1`–`OBJ-4` Problem-Gap Statement | `Confirmed` |

---

## 3. Stage 2 Requirements Engineering Notes

| Note | Purpose | Status |
|---|---|---|
| [[Requirements-Overview]] | Taxonomy, MoSCoW rules, release tiers (`MVP` vs. `Evaluation / Extended`), epistemic governance, and `Out of scope` exclusions | `Proposed` |
| [[Functional-Requirements]] | 32 atomic testable functional requirements (`FR-001`..`FR-032`; 10 `Approved`, 22 `Proposed`; 25 `Must`, 6 `Should`, 1 `Could`) | `Proposed` |
| [[Non-Functional-Requirements]] | 12 verifiable quality attributes (`NFR-001`..`NFR-012`; 4 `Approved`, 8 `Proposed`; 9 `Must`, 3 `Should`) | `Proposed` |
| [[Acceptance-Criteria]] | 44 `Given / When / Then` observable pass/fail criteria (`AC-001`..`AC-044`) verifying `FR-001`..`FR-032` and `NFR-001`..`NFR-012` | `Proposed` |
| [[Use-Case-Catalogue]] | 36 distinct actor-goal use cases (`UC-001`..`UC-036`; 5 `Approved`, 31 `Proposed`) across 5 domains with all 12 fields | `Proposed` |
| [[Use-Case-Diagram]] | Obsidian Mermaid system-boundary diagram (`ACT-1`..`ACT-5`, `UC-001`..`UC-036`), `includes`/`extends` graph, and UML limitation note | `Proposed` |
| [[Requirements-Traceability-Matrix]] | End-to-end `OBJ-1..7 -> ACT-1..5 -> UC-001..036 -> FR/NFR -> AC-001..044 -> ADR-0002..0008 -> TEST-001..048 -> Eval` matrix and Stage 0–5 audit | `Proposed` |

---

## 4. Stage 3 Architecture, ADRs & Spike Notes (`docs/04-architecture/`)

| Note | Purpose | Status |
|---|---|---|
| [[Architecture-Overview]] | 4-tier layered architecture, strict inward core/UI boundary, privacy-safe redacted logging, and cross-OS rules | `Proposed` |
| [[System-Context]] | Runtime boundary across `ACT-1`..`ACT-5`, zero cloud relays, and trust boundaries (`TB-1`..`TB-5`) | `Proposed` |
| [[Component-Design]] | Crate layout (`weft-core`, `weft-sync`, `weft-eval`, `apps/desktop`), core traits (`LocalStore`, `SyncTransport`, `SyncRoundHandler`), `WeftService<S>`, `WeftDocument`, `WeftError`, and Tauri IPC DTOs | `Proposed` |
| [[Data-Model]] | Automerge root schema (`title`, `nodes`, `actors`, `checkpoints`), base-62 jittered fractional `order_key`, and deterministic 3-phase `project_tree` | `Proposed` |
| [[Synchronization-Design]] | Lock-free-over-I/O `ServiceSyncSession<S>`, `discover -> catalog -> sync -> persist` sequence, `SyncTurnIdle` mutual-quiescence framing, and resume recovery | `Proposed` |
| [[Review-and-Semantic-Diff-Design]] | `Synced`/`Unreviewed`/`Reviewed` state machine, hybrid snapshot+DAG `compute_digest`, multi-peer `H_A \|\| H_C` handling, and snapshot-locked `"Mark reviewed"` | `Proposed` |
| [[Identity-and-Attribution]] | Private `LocalUserId` vs. shared `ActorId`, `actors` directory, `"Unknown actor (<short-id>)"`, duplicate `"Sam"` disambiguation, `Author` interop, and LAN caveats (`ASM-02`) | `Proposed` |
| [[Persistence-and-Transport]] | `FsLocalStore` atomic write-temp-`sync_all`-close-rename protocol, Windows NTFS safety, strict flush ordering, `.weft` v1 schema, WebSocket framing, and optional `mdns-sd` | `Proposed` |
| [[ADR-0001-Template]] | Standardized 7-section ADR template for Weft architectural decisions | `Confirmed` |
| [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]] | Resolves `OQ-04`: flat `nodes` map + base-62 jittered fractional `order_key` + `(order_key, NodeId)` tie-breaker | `Proposed` |
| [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]] | Resolves `OQ-01`: subtree tombstone cascade + 3-phase `(move_seq, move_actor, NodeId)` cycle breaking & child rescue (empirically validated in `spikes/move-tree-spike/`) | `Proposed (Spike-Validated)` |
| [[ADR-0004-Rationale-Batch-Metadata-Schema]] | Resolves `OQ-02`: continuous debounced `AutoCommit::commit()` + in-document `checkpoints` span schema (empirically validated in `spikes/move-tree-spike/`) | `Proposed (Spike-Validated)` |
| [[ADR-0005-Local-Persistence-and-Crash-Recovery]] | Resolves `OQ-03`: atomic per-document files, `doc.automerge -> sync_state -> last_seen.json` flush order, and `.weft` v1 envelope | `Proposed` |
| [[ADR-0006-Identity-Attribution-and-Automerge-Author]] | Resolves `OQ-07`: `LocalUserId` isolation, `actors` map, `automerge 0.12.0` `Author` interop, and unauthenticated LAN limits | `Proposed` |
| [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] | Resolves `OQ-08`: hybrid semantic diff facets, multi-peer DAG delta filtering, compound conflict flags, and multi-label micro-F1 oracle | `Proposed` |
| [[ADR-0008-LAN-Transport-and-Frontend-Stack]] | Resolves baseline stack pins (`OQ-06` crates): `tokio-tungstenite 0.30.0`, optional `mdns-sd 0.22.1`, and `tauri 2.13.0` + React/TypeScript/Vite | `Proposed` |

*(Empirical Stage 3c Throwaway Spike: `spikes/move-tree-spike/` — `cargo test` passed `5/5` including 256-case 3-replica `proptest`, with zero `clippy` warnings.)*

---

## 5. Stage 4 Project Planning & Risk Notes (`docs/03-planning/`)

| Note | Purpose | Status |
|---|---|---|
| [[Work-Breakdown-Structure]] | Hierarchical `WBS-0`..`WBS-7` and vertical-slice decomposition (`WBS-5.0`..`WBS-5.5`, `WBS-6.1`..`WBS-6.5`, `WBS-7.1`..`WBS-7.2`) | `Proposed` |
| [[Milestones-and-Roadmap]] | Dependency-gated provisional milestones `M0`..`M7c` (`zero fabricated deadlines`), 5-plan alignment, and `MVP` / `Evaluation / Extended` / `Excluded` tier matrix | `Proposed` |
| [[Risk-Register]] | Prioritized register (`RISK-01`..`RISK-12`) with probability, impact, mitigation, contingency, owner role, and triggers | `Proposed` |
| [[Definition-of-Done]] | DoR and DoD checklists across vault docs, Rust crates (`cargo fmt`, `clippy -D warnings`, `cargo tree -p weft-core`), Tauri UI, and Stage 7 evaluation | `Proposed` |

---

## 6. Stage 5 Verification & Evaluation Design Notes (`docs/05-quality-and-evaluation/`)

| Note | Purpose | Status |
|---|---|---|
| [[Test-Strategy]] | Five-tier verification pyramid, workspace quality gates, and complete `TEST-001`..`TEST-048` matrix covering 100% of `FR-001`..`FR-032`, `NFR-001`..`NFR-012`, and `AC-001`..`AC-044` | `Proposed` |
| [[Correctness-Evaluation]] | `proptest 1.12.0` 9-action state-machine generators (`Add`..`InterruptedSync`), symbolic shrinking, fixed-seed replay, 6 structural invariants, and diff/attribution oracles | `Proposed` |
| [[Performance-Evaluation]] | `criterion 0.8.2` 3x3 graduated benchmark matrix (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes), Track A CPU vs. Track B LAN transport separation, isolated RSS/disk probes, and zero fabricated cutoffs | `Proposed` |
| [[Diff-Accuracy-Evaluation]] | Authored ground-truth corpus (`Categories A–F`), multi-label `(NodeId, FacetLabel)` precision/recall/F1 matching rules, and explicit ambiguity taxonomy | `Proposed` |
| [[Usability-Study-Plan]] | Ethics-gated (`OQ-05`) within-subjects AB/BA counterbalanced design (`8–12` volunteers: `Review` vs. `SilentMerge`), `what`/`where`/`who`/`why` rubric, SUS, anonymization, and limitations | `Proposed` |
| [[Evaluation-Results]] | Stage 7 empirical results repository template populated with explicit `Pending — Stage 7` placeholders and zero fabricated numbers | `Pending Stage 7 Execution` |

---

## 7. Reference & Design Specifications

- [[Project-Outline-Reference]] — Exact reference copy of the approved BIT304 Project Outline (`Confirmed`).
- [[2026-12-09-weft-design]] — Approved system design specification capturing confirmed requirements, `[User decision]` product choices, and deferred builder items (`Approved`).
- [[2026-12-09-stage-0-to-2-foundations-research-requirements]] — Stage 0–2 implementation plan for baseline, literature/API research, and requirements engineering.
- [[2026-12-09-stage-3-to-5-architecture-planning-evaluation]] — Stage 3–5 implementation plan for layered architecture, `ADR-0001`..`ADR-0008`, `spikes/move-tree-spike/`, planning (`WBS-0`..`WBS-7`), and Stage 5 verification/evaluation design.

---

## 8. Stage Progression & Exit Checklists

- **Stage 0 (Completed):** Baseline established in `docs/00-Home.md` and `docs/00-project/`.
- **Stage 1 (Completed):** Source-verified literature review, related-systems comparison matrix, `automerge v0.12.0` / Rust ecosystem verification, and `OBJ-1`–`OBJ-4` Problem-Gap Statement in `docs/01-research/`.
- **Stage 2 (Completed):** Requirements engineering baseline in `docs/02-requirements/`—32 FRs (`FR-001`..`FR-032`), 12 NFRs (`NFR-001`..`NFR-012`), 36 distinct actor-goal use cases (`UC-001`..`UC-036`), 44 acceptance criteria (`AC-001`..`AC-044`), and bidirectional audit in [[Requirements-Traceability-Matrix]] (`OBJ-2`).
- **Stage 3 (Completed):** Layered architecture (`Architecture-Overview`, `System-Context`, `Component-Design`), 8 ADRs (`ADR-0001`–`ADR-0008` resolving `OQ-01`..`OQ-04`, `OQ-07`, `OQ-08`), empirical `spikes/move-tree-spike/` (`5/5` tests passing including 256-case `proptest`), and 5 detailed subsystem specifications in `docs/04-architecture/`.
- **Stage 4 (Completed):** Project planning (`Work-Breakdown-Structure` `WBS-0`..`WBS-7`, provisional `Milestones-and-Roadmap` `M0`..`M7c`, `Risk-Register` `RISK-01`..`RISK-12`, and `Definition-of-Done`) in `docs/03-planning/`.
- **Stage 5 (Completed):** Verification & evaluation protocols (`Test-Strategy` `TEST-001`..`TEST-048`, `Correctness-Evaluation`, `Performance-Evaluation`, `Diff-Accuracy-Evaluation`, ethics-gated `Usability-Study-Plan`, and `Evaluation-Results` `Pending Stage 7 Execution`) in `docs/05-quality-and-evaluation/`, plus full Stage 0–5 vault synchronization.
- **Next Up:** Stage 6 — Vertical-Slice Implementation (Plans 3–5: `weft-core` & `weft-eval` -> `weft-sync` LAN transport -> `apps/desktop` via `impeccable` with user UI approvals), followed by Stage 7 empirical & ethics-gated usability evaluation (`WBS-6`–`WBS-7`).

### Stage 0 Exit-Criteria Checklist

- [x] Approved aim and all seven objectives (`OBJ-1`..`OBJ-7`) represented verbatim-aligned in [[Project-Charter]].
- [x] Confirmed facts strictly separated from `Proposed` decisions, `Assumption`s (`ASM-01`..`ASM-06`), `Open question`s (`OQ-01`..`OQ-06`, expanded to `OQ-08` in Stage 1), and `Out of scope` exclusions.
- [x] Canonical system actors (`ACT-1`..`ACT-5`) defined with explicit rationale for omitting account/auth actors.
- [x] Repository baseline (`ba3479b`, `.obsidian/`, Windows/Rust/Node/pnpm toolchain) verified and documented in [[Repository-Baseline]].
- [x] Vault conventions, frontmatter schema, zero placeholders, and valid Obsidian wikilinks verified across all Stage 0 notes (`UC-001..` harmonized in [[Documentation-Conventions]]).

### Stage 1 Exit-Criteria Checklist

- [x] All primary papers (`SRC-01`–`SRC-16`), official crate versions/APIs (`SRC-17`–`SRC-23`), and related-systems docs (`SRC-24`–`SRC-28`) verified via live web search with access date `2026-12-09`.
- [x] All 7 Stage 1 research themes synthesized in [[Literature-Review]] with explicit separation of `Source Evidence` and `Implication for Weft`.
- [x] 6-system comparison matrix and explicit `OBJ-1`–`OBJ-4` Problem-Gap Statement (explaining why raw Automerge is insufficient) documented in [[Related-Systems-Review]].
- [x] API verification discoveries (`automerge v0.12.0` `CommitOptions::with_message` commit-time scope, `Author` vs. `ActorId`, verified crate versions) captured in [[Open-Questions-and-Assumptions]].

### Stage 2 Exit-Criteria Checklist

- [x] 32 atomic testable functional requirements (`FR-001`..`FR-032`) and 12 verifiable non-functional requirements (`NFR-001`..`NFR-012`) documented with MoSCoW priorities, release tiers, and zero arbitrary numeric thresholds (`NFR-005`).
- [x] 36 distinct, non-duplicative actor-goal use cases (`UC-001`..`UC-036`, exceeding `>= 30`) documented in [[Use-Case-Catalogue]] with all 12 required fields and visualized in [[Use-Case-Diagram]].
- [x] 44 observable `Given / When / Then` acceptance criteria (`AC-001`..`AC-044`) mapped 1:1 to every `FR-*` and `NFR-*` in [[Acceptance-Criteria]].
- [x] Full end-to-end traceability matrix (`OBJ -> ACT -> UC -> FR/NFR -> AC -> ADR -> TEST -> Evaluation Evidence`) verified in [[Requirements-Traceability-Matrix]] with 0 orphaned items, 0 uncovered objectives, 0 out-of-scope leaks, and 100% valid Obsidian wikilinks.

### Stage 3 Exit-Criteria Checklist

- [x] Layered core/UI separation documented across [[Architecture-Overview]], [[System-Context]], and [[Component-Design]] (`weft-core` zero Tauri/WebSocket/mDNS boundary enforced by trait ports `LocalStore`, `SyncTransport`, `SyncRoundHandler`).
- [x] All 8 Architecture Decision Records ([[ADR-0001-Template]]–[[ADR-0008-LAN-Transport-and-Frontend-Stack]]) authored resolving `OQ-01`..`OQ-04`, `OQ-07`, `OQ-08`, and baseline crate selections (`OQ-06`).
- [x] Empirical technical spike `spikes/move-tree-spike/` compiled cleanly (`clippy -D warnings`) and passed `5/5` tests (including 256-case 3-replica `proptest`), validating `ADR-0003`, `ADR-0004`, and `automerge 0.12.0` API nuances.
- [x] Five detailed Stage 3d subsystem specifications ([[Data-Model]], [[Synchronization-Design]], [[Review-and-Semantic-Diff-Design]], [[Identity-and-Attribution]], [[Persistence-and-Transport]]) completed with aligned `&self` `project_tree` / `&mut AutoCommit` contracts and `SyncTurnIdle` mutual-quiescence wire framing.

### Stage 4 Exit-Criteria Checklist

- [x] Hierarchical `WBS-0`..`WBS-7` and vertical-slice sequencing (`WBS-5.0`..`WBS-5.5`, `WBS-6`, `WBS-7`) established in [[Work-Breakdown-Structure]].
- [x] Dependency-gated provisional roadmap (`M0`..`M7c`, zero fabricated deadlines) and `MVP` / `Evaluation / Extended` / `Excluded` tier matrix documented in [[Milestones-and-Roadmap]].
- [x] Prioritized `RISK-01`..`RISK-12` register and multi-layer Definition of Ready / Definition of Done checklists completed in [[Risk-Register]] and [[Definition-of-Done]].

### Stage 5 Exit-Criteria Checklist

- [x] Five-tier verification pyramid and complete `TEST-001`..`TEST-048` traceability mapping across 100% of `FR-001`..`FR-032`, `NFR-001`..`NFR-012`, and `AC-001`..`AC-044` authored in [[Test-Strategy]].
- [x] Headless `proptest` state-machine, graduated 3x3 `criterion` (`50/500/2,000` × `100/1,000/10,000`) scale protocol, multi-label precision/recall/F1 diff oracle, and `OQ-05` ethics-gated counterbalanced usability study plan completed in [[Correctness-Evaluation]], [[Performance-Evaluation]], [[Diff-Accuracy-Evaluation]], and [[Usability-Study-Plan]].
- [x] [[Evaluation-Results]] initialized with `status: Pending Stage 7 Execution`, `Pending — Stage 7` placeholders, and zero fabricated measurements, while [[00-Home]], [[Documentation-Conventions]], [[Open-Questions-and-Assumptions]], [[Requirements-Traceability-Matrix]], and [[Change-Log]] are fully synchronized.
