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
  - "[[Project-Outline-Reference]]"
  - "[[2026-12-09-weft-design]]"
---

# Weft — Obsidian Vault Home

**Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust**

- **Course / Team:** BIT304 Final Year Project I — `E2400077`, `E2400067`, `E2400072` (`Confirmed`)
- **Current Stage:** `Stage 1 Complete — Research & Gap Validation` (Verified literature, `automerge v0.12.0` / `tauri v2.13.0` ecosystem APIs, and problem-gap statement; ready for `Stage 2 — Requirements Engineering`)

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
| [[Open-Questions-and-Assumptions]] | Working assumptions (`ASM-01`..`ASM-06`) and unresolved questions (`OQ-01`..`OQ-06`) | `Active` |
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

## 3. Reference & Design Specifications

- [[Project-Outline-Reference]] — Exact reference copy of the approved BIT304 Project Outline (`Confirmed`).
- [[2026-12-09-weft-design]] — Approved system design specification capturing confirmed requirements, `[User decision]` product choices, and deferred builder items (`Approved`).
- [[2026-12-09-stage-0-to-2-foundations-research-requirements]] — Stage 0–2 implementation plan for baseline, literature/API research, and requirements engineering.

---

## 4. Stage Progression & Exit Checklists

- **Stage 0 (Completed):** Baseline established in `docs/00-Home.md` and `docs/00-project/`.
- **Stage 1 (Completed):** Source-verified literature review, related-systems comparison matrix, `automerge v0.12.0` / Rust ecosystem verification, and `OBJ-1`–`OBJ-4` Problem-Gap Statement in `docs/01-research/`.
- **Next Up:** Stage 2 (`docs/02-requirements/`) — Requirements engineering, 36 actor-goal use cases (`UC-001`–`UC-036`), acceptance criteria, and end-to-end traceability matrix (`OBJ-2`).

### Stage 0 Exit-Criteria Checklist

- [x] Approved aim and all seven objectives (`OBJ-1`..`OBJ-7`) represented verbatim-aligned in [[Project-Charter]].
- [x] Confirmed facts strictly separated from `Proposed` decisions, `Assumption`s (`ASM-01`..`ASM-06`), `Open question`s (`OQ-01`..`OQ-06`), and `Out of scope` exclusions.
- [x] Canonical system actors (`ACT-1`..`ACT-5`) defined with explicit rationale for omitting account/auth actors.
- [x] Repository baseline (`ba3479b`, `.obsidian/`, Windows/Rust/Node/pnpm toolchain) verified and documented in [[Repository-Baseline]].
- [x] Vault conventions, frontmatter schema, zero placeholders, and valid Obsidian wikilinks verified across all Stage 0 notes.

### Stage 1 Exit-Criteria Checklist

- [x] All primary papers (`SRC-01`–`SRC-16`), official crate versions/APIs (`SRC-17`–`SRC-23`), and related-systems docs (`SRC-24`–`SRC-28`) verified via live web search with access date `2026-12-09`.
- [x] All 7 Stage 1 research themes synthesized in [[Literature-Review]] with explicit separation of `Source Evidence` and `Implication for Weft`.
- [x] 6-system comparison matrix and explicit `OBJ-1`–`OBJ-4` Problem-Gap Statement (explaining why raw Automerge is insufficient) documented in [[Related-Systems-Review]].
- [x] API verification discoveries (`automerge v0.12.0` `CommitOptions::with_message` commit-time scope, `Author` vs. `ActorId`, verified crate versions) captured in [[Open-Questions-and-Assumptions]].
