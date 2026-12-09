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
  - "[[Project-Outline-Reference]]"
  - "[[2026-12-09-weft-design]]"
---

# Weft — Obsidian Vault Home

**Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust**

- **Course / Team:** BIT304 Final Year Project I — `E2400077`, `E2400067`, `E2400072` (`Confirmed`)
- **Current Stage:** `Stage 0 — Project Baseline` (Establishing baseline governance, scope, glossary, and vault structure before Stage 1 research)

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

## 2. Reference & Design Specifications

- [[Project-Outline-Reference]] — Exact reference copy of the approved BIT304 Project Outline (`Confirmed`).
- [[2026-12-09-weft-design]] — Approved system design specification capturing confirmed requirements, `[User decision]` product choices, and deferred builder items (`Approved`).
- [[2026-12-09-stage-0-to-2-foundations-research-requirements]] — Stage 0–2 implementation plan for baseline, literature/API research, and requirements engineering.

---

## 3. Stage Progression & Stage 0 Exit Criteria

- **Stage 0 (Current):** Baseline established in `docs/00-Home.md` and `docs/00-project/`.
- **Next Up:** Stage 1 (`docs/01-research/`) — Literature review, related-systems comparison, and official Automerge Rust API verification (`OBJ-1`); followed by Stage 2 (`docs/02-requirements/`) — Requirements & 30+ use cases (`OBJ-2`).

### Stage 0 Exit-Criteria Checklist

- [x] Approved aim and all seven objectives (`OBJ-1`..`OBJ-7`) represented verbatim-aligned in [[Project-Charter]].
- [x] Confirmed facts strictly separated from `Proposed` decisions, `Assumption`s (`ASM-01`..`ASM-06`), `Open question`s (`OQ-01`..`OQ-06`), and `Out of scope` exclusions.
- [x] Canonical system actors (`ACT-1`..`ACT-5`) defined with explicit rationale for omitting account/auth actors.
- [x] Repository baseline (`ba3479b`, `.obsidian/`, Windows/Rust/Node/pnpm toolchain) verified and documented in [[Repository-Baseline]].
- [x] Vault conventions, frontmatter schema, zero placeholders, and valid Obsidian wikilinks verified across all Stage 0 notes.
