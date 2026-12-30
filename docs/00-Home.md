---
title: Weft Vault Home
status: Confirmed
created: 2026-12-09
updated: 2026-12-30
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
  - stage-6
  - stage-6a
  - stage-6b
  - stage-6c
  - stage-6d
  - stage-6e
  - stage-6f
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
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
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
  - "[[2026-12-10-stage-6a-weft-core-and-eval]]"
  - "[[2026-12-10-stage-6b-weft-sync]]"
  - "[[2026-12-10-stage-6c-desktop-app]]"
  - "[[2026-12-17-stage-6d-document-lifecycle]]"
  - "[[2026-12-21-stage-6e-prosemirror-editor]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[Development-Log]]"
  - "[[Known-Limitations]]"
  - "[[Versioning]]"
  - "[[Packaging]]"
  - "[[Releasing]]"
  - "[[Installing-Weft]]"
  - "[[Using-Weft]]"
  - "[[Production-Readiness]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
  - "[[ADR-0013-Clashing-Edits]]"
  - "[[2026-12-21-stage-6f-live-collaboration]]"
---

# Weft — Obsidian Vault Home

**Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust**

- **Course / Team:** BIT304 Final Year Project I — `E2400077`, `E2400067`, `E2400072` (`Confirmed`)
- **Current Stage:** `Stage 6f Live Collaboration Merged (PR #10); Two-Computer Check Pending` (Completed Stages 0–5 specifications, ADRs, spike, planning, and evaluation protocols, Stage 6a `crates/weft-core` and `crates/weft-eval`, Stage 6b `crates/weft-sync`, and Stage 6c `apps/desktop` (merged to `main` via PR #4, `d37079c`) documented in [[Development-Log]] and [[Known-Limitations]]; Stage 6d ([[2026-12-17-stage-6d-document-lifecycle]], `FR-033`, `FR-034`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]) is merged into `main` (PR #5, `38b371a`); the UX polish pass (merged into `main` via PR #6, `44e72f3`) re-recorded the frozen Stage 6 code baseline as `dc63a67`, the truncation tooltip fixes (merged via PR #7, `7644fbe`) re-recorded it as `e5eb6a0`, and the review digest list, checkpoint confirmation and pinned documents (merged via PR #8, `bf4cb04`) re-recorded it as `7a6ef26`; Stage 6e ([[2026-12-21-stage-6e-prosemirror-editor]], `FR-035`, `FR-036`, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]) is merged into `main` (PR #9, `c0c76bf`): a ProseMirror/TipTap section body editor and native rich text stored as Automerge marks and blocks, by the user's dated scope amendment of `2026-12-21`, re-recording the baseline as `eea6e52`, replacing `7a6ef26`, `e5eb6a0`, `dc63a67`, Stage 6d's `86b547b` and `d65bdc2` in turn; Stage 6f ([[2026-12-21-stage-6f-live-collaboration]], `FR-037`..`FR-046`, [[ADR-0011-Live-Collaboration-over-iroh]]) adds opt-in live collaboration over the LAN and internet with invite codes, live carets and presence, and fixes the reported digest bug at its root causes, by the user's dated scope amendment of `2026-12-21`; it is merged into `main` (PR #10, `595fb17`), re-recording the baseline as `7669ccf`, replacing `eea6e52`, and the visible Join button that followed re-recorded it as `55b2468`; faults from the user's first live test with another person are fixed ([[Development-Log]] §8.8), with the full manual two-computer check still to be run; Stage 7 empirical `--release` & ethics-gated usability evaluation start only after the user says everything is polished, with [[Evaluation-Results]] strictly `Pending Stage 7 Execution`.)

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
| [[Source-Register]] | Verified bibliography (`SRC-01`–`SRC-36`; `SRC-29`–`SRC-33` added for Stage 6e, `SRC-34`–`SRC-36` for Stage 6f) with DOIs, URLs, `2026-12-09` / `2026-12-21` access dates, and verified crate and package versions/licenses | `Confirmed` |
| [[Literature-Review]] | Critical synthesis across 7 themes separating `Source Evidence` from `Implication for Weft`, plus a Stage 6e rich-text CRDT addendum (§9) | `Confirmed` |
| [[Related-Systems-Review]] | 6-system comparison matrix (Notion, Google Docs, Obsidian, Yjs, Raw Automerge, Git) and `OBJ-1`–`OBJ-4` Problem-Gap Statement | `Confirmed` |

---

## 3. Stage 2 Requirements Engineering Notes

| Note | Purpose | Status |
|---|---|---|
| [[Requirements-Overview]] | Taxonomy, MoSCoW rules, release tiers (`MVP` vs. `Evaluation / Extended`), epistemic governance, and `Out of scope` exclusions | `Proposed` |
| [[Functional-Requirements]] | 57 atomic testable functional requirements (`FR-001`..`FR-057`; 10 `Approved`, 47 `Proposed`; 27 `Must`, 26 `Should`, 4 `Could`; `FR-033`/`FR-034` added in Stage 6d, `FR-035`/`FR-036` in Stage 6e, `FR-037`..`FR-046` in Stage 6f, `FR-047`..`FR-052` with the interface overhaul, `FR-053`/`FR-054` on `2026-12-23`, `FR-055`..`FR-057` on `2026-12-25`) | `Proposed` |
| [[Non-Functional-Requirements]] | 15 verifiable quality attributes (`NFR-001`..`NFR-015`; 4 `Approved`, 11 `Proposed`; 9 `Must`, 6 `Should`; `NFR-013`..`NFR-015` added in Stage 6f) | `Proposed` |
| [[Acceptance-Criteria]] | 75 `Given / When / Then` observable pass/fail criteria (`AC-001`..`AC-075`) verifying `FR-001`..`FR-057` and `NFR-001`..`NFR-015` | `Proposed` |
| [[Use-Case-Catalogue]] | 58 distinct actor-goal use cases (`UC-001`..`UC-058`; 5 `Approved`, 53 `Proposed`) across 11 domains with all 12 fields | `Proposed` |
| [[Use-Case-Diagram]] | Obsidian Mermaid system-boundary diagram (`ACT-1`..`ACT-5`, `UC-001`..`UC-058`), `includes`/`extends` graph, and UML limitation note | `Proposed` |
| [[Requirements-Traceability-Matrix]] | End-to-end `OBJ-1..7 -> ACT-1..5 -> UC-001..058 -> FR/NFR -> AC-001..075 -> ADR-0002..0013 -> TEST-001..081 -> Eval` matrix and Stage 0–5 audit (extended for Stages 6d, 6e and 6f) | `Proposed` |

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
| [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] | Stage 6d: attributed, synced document rename with a document-level digest entry; local-only delete (unshare, flush, atomic directory rename then removal); re-sync after delete is a fresh join | `Proposed` |
| [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] | Stage 6e: TipTap `3.35.3` on ProseMirror for the section body; native rich text as Automerge `0.12.0` marks and block markers in the same `Text`, written only once a body is first formatted; plain projection for find, excerpts and review; formatting changes reviewed as part of `edit`; links open in the system browser through the Tauri Opener plugin | `Proposed` |
| [[ADR-0011-Live-Collaboration-over-iroh]] | Stage 6f: opt-in live documents over iroh `1.7.0` (LAN, hole-punched internet path or encrypted relay); invite codes with a per-connection room proof; full-mesh links running Automerge sync continuously with heads announcements; presence, carets that fade when idle, follow and notices; base-aware body writes; refresh after an inbound on-demand sync | `Proposed` |
| [[ADR-0012-Split-View-Panes]] | Split view: a binary split tree as plain data, panes as flat positioned siblings so editors never remount, view state per pane and document state shared, the read-only `get_document_view` command, one digest width, layout kept per installation | `Proposed` |
| [[ADR-0013-Clashing-Edits]] | Clashing edits: words several people changed at once are found from the history after the merge, shown with every version in the review digest, and settled only by a person; whole words in the live merge | `Proposed` |

*(Empirical Stage 3c Throwaway Spike: `spikes/move-tree-spike/` — `cargo test` passed `5/5` including 256-case 3-replica `proptest`, with zero `clippy` warnings.)*

---

## 5. Stage 4 Project Planning & Risk Notes (`docs/03-planning/`)

| Note | Purpose | Status |
|---|---|---|
| [[Work-Breakdown-Structure]] | Hierarchical `WBS-0`..`WBS-7` and vertical-slice decomposition (`WBS-5.0`..`WBS-5.8`, `WBS-6.1`..`WBS-6.5`, `WBS-7.1`..`WBS-7.2`) | `Proposed` |
| [[Milestones-and-Roadmap]] | Dependency-gated provisional milestones `M0`..`M7c` plus Stage 6d `M7a.1`, Stage 6e `M7a.2` and Stage 6f `M7a.3` (`zero fabricated deadlines`), 5-plan alignment, and `MVP` / `Evaluation / Extended` / `Excluded` tier matrix | `Proposed` |
| [[Risk-Register]] | Prioritized register (`RISK-01`..`RISK-18`) with probability, impact, mitigation, contingency, owner role, and triggers | `Proposed` |
| [[Definition-of-Done]] | DoR and DoD checklists across vault docs, Rust crates (`cargo fmt`, `clippy -D warnings`, `cargo tree -p weft-core`), Tauri UI, and Stage 7 evaluation | `Proposed` |

---

## 6. Stage 5 Verification & Evaluation Design Notes (`docs/05-quality-and-evaluation/`)

| Note | Purpose | Status |
|---|---|---|
| [[Test-Strategy]] | Five-tier verification pyramid, workspace quality gates, and complete `TEST-001`..`TEST-081` matrix covering 100% of `FR-001`..`FR-057`, `NFR-001`..`NFR-015`, and `AC-001`..`AC-075` | `Proposed` |
| [[Correctness-Evaluation]] | `proptest 1.12.0` 10-action state-machine generators (`Add`..`InterruptedSync`, `RenameDocument` added in Stage 6d), symbolic shrinking, fixed-seed replay, 6 structural invariants, and diff/attribution oracles | `Proposed` |
| [[Performance-Evaluation]] | `criterion 0.8.2` 3x3 graduated benchmark matrix (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes), Track A CPU vs. Track B LAN transport separation, isolated RSS/disk probes, and zero fabricated cutoffs | `Proposed` |
| [[Diff-Accuracy-Evaluation]] | Authored ground-truth corpus (`Categories A–F`), multi-label `(NodeId, FacetLabel)` precision/recall/F1 matching rules, and explicit ambiguity taxonomy | `Proposed` |
| [[Usability-Study-Plan]] | Ethics-gated (`OQ-05`) within-subjects AB/BA counterbalanced design (`8–12` volunteers: `Review` vs. `SilentMerge`), `what`/`where`/`who`/`why` rubric, SUS, anonymization, and limitations | `Proposed` |
| [[Evaluation-Results]] | Stage 7 empirical results repository template populated with explicit `Pending — Stage 7` placeholders and zero fabricated numbers | `Pending Stage 7 Execution` |

---

## 6a. Stage 6 Implementation Notes (`docs/06-implementation/`)

| Note | Purpose | Status |
|---|---|---|
| [[Development-Log]] | Stage 6a (`weft-core` & `weft-eval`), Stage 6b (`weft-sync`), Stage 6c (`apps/desktop`), Stage 6d (document rename & local delete) and Stage 6e (rich section text, built on its branch) implementation history, commit mapping, and verified Rust/frontend/Impeccable gate outputs (`Cargo.lock` & `apps/desktop/pnpm-lock.yaml` pins) | `Active` |
| [[Production-Readiness]] | The audit of `2026-12-25`: what was found and fixed, open risks, test results | `Active` |
| [[Versioning]] | One version for the codebase (`0.6.1`): where it is written, who reads it, when it changes, and the format numbers that are separate from it | `Active` |
| [[Packaging]] | The packages for each system and processor, what Weft changes in Tauri's installers and why, and how to test one | `Active` |
| [[Releasing]] | How a tag becomes a release that people can install and Weft can update to, the key for updates, what the workflow may do, and what GitHub enforces | `Active` |
| [[Known-Limitations]] | Confirmed Stage 6a–6c implementation boundaries (`automerge 0.12.0` timestamps, `W_2000_*` snapshot lookup, `ASM-02` `ws://`, `ASM-05` mDNS fallback, `inbound:{ip}` keying, Windows-only desktop verification, and `window.__TAURI_INTERNALS__` preview fallback) and pending Stage 7 scope | `Active` |

### Guides (`docs/guides/`)

| Note | Purpose | Status |
|---|---|---|
| [[Installing-Weft]] | For people who use Weft: installing, opening files, updates, where documents are, removing, checking a file | `Active` |
| [[Using-Weft]] | For people who use Weft: a sample to try, sharing on a network, live editing, panes, shortcuts | `Active` |

---

## 7. Reference & Design Specifications

- [[Project-Outline-Reference]] — Exact reference copy of the approved BIT304 Project Outline (`Confirmed`).
- [[2026-12-09-weft-design]] — Approved system design specification capturing confirmed requirements, `[User decision]` product choices, and deferred builder items (`Approved`).
- [[2026-12-09-stage-0-to-2-foundations-research-requirements]] — Stage 0–2 implementation plan for baseline, literature/API research, and requirements engineering.
- [[2026-12-09-stage-3-to-5-architecture-planning-evaluation]] — Stage 3–5 implementation plan for layered architecture, `ADR-0001`..`ADR-0008`, `spikes/move-tree-spike/`, planning (`WBS-0`..`WBS-7`), and Stage 5 verification/evaluation design.
- [[2026-12-10-stage-6a-weft-core-and-eval]] — Stage 6a implementation plan for the `weft-core` and `weft-eval` Cargo workspace (`Tasks 1–7`).
- [[2026-12-10-stage-6b-weft-sync]] — Stage 6b implementation plan for the `crates/weft-sync` LAN WebSocket transport, redacted diagnostics, optional mDNS discovery, and Track B loopback `lan_probe` (`Tasks 1–5`).
- [[2026-12-10-stage-6c-desktop-app]] — Stage 6c implementation plan for the `apps/desktop` Tauri v2 + React/TypeScript/Vite workspace shell, Impeccable visual audit & root `DESIGN.md` / `PRODUCT.md` / `.impeccable/design.json`, and vault sync (`Tasks 1–6`).
- [[2026-12-17-stage-6d-document-lifecycle]] — Stage 6d implementation plan for document rename (synced, attributed, reviewed) and local-only delete (`Tasks 1–6`).
- [[2026-12-21-stage-6e-prosemirror-editor]] — Stage 6e implementation plan for the ProseMirror/TipTap section body editor (Phase A) and native rich text as Automerge marks and blocks (Phase C) (`Tasks 1–6`).
- [[2026-12-21-stage-6f-live-collaboration]] — Stage 6f implementation plan for live collaboration over LAN and internet and the fix of the reported digest bug (`Tasks 1–6`).

---

## 8. Stage Progression & Exit Checklists

- **Stage 0 (Completed):** Baseline established in `docs/00-Home.md` and `docs/00-project/`.
- **Stage 1 (Completed):** Source-verified literature review, related-systems comparison matrix, `automerge v0.12.0` / Rust ecosystem verification, and `OBJ-1`–`OBJ-4` Problem-Gap Statement in `docs/01-research/`.
- **Stage 2 (Completed):** Requirements engineering baseline in `docs/02-requirements/`—32 FRs (`FR-001`..`FR-032`), 12 NFRs (`NFR-001`..`NFR-012`), 36 distinct actor-goal use cases (`UC-001`..`UC-036`), 44 acceptance criteria (`AC-001`..`AC-044`), and bidirectional audit in [[Requirements-Traceability-Matrix]] (`OBJ-2`).
- **Stage 3 (Completed):** Layered architecture (`Architecture-Overview`, `System-Context`, `Component-Design`), 8 ADRs (`ADR-0001`–`ADR-0008` resolving `OQ-01`..`OQ-04`, `OQ-07`, `OQ-08`), empirical `spikes/move-tree-spike/` (`5/5` tests passing including 256-case `proptest`), and 5 detailed subsystem specifications in `docs/04-architecture/`.
- **Stage 4 (Completed):** Project planning (`Work-Breakdown-Structure` `WBS-0`..`WBS-7`, provisional `Milestones-and-Roadmap` `M0`..`M7c`, `Risk-Register` `RISK-01`..`RISK-12`, and `Definition-of-Done`) in `docs/03-planning/`.
- **Stage 5 (Completed):** Verification & evaluation protocols (`Test-Strategy` `TEST-001`..`TEST-048`, `Correctness-Evaluation`, `Performance-Evaluation`, `Diff-Accuracy-Evaluation`, ethics-gated `Usability-Study-Plan`, and `Evaluation-Results` `Pending Stage 7 Execution`) in `docs/05-quality-and-evaluation/`, plus full Stage 0–5 vault synchronization.
- **Stage 6a (Completed):** Headless `crates/weft-core` and `crates/weft-eval` workspace implemented and verified across all Stage 6a Rust gates (`fmt`, `clippy -D warnings`, `cargo test --workspace`, `core_benchmarks -- --test`, `probe`, and `cargo tree -p weft-core`) as recorded in [[Development-Log]], [[Known-Limitations]], and [[Open-Questions-and-Assumptions]] (`OQ-06` Rust `Cargo.lock` pins).
- **Stage 6b (Completed):** Direct LAN transport `crates/weft-sync` implemented and verified across all Stage 6b Rust gates (`fmt`, `clippy -D warnings`, `cargo test --workspace` [`82` passed, `0` failed], Track B `lan_probe --nodes 50 --changes 100`, and `cargo tree --locked` boundary checks) as recorded in [[Development-Log]], [[Known-Limitations]], and [[Open-Questions-and-Assumptions]] (`OQ-06` Stage 6b `Cargo.lock` pins).
- **Stage 6c (Completed):** Cross-platform Tauri v2 (`2.13.0`) + React/TypeScript/Vite desktop shell (`apps/desktop`) implemented and verified across all Rust (`86` workspace tests including `3` `ipc_smoke_tests`), frontend (`typecheck`, `20` Vitest tests, `vite build`), Impeccable (`detect` `[]`, 6 Playwright preview captures, root `PRODUCT.md`, `DESIGN.md`, `.impeccable/design.json`), and `cargo tree --locked` boundary gates as recorded in [[Development-Log]], [[Known-Limitations]], and [[Open-Questions-and-Assumptions]] (`OQ-06` resolved across `Cargo.lock` and `apps/desktop/pnpm-lock.yaml`); code frozen at `d65bdc2` for Stage 7 (superseding the `9d46215` and `76be882` freezes after the graphite redesign, system theme default, in-app menus, and the Settings dialog with reading fonts, zoom and accessibility preferences).
- **Stage 6d (Completed, merged via PR #5, `38b371a`):** Document rename and local-only delete (`FR-033`, `FR-034`, `WBS-5.6`, `M7a.1`) on `stage-6d-document-lifecycle`, per [[2026-12-17-stage-6d-document-lifecycle]] and [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]: `weft-core` rename/delete with crash-safe local removal, a document-level review digest entry, diff-accuracy Category G (`28` scenarios, micro-F1 `1.0000`) and a `RenameDocument` proptest action, two IPC commands, and sidebar menus, `F2`/`Delete`, inline rename, a delete confirmation and a review card. All gates pass at `86b547b` (`103` Rust tests, `24` Vitest tests, Impeccable `[]`, 21st `check` `0`), recorded in [[Development-Log]] §7.1; `86b547b` became the frozen Stage 6 code baseline (since replaced by `dc63a67`, below).
- **UX Polish (Completed, merged via PR #6, `44e72f3`):** seven items on `ux-polish` before Stage 7: co-author trailers removed from `main`, a steady zoom indicator, full-title tooltips, a resizable sidebar, exit animations, `Ctrl+F` find and a keyboard Parent picker, and a centred, larger native window. All gates pass at `dc63a67` (`103` Rust tests, `46` Vitest tests, Impeccable `[]`, 21st `check` `0` errors), recorded in [[Development-Log]] §8.1; `dc63a67` became the frozen Stage 6 code baseline (since replaced by `e5eb6a0`, below).
- **Truncation Tooltip Fixes (Completed, merged via PR #7, `7644fbe`):** titles under an expanded outline row now show the pill, the pill always enters from its own side, and it follows the light theme. All gates pass at `e5eb6a0` (`103` Rust tests, `48` Vitest tests), recorded in [[Development-Log]] §8.3; `e5eb6a0` became the frozen Stage 6 code baseline (since replaced by `7a6ef26`, below).
- **Review Digest List, Checkpoint Confirmation & Pinned Documents (Completed, merged via PR #8, `bf4cb04`):** the review digest reads as a list of two-line rows that open in place, the drawer can be resized like the sidebar and collapses from its top-left button, `Checkpoint saved` pops in and fades after `2.6s`, and documents can be pinned into their own group at the top of the sidebar. All gates pass at `7a6ef26` (`103` Rust tests, `52` Vitest tests, Impeccable `[]`, 21st `check` `0`), recorded in [[Development-Log]] §8.4; `7a6ef26` is the new frozen Stage 6 code baseline.
- **Stage 6e (Completed, merged via PR #9, `c0c76bf`; baseline `eea6e52`):** Rich section text (`FR-035`, `FR-036`, `WBS-5.7`, `M7a.2`), per [[2026-12-21-stage-6e-prosemirror-editor]] and [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]. By the user's dated decision of `2026-12-21`, the rich-text non-goal is amended ([[Scope-and-Boundaries]] §3.1): Phase A swaps the body `<textarea>` for a TipTap editor over the same plain text; Phase C stores formatting as Automerge marks and blocks, reviewed as part of `edit`. Each task is committed on the branch; nothing is pushed or merged until the user says so.
- **Stage 6f (Merged via PR #10, `595fb17`; baseline `55b2468` with the visible Join button; two-computer check pending):** Live collaboration (`FR-037`..`FR-046`, `NFR-013`..`NFR-015`, `WBS-5.8`, `M7a.3`), per [[2026-12-21-stage-6f-live-collaboration]] and [[ADR-0011-Live-Collaboration-over-iroh]]. By the user's decisions of `2026-12-21`: iroh peer-to-peer, live opt-in per document with on-demand sync unchanged, invite codes for everyone, and carets, presence, follow, notices and connection details. The reported digest bug is fixed at its three root causes. Gates pass at `55b2468`, the frozen baseline, which adds a visible Join button for invite codes ([[Development-Log]] §8.7) to the merged `7669ccf`; the user's first test with another person (`2026-12-22`) led to fixes for leaving and returning live, replaced codes and an editor crash ([[Development-Log]] §8.8), which pass the gates, are committed, and wait to be recorded as the new baseline; the full manual two-computer check remains.
- **Interface Overhaul and Split View (`2026-12-22`, merged via PR #13, `7532129`):** one design system for type, colour, spacing and layers; a shell without a title bar, with a collapsible sidebar and Settings at its foot; every dialog, menu and panel refined onto it; and up to four independent panes (`FR-047`, `UC-052`, `AC-065`), per [[2026-12-22-ui-overhaul-split-view]] and [[ADR-0012-Split-View-Panes]], recorded in [[Development-Log]] §8.11. After trying it the user asked for nine changes, among them a home page, changes marked in the section, delete buttons that fill, full screen and a page of keyboard shortcuts (`FR-048`..`FR-052`, §8.12), and then for a plainer home page and About page and one version for the codebase, `0.2.0` (§8.13, [[Versioning]]). The frozen baseline is unchanged.
- **Licence and Repository Files (`2026-12-23`, merged via PR #13, `7532129`):** Weft is under the PolyForm Noncommercial License 1.0.0, by the user's decision; the bundled fonts keep the SIL Open Font License 1.1, listed in `THIRD-PARTY-NOTICES.md` and shown in the app. The repository gained contributing, conduct and security notes, issue and pull request forms, and checks that run on GitHub. Recorded in [[Development-Log]] §8.14 and [[Known-Limitations]] §21.
- **Clashing Edits (`2026-12-23`, merged via PR #14, `8d1246f`):** the review digest finds words that several people changed at once, shows every version and lets the user keep one (`FR-053`, `FR-054`, `UC-055`), per [[ADR-0013-Clashing-Edits]] and the scope amendment in [[Scope-and-Boundaries]] §3.3; the live merge keeps words whole. The diff-accuracy corpus has `41` scenarios with Category I. Version `0.3.0`. Recorded in [[Development-Log]] §8.15 and [[Known-Limitations]] §22. The frozen baseline is unchanged until the user records a new one.
- **Production Readiness (`2026-12-25`, on `production-readiness`, not merged):** an audit before Weft gets an installer. One critical and nine high findings fixed, about losing work, damaged data, the open network port and a window that went blank. Version `0.3.1`. [[Production-Readiness]] has the findings, open risks and results; [[Development-Log]] §8.16 the commits.
- **Packaging and Updates (`2026-12-25`, merged into `main` by PR #16, `1c41bfc`; tagged `v0.4.0` on `2026-12-26`):** the logo "One Thread", which the user chose from three; packages for Windows, macOS and Linux on every processor Weft can be built for; opening `.weft` files from the file manager; signed updates; and a workflow that turns a tag into a draft release (`FR-055`..`FR-057`, `UC-056`..`UC-058`). Version `0.4.0`. [[Packaging]] and [[Releasing]] say how it works, [[Development-Log]] §8.17 what was tried and what was not, [[Installing-Weft]] is for the people who use it. The frozen baseline is unchanged.
- **Tables (`2026-12-27`):** tables in the section text, added by a teammate and reworked before release: how they are stored, how they merge and how they are edited ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §8, `FR-035`, `UC-040`). Version `0.5.0`. Recorded in [[Development-Log]] §8.19. The frozen baseline is unchanged.
- **Graphite Icon (`2026-12-27`):** a flat graphite app icon, which the user chose from four, and on macOS 26 one for light and one for dark mode. Version `0.6.0`. Recorded in [[Development-Log]] §8.20. The frozen baseline is unchanged.
- **Security Update (`2026-12-30`):** a repaired `zbus` for the Linux app, two steadier tests, and co-authors named in the history of `main`. Version `0.6.1`. Recorded in [[Development-Log]] §8.21. The frozen baseline is unchanged.
- **Next Up:** The manual two-computer check of Stage 6f, on one LAN and across networks, is to be run and recorded. Further polish as the user directs. Stage 7 starts only after the user says everything is polished, with [[Evaluation-Results]] strictly `Pending Stage 7 Execution`.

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

### Stage 6a Exit-Criteria Checklist (`M5`: `weft-core` & `weft-eval`)

- [x] Root Cargo workspace (`Cargo.toml`, `Cargo.lock` with `spikes/move-tree-spike/` excluded) and `weft-core` domain, projection, attribution, semantic diff, `.weft` archive, atomic `FsLocalStore`, `WeftService<S>`, and lock-free `ServiceSyncSession<S>` implemented with zero `tauri`/`tokio`/`tungstenite`/`mdns-sd` dependencies (`cargo tree -p weft-core`, `NFR-008`).
- [x] `weft-eval` headless harnesses implemented: 9-action `proptest 1.12.0` convergence & tree-invariant suite (`TEST-033`, `TEST-034`), 24-scenario ground-truth diff-accuracy corpus (`TEST-038`, `Micro-F1 = 1.0000`), deterministic `3x3` fixture generator, `criterion 0.8.2` Track A benchmarks, and isolated Track C `probe` binary.
- [x] All Stage 6a Rust gates passed (`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo bench -p weft-eval --bench core_benchmarks -- --test`, `cargo run -p weft-eval --bin probe -- --nodes 50 --changes 100`) and documented in [[Development-Log]], [[Known-Limitations]], [[Open-Questions-and-Assumptions]] (`OQ-06`), and [[Change-Log]] while leaving [[Evaluation-Results]] strictly `Pending Stage 7 Execution`.

### Stage 6b Exit-Criteria Checklist (`M6`: `weft-sync`)

- [x] `crates/weft-sync` wired into root Cargo workspace (`Cargo.toml`, `Cargo.lock`) with zero `tauri`/`wry`/`tao`/`webview` dependencies and keeping `weft-core` & `weft-eval` free of `tokio`/`tungstenite`/`mdns-sd` (`cargo tree --locked`, `NFR-008`).
- [x] `LanSyncClient` (`SyncTransport`), `LanSyncServer<S>` / `LanSyncServerHandle`, `/weft/v1` half-duplex `SyncTurnIdle` / `SyncEnd` framing, redacted `SyncDiagnosticSink` (`NFR-010`), optional `MdnsDiscovery` (`_weft._tcp.local.` with `ASM-05` fallback), and Track B loopback `lan_probe` implemented and verified (`30` `weft-sync` tests passing; `82` workspace tests total).
- [x] All Stage 6b Rust gates passed (`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo run -p weft-sync --bin lan_probe -- --nodes 50 --changes 100`, `cargo tree --locked`) and documented in [[Development-Log]], [[Known-Limitations]], [[Open-Questions-and-Assumptions]] (`OQ-06`), and [[Change-Log]] while leaving [[Evaluation-Results]] strictly `Pending Stage 7 Execution`.

### Stage 6c Exit-Criteria Checklist (`M7a`: `apps/desktop`)

- [x] Thin Tauri v2 backend (`apps/desktop/src-tauri`, `weft-desktop`) implemented with `AppState` (`StudyMode::{Review, SilentMerge}`, `600` ms debounced auto-commit flusher, `WindowEvent::CloseRequested` / `RunEvent::Exit` shutdown), frameless `decorations: false` window config, `IpcError` redaction (`NFR-010`), `WeftService::checkpoint_baseline_heads`, and all 22 `#[tauri::command]` handlers while keeping `weft-core` and `weft-eval` strictly isolated (`cargo tree --locked`, `NFR-008`).
- [x] Slate-Teal Light-first + `[data-theme="dark"]` React/TypeScript/Vite frontend (`apps/desktop/src`) implemented with zero CDN fonts (`NFR-003`), custom `36px` `TitleBar`, `FirstRunProfileModal`, `SettingsPopover`, WAI-ARIA `DocumentTree`, `NodeEditor`, `Review`-only `ReviewDigestPanel` (unmounted cleanly in `SilentMerge`), `TombstoneModal`, `LanSyncModal`, and `window.__TAURI_INTERNALS__`-guarded `previewMock`.
- [x] All Stage 6c Rust (`cargo fmt`, `clippy -D warnings`, `cargo test --workspace` [`86` passed]), frontend (`pnpm typecheck`, `pnpm test` [`17` passed across `3` files], `pnpm build`), Impeccable (`detect` `[]`, 6 Playwright preview captures, `DESIGN.md`, `.impeccable/design.json`), and lockfile (`Cargo.lock` + `apps/desktop/pnpm-lock.yaml`, resolving `OQ-06`) gates passed and documented in [[Development-Log]], [[Known-Limitations]], [[Open-Questions-and-Assumptions]], and [[Change-Log]] while leaving [[Evaluation-Results]] strictly `Pending Stage 7 Execution`.
- [x] Final UI pass committed and all gates re-run at `76be882`, recorded in [[Development-Log]] §5 as the frozen Stage 6 code baseline that Stage 7 must build from.
- [x] Graphite redesign, system theme default, and in-app context/`⋯` menus committed at `9d46215`.
- [x] Centred Settings dialog, interface/document fonts (incl. OpenDyslexic), zoom (`Ctrl` + scroll), accessibility preferences and the droplet theme change committed at `d65bdc2`; all gates re-run and the frozen Stage 6 code baseline re-recorded as `d65bdc2` in [[Development-Log]] §5. Document rename/delete was first deferred past Stage 7, then moved into Stage 6d on `2026-12-17` ([[Known-Limitations]] §15).

### Stage 6d Exit-Criteria Checklist (`M7a.1`: document rename & local delete)

- [x] Stage 6c merged into `main` by the user (PR #4, `d37079c`); `stage-6d-document-lifecycle` cut from it.
- [x] Requirements, use cases, acceptance criteria, `ADR-0009`, `WBS-5.6`, `M7a.1`, `RISK-13` and planned `TEST-049`..`TEST-053` recorded (Task 1).
- [x] `weft-core` `rename_document`, `delete_document` and `LocalStore::delete_document` with tests (Task 2, `c2545d5`).
- [x] Document-level review digest entry and diff-accuracy corpus Category G (Task 3, `f120347`).
- [x] Desktop IPC commands, client and preview mock (Task 4, `c2884b5`).
- [x] Sidebar `Rename…`/`Delete…`, `F2`/`Delete` keys, inline rename, confirmation dialog and review card (Task 5, `86b547b`).
- [x] All gates re-run, browser preview verified, and `86b547b` recorded as the new frozen Stage 6 code baseline (Task 6).

### UX Polish Checklist (before Stage 7, `ux-polish`)

- [x] Stage 6d merged into `main` by the user (PR #5); co-author trailers removed from six Stage 6c commits by a user-approved rewrite and force push, with the vault's hashes updated (Item 1, `1be4633`; map in [[Change-Log]]).
- [x] Steady zoom indicator: one mounted pill that updates in place, eases in and out, and counter-scales against native webview zoom (Item 2, `f186bde`).
- [x] Full-title tooltip for truncated text: a dark pill beside document rows, outline rows, the title bar, breadcrumb, digest cards and LAN Sync rows, shown on hover or keyboard focus only when the text is cut off (Item 3, `9b2f246`).
- [x] Resizable left sidebar: a WAI-ARIA window splitter on its right edge (drag, arrow keys, `Home`/`End`, double-click to reset), `200`–`480px`, kept as `weft.sidebarWidth` (Item 4, `90e50c6`).
- [x] Exit animations: menus shrink to their origin, dialogs and modals fade and drop, the review drawer slides out before collapsing and in on expand; focus returns as closing starts (Item 6, `567cad5`, done before Item 5).
- [x] Find in document (`Ctrl+F` / `⌘F`): titles and text in outline order, amber highlights, `Enter`/`F3` to step, `Esc` returns focus; the Parent field is a keyboard combobox with an indented, menu-styled list (Item 5, `5faa7d7`).
- [x] The native window opens centred at `1440×900`, shrinking to the work area on smaller screens; minimum `960×620` (Item 7, `dc63a67`).
- [x] All gates re-run at `dc63a67` and recorded in [[Development-Log]] §8.1; `dc63a67` recorded as the new frozen Stage 6 code baseline (§8.2), replacing `86b547b`.
- [x] Tooltip fixes after PR #6: titles under an expanded outline row show the pill, it enters from its own side, and it follows the light theme; gates re-run and `e5eb6a0` recorded as the new frozen Stage 6 code baseline ([[Development-Log]] §8.3).
- [x] Review digest as a list of two-line rows that open in place (with `Expand all`, arrow keys and only the filters that apply), a resizable drawer (`280`–`560px`, `weft.drawerWidth`) and `Collapse review digest` at its top left (`90c4d29`).
- [x] `Checkpoint saved` pops in with a drawn tick, rings the rationale panel once and fades after `2.6s` (`ba487ff`).
- [x] Pinned documents: `Pin to top` / `Unpin` in a document's menus, a `Pinned` group above the other documents, kept per installation (`7a6ef26`).
- [x] Gates re-run and `7a6ef26` recorded as the new frozen Stage 6 code baseline ([[Development-Log]] §8.4).

### Stage 6e Exit-Criteria Checklist (`M7a.2`: rich section text)

- [x] Review digest list and pinned documents merged into `main` by the user (PR #8, `bf4cb04`); `stage-6e-prosemirror-editor` cut from it.
- [x] Plan, scope amendment, `FR-035`/`FR-036`, `UC-040`..`UC-042`, `AC-048`..`AC-051`, `ADR-0010`, `WBS-5.7`, `M7a.2`, `RISK-14`, planned `TEST-054`..`TEST-059` and `SRC-29`..`SRC-33` recorded (Task 1).
- [x] Phase A: TipTap body editor over plain text, with find highlights, the text menu and remote edits that keep the caret (Task 2, `b382af0`).
- [x] Phase C core: rich body model in `weft-core` (marks, blocks, plain projection, validation) (Task 3, `c46e04f`).
- [x] Review: `formatting changed` on edit entries, diff corpus Category H and formatting actions in the convergence property test (Task 4, `db1603d`).
- [x] Desktop: rich body IPC, format toolbar, link editor and links opened in the system browser (Task 5, `c13f2fe`).
- [x] As-built docs, all gates, browser preview check and `eea6e52` recorded as the new frozen Stage 6 code baseline, replacing `7a6ef26` ([[Development-Log]] §8.5) (Task 6).

### Stage 6f Exit-Criteria Checklist (`M7a.3`: live collaboration)

- [x] Stage 6e merged into `main` by the user (PR #9, `c0c76bf`); `stage-6f-live-collaboration` cut from it.
- [x] Reported digest bug traced to three root causes and fixed (inbound-sync refresh, base-aware body writes, live push).
- [x] User decisions recorded: iroh, live opt-in, invite codes, extra features; spec and scope amendments with original wording kept; [[ADR-0011-Live-Collaboration-over-iroh]].
- [x] `weft-core` live steps and three-way body merge; `weft-sync` live engine on iroh; desktop `LiveHub`, `EventBridge` and ten commands; live UI.
- [x] Requirements, use cases, acceptance criteria, traceability, planning, architecture, test strategy and logs updated (`FR-037`..`FR-046`, `NFR-013`..`NFR-015`, `UC-043`..`UC-051`, `AC-052`..`AC-064`, `TEST-060`..`TEST-066`).
- [x] Gates pass on the working tree and the browser preview check is done ([[Development-Log]] §8.6).
- [ ] Manual two-computer check on one LAN and across networks, recorded in [[Development-Log]].
- [x] Committed on the user's word and `7669ccf` recorded as the new frozen Stage 6 code baseline, replacing `eea6e52` ([[Development-Log]] §8.6).
- [x] Visible Join button for invite codes; gates re-run and `55b2468` recorded as the new frozen Stage 6 code baseline, replacing `7669ccf` ([[Development-Log]] §8.7).
- [x] Faults from the user's first live test with another person fixed: leaving and returning live, replaced codes, editor crash, LAN peer list ([[Development-Log]] §8.8).
- [ ] Those fixes, committed on the user's word, recorded as the new frozen Stage 6 code baseline, replacing `55b2468`.
