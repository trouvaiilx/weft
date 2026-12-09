---
title: Change Log
status: Active
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-0
  - changelog
  - governance
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[Repository-Baseline]]"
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
  - "[[2026-12-09-weft-design]]"
---

# Change Log

> **Status:** `Active` (Chronological record of major project baseline, scope, specification, and stage transitions)

---

| Date | Stage / Scope | Summary of Change | Reference / Commit |
|---|---|---|---|
| **2026-12-09** | Pre-Stage 0 | Initialized Git repository on `main` with empty 0-byte `README.md` (`ba3479b`) and Obsidian vault config under `.obsidian/`. | `ba3479b` / [[Repository-Baseline]] |
| **2026-12-09** | Stage 0 Entry | Added root `.gitignore`, populated `README.md`, mirrored approved outline in [[Project-Outline-Reference]], and committed approved [[2026-12-09-weft-design]]. | `9f1a6c8` / [[2026-12-09-weft-design]] |
| **2026-12-09** | Stage 0 Baseline | Created [[00-Home]] Obsidian dashboard and complete `docs/00-project/` baseline (`Documentation-Conventions`, `Repository-Baseline`, `Project-Charter` with `OBJ-1`..`OBJ-7`, `Scope-and-Boundaries`, `Stakeholders-and-Actors` with `ACT-1`..`ACT-5`, `Project-Glossary`, `Open-Questions-and-Assumptions` with `ASM-01`..`ASM-06` and `OQ-01`..`OQ-06`, and `Change-Log`). | `85f31f8` / [[00-Home]] |
| **2026-12-09** | Stage 1 Research | Completed verified Stage 1 deliverables under `docs/01-research/` (`Research-Plan`, `Source-Register` with 28 live-verified `SRC-01`–`SRC-28` entries accessed `2026-12-09`, `Literature-Review` covering all 7 themes + `automerge v0.12.0` / `tauri v2.13.0` APIs, and `Related-Systems-Review` with 6-system matrix and `OBJ-1`–`OBJ-4` Problem-Gap Statement); refined `ASM-06`, `OQ-01`..`OQ-06`, and added `OQ-07`–`OQ-08` in [[Open-Questions-and-Assumptions]]. | `da3216f` / [[Research-Plan]] |
| **2026-12-09** | Stage 2a Requirements | Specified [[Requirements-Overview]], [[Functional-Requirements]] (`FR-001`..`FR-032`), [[Non-Functional-Requirements]] (`NFR-001`..`NFR-012`), and [[Acceptance-Criteria]] (`AC-001`..`AC-044`), followed by epistemic-status, FR dependency DAG, and `FR-024`/`FR-028` refinements. | `d48bb61`, `8ed36b4` / [[Requirements-Overview]] |
| **2026-12-09** | Stage 2b Use Cases | Authored 36 distinct actor-goal use cases (`UC-001`..`UC-036`) across 5 domains with all 12 mandatory fields in [[Use-Case-Catalogue]] and Obsidian-compatible boundary & `includes`/`extends` Mermaid diagrams in [[Use-Case-Diagram]]. | `28bfa99` / [[Use-Case-Catalogue]] |
| **2026-12-09** | Stage 2c Traceability & Audit | Completed [[Requirements-Traceability-Matrix]] linking `OBJ-1..7 -> ACT-1..5 -> UC-001..036 -> FR-001..032 / NFR-001..012 -> AC-001..044 -> Planned Tests -> Evaluation Evidence` with 0 orphans, 0 uncovered objectives, and 0 out-of-scope leaks; harmonized `UC-001..` in [[Documentation-Conventions]] and synced [[00-Home]], [[Open-Questions-and-Assumptions]], and [[Change-Log]] for Stage 3 handoff. | `3609fdf` / [[Requirements-Traceability-Matrix]] |
| **2026-12-09** | Stage 0–2 Final Review Polish | Reconciled `OBJ-2`/`OBJ-3`/`OBJ-4`/`OBJ-7` summary coverage in [[Requirements-Traceability-Matrix]]; scoped `order_key` strictly to `Proposed` `FR-010`/`UC-009` and decoupled `UC-021`/`UC-034` cross-references; qualified `Weft (Target System)` (`Proposed`) in [[Related-Systems-Review]] and moved transport/discovery crate choices into implications in [[Literature-Review]]; replaced external specification citations and inline `.md` forward links with vault-native Obsidian wikilinks; polished [[Documentation-Conventions]], [[Project-Outline-Reference]], [[Source-Register]], [[Stakeholders-and-Actors]], [[Requirements-Overview]], [[Acceptance-Criteria]], and [[Use-Case-Diagram]]. | Final Fix Wave / [[Requirements-Traceability-Matrix]] |
