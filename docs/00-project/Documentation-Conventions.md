---
title: Documentation Conventions
status: Confirmed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-0
  - conventions
  - obsidian
related:
  - "[[00-Home]]"
  - "[[Repository-Baseline]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Architecture-Overview]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Risk-Register]]"
  - "[[Test-Strategy]]"
---

# Documentation Conventions

> **Status:** `Confirmed` (Vault and traceability standard for Weft documentation across Stages 0–7)

This note defines the formatting, linking, identifier, and epistemic labeling standards used across the Weft `docs/` Obsidian vault.

---

## 1. Vault Root & Link Policy

- **Vault Root:** `.obsidian/` resides at the repository root (`c:\Users\Yuuji\weft`), so Obsidian resolves wikilinks relative to the entire repository while project documentation lives under `docs/`.
- **Internal Vault Links:** Use bare Obsidian wikilinks (for example, [[Project-Charter]] or [[Project-Charter#4. Project Objectives]]—never wrapped inside inline code backticks) when linking between notes inside `docs/`.
- **Existence Rule:** Only create wikilinks to notes that already exist inside `docs/`. Do not leave dangling links to planned future-stage notes; add links when those notes are created.
- **File & Repo Path Links:** When referencing source files, directories, or repository-root artifacts outside `docs/` (such as `README.md`, `.gitignore`, or future crate paths), use standard relative Markdown links or inline code paths rather than Obsidian wikilinks.
- **No Placeholders:** Do not leave placeholder markers (such as unfinished-marker abbreviations) in committed notes. Unknowns must be recorded explicitly as `Open question` or `Assumption` entries in [[Open-Questions-and-Assumptions]].

---

## 2. YAML Frontmatter Schema

Every documentation note under `docs/` must begin with YAML frontmatter containing these six fields *(note: `docs/superpowers/` spec and plan artifacts follow their own skill formats)*:

| Field | Format / Allowed Values | Purpose |
|---|---|---|
| `title` | Human-readable note title | Display heading and index label |
| `status` | `Confirmed`, `Proposed`, `Active`, `Approved`, `Draft`, `Pending Stage 7 Execution` | Note lifecycle / epistemic standing |
| `created` | `YYYY-MM-DD` | Initial creation date |
| `updated` | `YYYY-MM-DD` | Date of last substantive edit |
| `tags` | YAML list of lowercase tags (`weft`, `stage-0`, etc.) | Obsidian tag filtering |
| `related` | YAML list of quoted wikilink strings | Explicit graph connections between notes |

---

## 3. Stable Identifier Prefixes

Traceability across research, requirements, architecture, evaluation, and implementation relies on immutable, zero-padded or sequential prefixes:

| Prefix | Domain | Canonical Home |
|---|---|---|
| `OBJ-1`..`OBJ-7` | Approved FYP project objectives | [[Project-Charter]] |
| `ACT-1`..`ACT-5` | System actors (human, peer, subsystem, evaluator) | [[Stakeholders-and-Actors]] |
| `ASM-01`.. | Explicit working assumptions | [[Open-Questions-and-Assumptions]] |
| `OQ-01`.. | Unresolved technical or governance questions | [[Open-Questions-and-Assumptions]] |
| `SRC-01`.. | Verified literature and system sources (Stage 1) | [[Source-Register]] |
| `FR-001`.. | Atomic functional requirements (Stage 2) | [[Functional-Requirements]] |
| `NFR-001`.. | Measurable non-functional requirements (Stage 2) | [[Non-Functional-Requirements]] |
| `UC-001`.. | Actor-goal use cases (Stage 2) | [[Use-Case-Catalogue]] |
| `AC-001`.. | Testable acceptance criteria (Stage 2) | [[Acceptance-Criteria]] |
| `ADR-0001`..`ADR-0013` | Architecture Decision Records (Stage 3; `ADR-0009` Stage 6d; `ADR-0010` Stage 6e; `ADR-0011` Stage 6f; `ADR-0012` split view; `ADR-0013` clashing edits) | [[Architecture-Overview]] ([[ADR-0001-Template]]–[[ADR-0013-Clashing-Edits]]) |
| `WBS-0`..`WBS-7` | Work Breakdown Structure packages (Stage 4; `WBS-5.6` Stage 6d; `WBS-5.7` Stage 6e; `WBS-5.8` Stage 6f) | [[Work-Breakdown-Structure]] |
| `M0`..`M7` | Provisional delivery milestones (`M0`..`M7c`, Stage 4; `M7a.1` Stage 6d; `M7a.2` Stage 6e; `M7a.3` Stage 6f) | [[Milestones-and-Roadmap]] |
| `RISK-01`..`RISK-18` | Technical, schedule, and study risks (Stage 4; `RISK-13` Stage 6d; `RISK-14` Stage 6e; `RISK-15`..`RISK-18` Stage 6f) | [[Risk-Register]] |
| `TEST-001`.. | Verification test cases and evaluation suites (Stage 5) | [[Test-Strategy]] |

**Rule:** Never silently renumber or recycle retired IDs. If an item is superseded or removed, mark its status explicitly and record the change in [[Change-Log]].

---

## 4. Epistemic Status Labels

Every requirement, claim, architectural choice, or open item must carry an accurate epistemic label distinguishing verified facts from provisional or unverified statements:

| Label | Meaning | Usage Rule |
|---|---|---|
| `Confirmed` | Verified directly from [[Project-Outline-Reference]], verified repository/tool state, or primary empirical/API evidence | Use only for directly verified facts |
| `Proposed` | Approved design direction or provisional engineering choice (including `[User decision]` and `[Agent call]` items in [[2026-12-09-weft-design]]) pending implementation/ADR validation | Do not upgrade to `Confirmed` until verified in architecture/code |
| `Assumption` | Working premise adopted to unblock planning/design that has not yet been empirically validated | Must carry validation plan in [[Open-Questions-and-Assumptions]] |
| `Open question` | Unresolved design, dependency, or governance question | Must specify impact and target resolution stage |
| `Out of scope` | Explicitly excluded capability, non-goal, or anti-goal | Recorded in [[Scope-and-Boundaries]] to prevent scope creep |

---

## 5. Mermaid & Prose Guidelines

- **Mermaid Compatibility:** Use standard GitHub/Obsidian Mermaid blocks (`flowchart TD`, `flowchart LR`, `sequenceDiagram`, `stateDiagram-v2`, `classDiagram`) without HTML tags in node labels. Quote labels that include parentheses, slashes, or colons (for example, `id["Label (Detail)"]`).
- **Modular Notes:** Keep each note focused on a single concern. Link to canonical definitions via Obsidian wikilinks rather than duplicating long narrative blocks across multiple notes.
- **No Fabricated Evidence:** Never invent benchmark figures, citations, API signatures, or study data. Mark unverified technical choices as `Proposed`, `Assumption`, or `Open question` until verified.
