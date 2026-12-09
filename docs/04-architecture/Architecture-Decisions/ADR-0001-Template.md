---
title: "ADR-0001: Architecture Decision Record Template"
status: Confirmed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - template
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
---

# ADR-0001: Architecture Decision Record Template

## Status

`Confirmed` — Adopted as the canonical Architecture Decision Record (ADR) format for Stage 3b (`ADR-0002`–`ADR-0008`) and any subsequent architectural decisions across Stages 3–7.

---

## Context & Open Question

Weft's Stage 0–2 deliverables established explicit technical open questions (`OQ-01`–`OQ-04`, `OQ-06`–`OQ-08` in [[Open-Questions-and-Assumptions]]) alongside approved design constraints in [[Scope-and-Boundaries]], [[Functional-Requirements]], [[Non-Functional-Requirements]], and [[Component-Design]]. Resolving these choices requires a uniform, auditable decision format inside the Obsidian `docs/` vault that preserves epistemic honesty (`Confirmed`, `Proposed`, `Proposed — Pending Spike`, `Superseded`), surfaces concrete alternatives and trade-offs, and traces each decision directly to requirements, primary sources (`[SRC-*]`), and verification tests.

---

## Decision Drivers

- **Vault & Traceability Uniformity ([[Documentation-Conventions]]):** Every ADR must integrate cleanly with Obsidian via 6-field YAML frontmatter, valid Obsidian wikilinks (linking only to existing vault notes), and stable `ADR-NNNN` identifiers.
- **Epistemic Rigor:** Decisions requiring empirical validation (such as move-tree concurrency invariants or Automerge `0.12.0` API nuances) must distinguish provisional proposals (`Proposed — Pending Spike`) from verified decisions without fabricating guarantees.
- **Architectural Auditability (`OBJ-2`, `OBJ-7`):** Evaluators and team members must see which alternatives were evaluated, why they were rejected, what concrete Rust types or schemas were chosen, and how each decision will be tested.

---

## Alternatives Considered

### Option A: Unstructured Architecture Prose Inside Subsystem Specifications
- **Description:** Embed design choices directly inside Stage 3d subsystem documents (`Data-Model.md`, `Persistence-and-Transport.md`, etc.) without standalone ADR files.
- **Trade-offs:** Reduces file count slightly, *but* buries rejected alternatives, obscures which `OQ-*` question each choice resolves, and prevents tracking spike verification status independently per decision.

### Option B: Minimalist Nygard-Style ADRs (Context / Decision / Consequences Only)
- **Description:** Use 3-section plain Markdown notes without YAML frontmatter, explicit `Decision Drivers`, `Alternatives Considered`, or `Verification Plan`.
- **Trade-offs:** Fast to write, *but* fails to enforce multi-alternative trade-off comparison, breaks Obsidian vault frontmatter conventions ([[Documentation-Conventions]] §2), and omits explicit test/spike binding required for Stage 5 traceability.

### Option C: Standardized 7-Section Vault ADR Template (Chosen)
- **Description:** Pair the 6-field vault YAML frontmatter with seven fixed sections (`Status`, `Context & Open Question`, `Decision Drivers`, `Alternatives Considered`, `Decision`, `Consequences`, `Verification Plan`), supporting `Proposed — Pending Spike` gating for decisions verified in Stage 3c (`spikes/move-tree-spike/`).
- **Trade-offs:** Slightly higher initial authoring structure, *but* makes `OQ-*` resolution, trade-off analysis, and verification links programmatically auditable across the entire vault.

---

## Decision

Every Weft ADR under `docs/04-architecture/Architecture-Decisions/` uses the filename pattern `ADR-NNNN-Short-Kebab-Title.md` and strictly follows the canonical skeleton below:

```markdown
---
title: "ADR-NNNN: <Concise Decision Title>"
status: "<Confirmed | Proposed | Proposed — Pending Spike | Superseded>"
created: YYYY-MM-DD
updated: YYYY-MM-DD
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - <topic-tag>
related:
  - "[[ADR-0001-Template]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[Open-Questions-and-Assumptions]]"
---

# ADR-NNNN: <Concise Decision Title>

## Status

`<Confirmed | Proposed | Proposed — Pending Spike | Superseded>` — <One-line status note and target spike/implementation gate>.

---

## Context & Open Question

<State the architectural problem, exact `OQ-*` IDs resolved, relevant `FR-*`/`NFR-*`/`UC-*`/`AC-*` requirements, and verified constraints from `Literature-Review` or `Component-Design`.>

---

## Decision Drivers

- **<Driver 1>:** <Constraint or quality attribute driving the choice.>
- **<Driver 2>:** <Constraint or quality attribute driving the choice.>

---

## Alternatives Considered

### Option A: <Alternative Name>
- **Description:** <Mechanism summary.>
- **Trade-offs:** <Strengths and concrete reasons accepted or rejected.>

### Option B: <Alternative Name>
- **Description:** <Mechanism summary.>
- **Trade-offs:** <Strengths and concrete reasons accepted or rejected.>

---

## Decision

<Exact data structures, algorithms, protocols, crate pins, or invariants adopted, aligned with `Component-Design`.>

---

## Consequences

- **Positive:** <Benefits gained.>
- **Negative / Costs:** <Complexity, storage overhead, or operational limits introduced.>
- **Risks & Mitigations:** <Remaining corner cases and linked safeguards.>

---

## Verification Plan

- **Target Stage / Crate:** <Stage 3c spike, `weft-core`, `weft-sync`, `weft-eval`, or `apps/desktop`.>
- **Concrete Checks:** <Unit tests, `proptest` invariants, fault-injection tests, or `criterion` benchmarks verifying the decision.>
```

### Template Usage Rules

1. **No Placeholders:** Committed ADRs must contain zero unfinished-marker abbreviations; open unknowns belong in [[Open-Questions-and-Assumptions]].
2. **Wikilink Discipline:** Use Obsidian double-bracket wikilinks strictly for vault notes already present under `docs/`; reference future-stage markdown notes (such as Stage 3d specs `Data-Model.md` or Stage 5 evaluation plans) using inline code until those files exist.
3. **Immutability of Identifiers:** Once assigned, an `ADR-NNNN` ID is never reused. Superseding an ADR marks the prior file `Superseded` with a cross-link to its successor and logs the update in [[Change-Log]].

---

## Consequences

- **Positive:** All Stage 3b ADRs (`ADR-0002`–`ADR-0008`) share a consistent, machine-auditable structure linking `OQ-*`, `[SRC-*]`, `Component-Design` symbols, and verification criteria.
- **Negative / Costs:** Authors must maintain exact YAML fields and update `Status` fields when Stage 3c spikes or Stage 6 implementations verify provisional decisions.
- **Neutral:** Stage 3d subsystem specifications expand the chosen designs into pseudocode and diagrams without duplicating rejected-alternative analyses.

---

## Verification Plan

- **Vault Audit (Stage 3b):** PowerShell structural audit validates that all `ADR-*.md` files in `docs/04-architecture/Architecture-Decisions/` contain the 6 YAML frontmatter keys, all mandatory section headings, zero placeholder markers, and zero broken Obsidian wikilinks.
- **Lifecycle Audit (Stage 3c–6):** `ADR-0003` and `ADR-0004` transition from `Proposed — Pending Spike` to `Proposed (Empirically Validated by Move-Tree Spike)` only after `spikes/move-tree-spike/` passes all deterministic and `proptest` checks.
