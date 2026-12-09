# Weft Stages 0–2 (Baseline, Research & Requirements) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Establish Weft's Git/Obsidian repository baseline (Stage 0), produce a source-verified literature and related-systems review with current Rust/Automerge/Tauri API verification (Stage 1), and author a traceable requirements specification with 36 distinct use cases (Stage 2).

**Architecture:** Modular Obsidian-compatible Markdown vault rooted at `docs/` (with `.obsidian/` at the repository root) enforcing strict end-to-end ID traceability (`OBJ-* -> ACT-* -> UC-* -> FR-*/NFR-* -> AC-* -> Test -> Evaluation`) prior to Stage 3 architecture ADRs and Stage 6 Rust/Tauri implementation.

**Tech Stack:** Git, Obsidian-compatible Markdown + YAML frontmatter + `[[Wikilinks]]` + Mermaid diagrams, Windows PowerShell 5.1 verification scripts, live web search (`search_web`) for primary literature and current crate/framework API verification.

**Spec:** `docs/superpowers/specs/2026-12-09-weft-design.md`

---

## Scope Decomposition (5-Plan Roadmap)

Because Weft is a multi-stage academic software-engineering project, implementation is decomposed into five gated plans aligned to the Master Prompt stages:

1. **Plan 1 (this document) — Stages 0–2:** Repo hygiene, Obsidian vault baseline, verified literature/API research, FRs/NFRs, 36 Use Cases, and Traceability Matrix.
2. **Plan 2 — Stages 3–5:** Architecture docs, Mermaid diagrams, ADRs (including technical spike on tree move/cycle resolution), WBS/milestones/risks, and Test/Benchmark/Diff-Accuracy/Usability protocols.
3. **Plan 3 — Stage 6a:** Cargo workspace, `weft-core` (Automerge node-map, deterministic tree projection, local `last_seen`, hybrid semantic diff, rationale checkpoints, persistence) and `weft-eval` (`proptest`, `criterion`, diff-accuracy harness).
4. **Plan 4 — Stage 6b:** `weft-sync` direct LAN WebSocket/TCP transport, session-shared document catalog pull, `.weft` export/import, optional mDNS discovery, and interrupted-sync recovery.
5. **Plan 5 — Stages 6c & 7:** Tauri v2 + React/TypeScript/Vite desktop app (designed with the `impeccable` skill and user approvals on UI/UX choices), Silent-Merge Study Mode, full Stage 7 verification, evaluation runs, and final report/findings.

---

## Global Constraints

- **Project identity:** *Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust* (BIT304 Final Year Project I; team IDs `E2400077`, `E2400067`, `E2400072`; repository root `c:\Users\Yuuji\weft`).
- **Verified toolchain & targets:** Windows host (`rustc 1.98.1`, `cargo 1.98.1`, Node `v24.21.0`, `pnpm 12.11.2`); cross-platform evaluation targets Windows, macOS, and Linux.
- **Non-negotiable exclusions:** No cloud backend or hosted relay, no user accounts/authentication/roles/permissions, no real-time cursors/comments/notifications/rich-text/binary attachments, no pre-merge PR gating, no selective per-change revert, no inferred author intent, no Tauri dependencies in `weft-core`, and no fabricated citations, thresholds, benchmark numbers, or usability data.
- **Stage gating & ethics:** Stages 0–4 deliverables precede Stage 6 product implementation; usability study execution is gated on university/supervisor ethics approval and participant consent.
- **Epistemic labeling:** Clearly separate **Confirmed**, **Proposed**, **Assumption**, **Open question**, and **Out of scope**; never silently promote proposals or assumptions into confirmed requirements.
- **Obsidian vault conventions:** All substantial notes in `docs/` use YAML frontmatter (`title`, `status`, `created: 2026-12-09`, `updated: 2026-12-09`, `tags`, `related`), Obsidian `[[Wikilinks]]`, stable IDs (`OBJ-`, `ACT-`, `SRC-`, `FR-`, `NFR-`, `UC-`, `AC-`, `ADR-`, `RISK-`), Mermaid diagrams with prose explanations, and no empty placeholder files.
- **Software engineering & shell discipline:** Maintain `.gitignore` (excluding `target/`, `node_modules/`, `dist/`, `.obsidian/workspace.json`), commit incrementally per task (do not push unless asked), and write verification commands in Windows PowerShell 5.1 syntax (no `&&`/`||`, no POSIX `grep`/`head`).

---

## Review Focus

The five failure modes most likely to invalidate Stage 0–2 deliverables—each pinned to an explicit automated or audit step in its owning task:

1. **Fabricated citations or stale API claims** (unverified papers, guessed `automerge`/`tauri` APIs) -> pinned in **Task 3, Step 5** (`Source-Register.md` audit verifying every `SRC-*` citation has a live `search_web`-verified URL/DOI and access date `2026-12-09`).
2. **Scope creep leaking excluded features into approved specs** (`cloud`, `account login`, `selective revert`, `inferred intent`) -> pinned in **Task 4, Step 5** and **Task 5, Step 3** (negative-assertion scans on `Functional-Requirements.md` and `Use-Case-Catalogue.md`, plus explicit exclusions table in Task 2 `Scope-and-Boundaries.md`).
3. **Duplicate, padded, or incomplete use cases dropping valid count below 30** -> pinned in **Task 5, Step 3** (PowerShell parser confirming exactly 36 unique `UC-001`..`UC-036` entries, each containing all 12 mandatory Master Prompt subsections including alternate/exception flows).
4. **Untestable or vague requirements** (unqualified `fast`, `secure`, `user-friendly`, `seamless`, `efficient`, or arbitrary numeric thresholds) -> pinned in **Task 4, Step 5** (PowerShell wording scan requiring measurable verification criteria and graduated workload methodology).
5. **Broken Obsidian `[[Wikilinks]]` or orphaned traceability IDs** (`OBJ-*`, `ACT-*`, `UC-*`, `FR-*`, `NFR-*`, `AC-*`) -> pinned in **Task 2, Step 4** and **Task 6, Step 3** (PowerShell cross-reference audit confirming 100% file resolution and zero orphaned IDs).

---

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `.gitignore` | Task 1 | Ignore Rust/Node/Tauri build artifacts and ephemeral `.obsidian/workspace.json` |
| `README.md` | Task 1 | Concise repository overview, current stage status, and link to `docs/00-Home.md` |
| `docs/00-project/Project-Outline-Reference.md` | Task 1 | Verbatim preservation of the approved BIT304 outline inside the repo |
| `docs/00-Home.md` | Tasks 2, 3, 6 | Obsidian vault entry point indexing status, stages, and core project notes |
| `docs/00-project/Repository-Baseline.md` | Task 2 | Verified initial repo, Git, `.obsidian/`, and toolchain inventory |
| `docs/00-project/Project-Charter.md` | Task 2 | Formal problem, aim, `OBJ-1`..`OBJ-7`, success criteria, and team context |
| `docs/00-project/Scope-and-Boundaries.md` | Task 2 | Confirmed in-scope features, non-goals, anti-goals, and design boundaries |
| `docs/00-project/Stakeholders-and-Actors.md` | Task 2 | Stakeholders and `ACT-1`..`ACT-5` definitions + local identity framing |
| `docs/00-project/Project-Glossary.md` | Task 2 | Canonical domain terms, CRDT/Automerge terminology, and acronym definitions |
| `docs/00-project/Documentation-Conventions.md` | Task 2 | Frontmatter schema, `[[Wikilink]]` rules, ID prefixes, and Mermaid standards |
| `docs/00-project/Open-Questions-and-Assumptions.md` | Tasks 2, 3, 6 | Living register of `Proposed`, `Assumption`, and `Open question` items |
| `docs/00-project/Change-Log.md` | Tasks 2, 3, 6 | Chronological record of specification and stage milestones |
| `docs/01-research/Research-Plan.md` | Task 3 | Research questions, search strategy, and inclusion criteria across 7 themes |
| `docs/01-research/Source-Register.md` | Task 3 | Verified bibliography (`SRC-01`..`SRC-15+`) with URL/DOI and access dates |
| `docs/01-research/Literature-Review.md` | Task 3 | Synthesis of local-first, CRDTs, Automerge API, tree moves, semantic diffs, testing |
| `docs/01-research/Related-Systems-Review.md` | Task 3 | Comparison matrix (Notion, Obsidian, Automerge, Yjs, Git, Google Docs) + problem gap |
| `docs/02-requirements/Requirements-Overview.md` | Task 4 | Requirement taxonomy, MoSCoW definitions, release tiers (MVP vs. post-MVP/research) |
| `docs/02-requirements/Functional-Requirements.md` | Task 4 | Atomic, testable `FR-001`..`FR-032` mapped to `OBJ-*`, `UC-*`, and `AC-*` |
| `docs/02-requirements/Non-Functional-Requirements.md` | Task 4 | Verifiable `NFR-001`..`NFR-012` covering correctness, offline, scale, usability, modularity |
| `docs/02-requirements/Acceptance-Criteria.md` | Task 4 | Observable pass/fail criteria `AC-001`..`AC-044` linked to FRs/NFRs and UCs |
| `docs/02-requirements/Use-Case-Catalogue.md` | Task 5 | 36 fully specified actor-goal use cases (`UC-001`..`UC-036`) with all 12 fields |
| `docs/02-requirements/Use-Case-Diagram.md` | Task 5 | Obsidian Mermaid overview grouped by domain + UML notation limitation note |
| `docs/02-requirements/Requirements-Traceability-Matrix.md` | Task 6 | Full `OBJ -> ACT -> UC -> FR/NFR -> AC -> Test -> Eval` matrix and consistency audit |

---

### Task 1: Repository Hygiene, `.gitignore`, Approved Spec & `README.md`

**Files:**
- Create: `.gitignore`
- Create: `docs/00-project/Project-Outline-Reference.md`
- Modify: `README.md` (currently 0 bytes)
- Stage existing modified spec: `docs/superpowers/specs/2026-12-09-weft-design.md`

**Interfaces:**
- Consumes: `c:\Users\Yuuji\Downloads\E2400077_E2400067_E2400072_BIT304 - Project Outline.md`, `docs/superpowers/specs/2026-12-09-weft-design.md`
- Produces: Clean `.gitignore` rules, concise `README.md` linking `docs/00-Home.md`, and repo-local `Project-Outline-Reference.md` for offline provenance.

- [ ] **Step 1: Create `.gitignore`**

Write `.gitignore` ignoring:
- Rust/Cargo: `target/`, `**/*.rs.bk`
- Node/pnpm/Frontend: `node_modules/`, `dist/`, `.pnpm-store/`, `*.tsbuildinfo`
- Tauri/Desktop local state: `apps/desktop/src-tauri/target/`, `apps/desktop/src-tauri/gen/`
- Obsidian ephemeral UI state: `.obsidian/workspace.json`, `.obsidian/workspace-mobile.json`, `.obsidian/cache`
- OS/Editor noise: `.DS_Store`, `Thumbs.db`, `*.swp`, `.vscode/*`, `!.vscode/extensions.json`, `!.vscode/settings.json`

- [ ] **Step 2: Preserve the BIT304 outline verbatim in `docs/00-project/Project-Outline-Reference.md`**

Create `docs/00-project/Project-Outline-Reference.md` with YAML frontmatter (`title`, `status: confirmed`, `created: 2026-12-09`, `updated: 2026-12-09`, `tags: [fyp, reference, outline]`), a one-line provenance note stating it is an exact reference copy of `E2400077_E2400067_E2400072_BIT304 - Project Outline.md`, and the verbatim outline contents.

- [ ] **Step 3: Update `README.md`**

Write a concise `README.md` (under 60 lines) containing:
- Project title and working name (**Weft**).
- 2-sentence summary of the offline-first, review-oriented hierarchical sync layer on Automerge in Rust + Tauri.
- Current project status (`Stage 0–2 Planning / Documentation Baseline`; no product code scaffolded yet).
- Link to the Obsidian vault entry point (`docs/00-Home.md`) and approved design spec (`docs/superpowers/specs/2026-12-09-weft-design.md`).

- [ ] **Step 4: Verify `.gitignore` and commit Task 1**

Run:
```powershell
git check-ignore -v .obsidian/workspace.json target/ node_modules/ dist/
if ($LASTEXITCODE -ne 0) { throw "gitignore rule missing" }
Get-Item .gitignore, README.md, docs/00-project/Project-Outline-Reference.md, docs/superpowers/specs/2026-12-09-weft-design.md | Select-Object Name, Length
```
Expected: All 4 paths match ignore rules in `.gitignore`; all 4 tracked files exist and are non-empty.

Commit:
```powershell
git add .gitignore README.md docs/00-project/Project-Outline-Reference.md docs/superpowers/specs/2026-12-09-weft-design.md
git commit -m "chore: add gitignore, README, outline reference, and approved design spec"
```

---

### Task 2: Stage 0 — Obsidian Vault Home & Project Baseline (`docs/00-Home.md` and `docs/00-project/`)

**Files:**
- Create: `docs/00-Home.md`
- Create: `docs/00-project/Repository-Baseline.md`
- Create: `docs/00-project/Project-Charter.md`
- Create: `docs/00-project/Scope-and-Boundaries.md`
- Create: `docs/00-project/Stakeholders-and-Actors.md`
- Create: `docs/00-project/Project-Glossary.md`
- Create: `docs/00-project/Documentation-Conventions.md`
- Create: `docs/00-project/Open-Questions-and-Assumptions.md`
- Create: `docs/00-project/Change-Log.md`

**Interfaces:**
- Consumes: `docs/00-project/Project-Outline-Reference.md`, `docs/superpowers/specs/2026-12-09-weft-design.md`
- Produces: Canonical IDs `OBJ-1`..`OBJ-7`, `ACT-1`..`ACT-5`, `ASM-*` / `OQ-*`, and Obsidian vault index `docs/00-Home.md`.

- [ ] **Step 1: Write `docs/00-project/Documentation-Conventions.md` and `docs/00-project/Repository-Baseline.md`**

- `Documentation-Conventions.md`: Document YAML frontmatter fields (`title`, `status`, `created`, `updated`, `tags`, `related`), `[[Wikilinks]]` + relative Markdown link policy (accounting for `.obsidian/` at repo root), stable ID prefixes (`OBJ-`, `ACT-`, `SRC-`, `FR-`, `NFR-`, `UC-`, `AC-`, `ADR-`, `RISK-`, `ASM-`, `OQ-`), epistemic status labels (`Confirmed`, `Proposed`, `Assumption`, `Open question`, `Out of scope`), and Mermaid + prose rules.
- `Repository-Baseline.md`: Record verified initial baseline (`ba3479b`, 0-byte `README.md`, `.obsidian/` at repo root, Windows host, `rustc 1.98.1`, `cargo 1.98.1`, Node `v24.21.0`, `pnpm 12.11.2`, no pre-existing Rust/JS dependencies).

- [ ] **Step 2: Write `docs/00-project/Project-Charter.md`, `docs/00-project/Scope-and-Boundaries.md`, and `docs/00-project/Stakeholders-and-Actors.md`**

- `Project-Charter.md`: BIT304 identity, problem analysis, aim, and verbatim-aligned objectives with stable IDs **`OBJ-1`** through **`OBJ-7`**.
- `Scope-and-Boundaries.md`: Explicit table separating Confirmed In-Scope, Approved User Decisions (post-merge catch-up review, titled plain-text tree, direct LAN P2P + optional mDNS, optional author rationale notes, subtree delete + concurrent child rescue, on-demand sync), and Out-of-Scope / Non-Goals / Anti-Goals.
- `Stakeholders-and-Actors.md`:
  - Primary/secondary stakeholders (FYP students `E2400077`/`E2400067`/`E2400072`, academic supervisor/examiners, usability study volunteer participants).
  - System actors: **`ACT-1`** Local Document User, **`ACT-2`** Collaborating LAN Peer, **`ACT-3`** Local Persistence Subsystem, **`ACT-4`** LAN Sync Transport, **`ACT-5`** Test Harness / Evaluator. Explain explicitly why no Admin/Account/Auth actor exists and define local `ActorId` + `display_name` identity framing.

- [ ] **Step 3: Write `Project-Glossary.md`, `Open-Questions-and-Assumptions.md`, `Change-Log.md`, and `docs/00-Home.md`**

- `Project-Glossary.md`: Define CRDT, Automerge, `ActorId`, `ChangeHash` / Heads, `last_seen_heads`, `target_heads`, Tombstone, Fractional Indexing, Tree Projection, Semantic Diff, Change Digest, Silent-Merge Mode, Post-Merge Catch-Up Review, Local-First, Tauri.
- `Open-Questions-and-Assumptions.md`: Seed `ASM-01`..`ASM-06` and `OQ-01`..`OQ-06` (e.g., move-tree cycle tie-breaking rule, Automerge rationale-batch metadata strategy, persistence backend atomic files vs. SQLite, university ethics approval timeline, pinned crate versions) labeled `Assumption` or `Open question`—never `Confirmed`.
- `Change-Log.md`: Initial entries for `2026-12-09` design approval and Stage 0 baseline creation.
- `docs/00-Home.md`: Clean Obsidian dashboard linking only to files that actually exist in `docs/` (`[[Project-Charter]]`, `[[Scope-and-Boundaries]]`, `[[Stakeholders-and-Actors]]`, `[[Repository-Baseline]]`, `[[Project-Glossary]]`, `[[Documentation-Conventions]]`, `[[Open-Questions-and-Assumptions]]`, `[[Change-Log]]`, plus `[[2026-12-09-weft-design]]`), with current stage status and Stage 0 exit-criteria checklist.

- [ ] **Step 4: Verify Stage 0 completeness, `[[Wikilinks]]`, and scope hygiene, then commit**

Run:
```powershell
$files = @(
  'docs/00-Home.md',
  'docs/00-project/Repository-Baseline.md',
  'docs/00-project/Project-Charter.md',
  'docs/00-project/Scope-and-Boundaries.md',
  'docs/00-project/Stakeholders-and-Actors.md',
  'docs/00-project/Project-Glossary.md',
  'docs/00-project/Documentation-Conventions.md',
  'docs/00-project/Open-Questions-and-Assumptions.md',
  'docs/00-project/Change-Log.md'
)
foreach ($f in $files) {
  $raw = Get-Content $f -Raw
  if (-not ($raw -match '^---\r?\n[\s\S]*?\r?\n---')) { throw "Missing YAML frontmatter in $f" }
  if ($raw -match '\b(TBD|TODO)\b') { throw "Found placeholder in $f" }
}
$charter = Get-Content 'docs/00-project/Project-Charter.md' -Raw
1..7 | ForEach-Object { if ($charter -notmatch "OBJ-$_") { throw "Missing OBJ-$_" } }
$allDocs = Get-ChildItem docs -Recurse -File -Filter *.md
$names = $allDocs | ForEach-Object { $_.BaseName }
foreach ($f in $files) {
  $raw = Get-Content $f -Raw
  [regex]::Matches($raw, '\[\[([^\]|#]+)') | ForEach-Object {
    $target = $_.Groups[1].Value.Trim()
    if ($names -notcontains $target) { throw "Broken wikilink [[$target]] in $f" }
  }
}
Write-Output "STAGE0_AUDIT_OK"
```
Expected: Prints `STAGE0_AUDIT_OK` with exit code 0.

Commit:
```powershell
git add docs/00-Home.md docs/00-project/
git commit -m "docs(stage-0): establish Obsidian vault home and project baseline"
```

---

### Task 3: Stage 1 — Research Plan & Source-Verified Literature / Related-Systems Review (`docs/01-research/`)

**Files:**
- Create: `docs/01-research/Research-Plan.md`
- Create: `docs/01-research/Source-Register.md`
- Create: `docs/01-research/Literature-Review.md`
- Create: `docs/01-research/Related-Systems-Review.md`
- Modify: `docs/00-Home.md`, `docs/00-project/Open-Questions-and-Assumptions.md`, `docs/00-project/Change-Log.md`

**Interfaces:**
- Consumes: `docs/00-project/Project-Charter.md` (`OBJ-1`..`OBJ-7`), `docs/superpowers/specs/2026-12-09-weft-design.md`
- Produces: Verified bibliographic register `SRC-01`..`SRC-15+` and explicit problem-gap + design implications feeding Stage 2 (`FR-*`/`NFR-*`) and Stage 3 (`ADR-*`).

- [ ] **Step 1: Run live `search_web` verification for all primary sources and current crate/framework APIs**

Execute targeted `search_web` queries to verify exact titles, authors, publication venues, years, DOIs/URLs, and current 2026 crate/tool versions before writing any research prose:
1. Kleppmann et al. (2019) *"Local-First Software: You Own Your Data, in spite of the Cloud"* (Onward! 2019 DOI/URL).
2. Shapiro et al. (2011) *"Conflict-Free Replicated Data Types"* (SSS 2011 / INRIA TR).
3. Kleppmann, Mulligan, Gomes, Beresford (2021/2022) *"A Highly-Available Move Operation for Replicated Trees"* (IEEE TPDS DOI/URL).
4. Official `automerge` Rust crate (crates.io / docs.rs / automerge.org): verify latest stable crate version, `AutoCommit`/`Automerge`, `sync::State`, `get_changes`, `ActorId`, and `CommitOptions` / `with_message` (`commit_with`).
5. Tree/hierarchical diff & collaborative change-awareness literature (e.g., Chawathe et al. 1996, Falleri et al. 2014 GumTree, and peer-reviewed awareness/change-tracking studies in collaborative editors).
6. Current official versions/docs for `tauri` (v2), `proptest`, `criterion`, `tokio-tungstenite`, `mdns-sd`, plus official docs/capabilities of related systems (Yjs, Git, Notion, Obsidian).

- [ ] **Step 2: Author `docs/01-research/Research-Plan.md` and `docs/01-research/Source-Register.md`**

- `Research-Plan.md`: Define research questions mapped to `OBJ-1`..`OBJ-6`, search strings, source inclusion/credibility criteria (peer-reviewed > official specs/docs > grey literature), and explicit epistemic distinction between *what a source demonstrates* and *Weft design interpretation*.
- `Source-Register.md`: Table + entries for `SRC-01` through `SRC-15+` containing exact `ID`, `Authors`, `Year`, `Title`, `Venue / Publisher`, `Verified Version/DOI/URL`, `Access Date (2026-12-09)`, and `Relevance`. Never include an unverified citation.

- [ ] **Step 3: Author `docs/01-research/Literature-Review.md` and `docs/01-research/Related-Systems-Review.md`**

- `Literature-Review.md`: Cover all 7 Master Prompt Stage 1 topics (local-first software, CRDT convergence fundamentals, Automerge Rust model/history/sync/actors/commit messages, replicated tree moves & cycle resolution, tree diffing/awareness/provenance, collaborative & VCS change-review workflows, CRDT property-based & benchmark evaluation). Cite every claim with `[SRC-XX]` and explicitly separate *Source Evidence* from *Implication for Weft*.
- `Related-Systems-Review.md`: Comparison matrix evaluating **Notion**, **Google Docs**, **Obsidian (+ Git/Sync)**, **Yjs**, **Raw Automerge**, and **Git** across dimensions: *Offline-First Local Ownership*, *CRDT Convergence*, *Hierarchical Move Support*, *Attributed Catch-Up Digest*, *Optional Rationale ("Why")*, and *LAN P2P Without Cloud*. Conclude with a concise **Problem-Gap Statement** tied directly to `OBJ-1`..`OBJ-4` explaining why Automerge alone is insufficient.

- [ ] **Step 4: Update `docs/00-Home.md`, `Open-Questions-and-Assumptions.md`, and `Change-Log.md`**

Add Stage 1 links to `docs/00-Home.md`, record any API findings or remaining unknowns (e.g., Automerge `commit_with` grouping options) in `Open-Questions-and-Assumptions.md`, and append Stage 1 completion to `Change-Log.md`.

- [ ] **Step 5: Verify `Source-Register.md` integrity and zero unverified citations, then commit**

Run:
```powershell
$reg = Get-Content 'docs/01-research/Source-Register.md' -Raw
$defined = [regex]::Matches($reg, '\bSRC-(\d+)\b') | ForEach-Object { $_.Value } | Sort-Object -Unique
if ($defined.Count -lt 12) { throw "Expected at least 12 verified sources, found $($defined.Count)" }
if ($reg -notmatch '2026-12-09') { throw "Missing verified access date 2026-12-09" }
if ($reg -notmatch 'https?://|10\.\d{4,9}/') { throw "Missing verified URLs or DOIs in Source-Register" }
foreach ($doc in @('docs/01-research/Literature-Review.md', 'docs/01-research/Related-Systems-Review.md')) {
  $txt = Get-Content $doc -Raw
  $cited = [regex]::Matches($txt, '\bSRC-(\d+)\b') | ForEach-Object { $_.Value } | Sort-Object -Unique
  if ($cited.Count -eq 0) { throw "No citations found in $doc" }
  foreach ($c in $cited) {
    if ($defined -notcontains $c) { throw "Undefined citation $c in $doc" }
  }
}
Write-Output "STAGE1_AUDIT_OK ($($defined.Count) sources)"
```
Expected: Prints `STAGE1_AUDIT_OK` with exit code 0.

Commit:
```powershell
git add docs/01-research/ docs/00-Home.md docs/00-project/Open-Questions-and-Assumptions.md docs/00-project/Change-Log.md
git commit -m "docs(stage-1): complete verified literature and related-systems review"
```

---

### Task 4: Stage 2a — Requirements Overview, Functional (`FR-*`), Non-Functional (`NFR-*`) & Acceptance Criteria (`AC-*`)

**Files:**
- Create: `docs/02-requirements/Requirements-Overview.md`
- Create: `docs/02-requirements/Functional-Requirements.md`
- Create: `docs/02-requirements/Non-Functional-Requirements.md`
- Create: `docs/02-requirements/Acceptance-Criteria.md`

**Interfaces:**
- Consumes: `docs/00-project/Project-Charter.md` (`OBJ-1`..`OBJ-7`), `docs/00-project/Stakeholders-and-Actors.md` (`ACT-1`..`ACT-5`), `docs/01-research/*`
- Produces: `FR-001`..`FR-032`, `NFR-001`..`NFR-012`, `AC-001`..`AC-044` consumed by Task 5 (`Use-Case-Catalogue.md`) and Task 6 (`Requirements-Traceability-Matrix.md`).

- [ ] **Step 1: Write `docs/02-requirements/Requirements-Overview.md`**

Define requirement categories, MoSCoW prioritization rules (`Must`, `Should`, `Could`, `Won't`), release tiers (`MVP` vs. `Evaluation/Extended` vs. `Out of Scope`), and explicit exclusion summary (cloud relay, accounts, selective revert, pre-merge PR gating, inferred intent).

- [ ] **Step 2: Write `docs/02-requirements/Functional-Requirements.md` (`FR-001`..`FR-032`)**

Author 32 atomic, testable FRs using `"The system shall..."` across 7 cohesive groups, each recording `ID & Name`, `Statement`, `Rationale / Objective (OBJ-*)`, `MoSCoW Priority`, `Acceptance Criteria (AC-*)`, `Related Use Cases (UC-*)`, and `Status` (`Approved` or `Proposed`):
- `FR-001`..`FR-004`: Workspace & hierarchical document lifecycle (create, open, navigate tree, multi-document isolation by `DocumentId`).
- `FR-005`..`FR-010`: Node & tree mutations (`add` root/child, `edit` Automerge `Text`, `rename` title, `delete` subtree tombstone, `move` reparent, reorder siblings via `order_key`).
- `FR-011`..`FR-014`: Offline-first durability & crash recovery (continuous debounced auto-commit, local persistence outside network, non-blocking offline detection, safe reload & storage-error handling).
- `FR-015`..`FR-020`: Direct LAN P2P sync & convergence (local `display_name` + `ActorId` identity, manual `IP:port`, optional mDNS discovery, session-shared document catalog pull, on-demand Automerge `sync::State` exchange, interrupted transfer resume).
- `FR-021`..`FR-023`: Concurrent structural-op projection (deterministic `Text`/title convergence, deterministic move-cycle resolution, concurrent delete + child rescue & conflict flagging).
- `FR-024`..`FR-030`: Review layer, `last_seen` & semantic diff (local per-user `last_seen_heads` initialized on first join, exclusion of solo self-authored edits from backlog, optional rationale note checkpointing, hybrid semantic diff classifying `add`/`delete`/`rename`/`edit`/`move` + old/new move paths, honest actor attribution + missing-note/unknown-actor indicators + multi-author compound flagging, jump-to-node / tombstoned view, snapshot-locked "Mark reviewed" preserving mid-review arrivals).
- `FR-031`..`FR-032`: Evaluation & portability support (`.weft` local backup export/import + Silent-Merge Study Mode toggle; headless evaluation & scenario runner API in `weft-core`/`weft-eval`).

- [ ] **Step 3: Write `docs/02-requirements/Non-Functional-Requirements.md` (`NFR-001`..`NFR-012`)**

Author 12 verifiable NFRs (`NFR-001`..`NFR-012`) covering:
- `NFR-001` Deterministic CRDT convergence under arbitrary sync order
- `NFR-002` Tree structural invariants (acyclic, valid parent/child refs, deterministic ordering)
- `NFR-003` Offline availability (zero network calls required for local authoring/review)
- `NFR-004` Persistence durability and interrupted-sync recovery
- `NFR-005` Scalability & graduated performance characterization (sync latency, memory RSS, storage growth across `50/500/2000` nodes & `100/1000/10000` changes—explicitly noting no arbitrary unverified thresholds per Master Prompt §2.3)
- `NFR-006` Semantic diff accuracy (measured via ground-truth precision, recall, F1, and explicit ambiguity handling)
- `NFR-007` Epistemic honesty in attribution & rationale (no fabricated authors or intent)
- `NFR-008` Core/UI architectural separation (zero Tauri dependencies in `weft-core`)
- `NFR-009` Cross-platform compatibility (Windows, macOS, Linux build & sync verification)
- `NFR-010` Local-first privacy & safe diagnostics (no automatic external telemetry; logs omit sensitive node text by default)
- `NFR-011` Reproducibility (pinned dependencies, fixed RNG seeds for `proptest`, documented benchmark environment)
- `NFR-012` Comparative usability & learnability (within-subjects time and accuracy comparison in ethics-gated study)

- [ ] **Step 4: Write `docs/02-requirements/Acceptance-Criteria.md` (`AC-001`..`AC-044`)**

Define concrete Given/When/Then observable criteria `AC-001`..`AC-044` covering every `FR-001`..`FR-032` and `NFR-001`..`NFR-012`.

- [ ] **Step 5: Run automated requirements quality & anti-bloat verification, then commit**

Run:
```powershell
$frText = Get-Content 'docs/02-requirements/Functional-Requirements.md' -Raw
$nfrText = Get-Content 'docs/02-requirements/Non-Functional-Requirements.md' -Raw
$acText = Get-Content 'docs/02-requirements/Acceptance-Criteria.md' -Raw
1..32 | ForEach-Object {
  $id = ('FR-{0:D3}' -f $_)
  if ($frText -notmatch $id) { throw "Missing $id" }
}
1..12 | ForEach-Object {
  $id = ('NFR-{0:D3}' -f $_)
  if ($nfrText -notmatch $id) { throw "Missing $id" }
}
1..44 | ForEach-Object {
  $id = ('AC-{0:D3}' -f $_)
  if ($acText -notmatch $id) { throw "Missing $id" }
}
$frCount = ([regex]::Matches($frText, '(?m)^###\s+FR-\d{3}')).Count
$shallCount = ([regex]::Matches($frText, 'The system shall')).Count
if ($frCount -ne 32 -or $shallCount -lt 32) { throw "FR count ($frCount) or 'The system shall' count ($shallCount) mismatch" }
if ($frText -match '\b(fast|seamless|user-friendly|efficient|secure)\b') { throw "Unqualified vague adjective found in FRs" }
if ($frText -match '(?i)(cloud relay|user account|selective revert|infer why|pre-merge gate)') { throw "Out-of-scope keyword leaked into FRs" }
Write-Output "STAGE2A_AUDIT_OK (FR=$frCount, NFR=12, AC=44)"
```
Expected: Prints `STAGE2A_AUDIT_OK (FR=32, NFR=12, AC=44)` with exit code 0.

Commit:
```powershell
git add docs/02-requirements/Requirements-Overview.md docs/02-requirements/Functional-Requirements.md docs/02-requirements/Non-Functional-Requirements.md docs/02-requirements/Acceptance-Criteria.md
git commit -m "docs(stage-2): specify FRs, NFRs, and acceptance criteria"
```

---

### Task 5: Stage 2b — Use-Case Catalogue (`UC-001`..`UC-036`) & Use-Case Diagram

**Files:**
- Create: `docs/02-requirements/Use-Case-Catalogue.md`
- Create: `docs/02-requirements/Use-Case-Diagram.md`

**Interfaces:**
- Consumes: `docs/00-project/Stakeholders-and-Actors.md` (`ACT-1`..`ACT-5`), `docs/02-requirements/Functional-Requirements.md` (`FR-001`..`FR-032`), `Non-Functional-Requirements.md` (`NFR-001`..`NFR-012`), `Acceptance-Criteria.md` (`AC-001`..`AC-044`)
- Produces: 36 distinct, fully specified use cases (`UC-001`..`UC-036`) and Mermaid overview diagram consumed by Task 6.

- [ ] **Step 1: Author `docs/02-requirements/Use-Case-Catalogue.md` (`UC-001`..`UC-036`)**

Specify all 36 distinct actor-goal use cases (never merging distinct goals or padding with trivial clicks), each containing **all 12 Master Prompt fields** (`1. ID and Name`, `2. Goal and Description`, `3. Primary and Supporting Actors`, `4. Trigger`, `5. Preconditions`, `6. Main Success Flow`, `7. Alternate and Exception Flows`, `8. Postconditions`, `9. Related FR and NFR`, `10. Priority and Release`, `11. Acceptance Criteria`, `12. Notes and Assumptions`):

1. **Hierarchical Document Work (`UC-001`..`UC-009`):**
   - `UC-001` Create a new local hierarchical document
   - `UC-002` Open an existing local document from workspace
   - `UC-003` View and navigate the hierarchical document tree
   - `UC-004` Add a node at root or beneath a parent
   - `UC-005` Edit a node's plain-text body content
   - `UC-006` Rename a node's title
   - `UC-007` Delete a node and its subtree
   - `UC-008` Move a node to a different parent
   - `UC-009` Reorder a node among its siblings
2. **Offline & Local-First Resilience (`UC-010`..`UC-015`):**
   - `UC-010` Author and restructure a document offline
   - `UC-011` Reopen persisted documents and review state after restart
   - `UC-012` Detect unavailable peer or LAN connectivity without blocking editing
   - `UC-013` Resume synchronization after connectivity returns
   - `UC-014` Recover from an interrupted synchronization transfer
   - `UC-015` Handle local storage failure safely without corruption
3. **Peer Sync & Structural Convergence (`UC-016`..`UC-023`):**
   - `UC-016` Configure local display name and peer identity
   - `UC-017` Discover peers on LAN via optional mDNS
   - `UC-018` Connect directly to a peer via manual IP and port
   - `UC-019` Browse and pull a session-shared document from a connected LAN peer
   - `UC-020` Trigger an on-demand synchronization session
   - `UC-021` Converge concurrent plain-text edits across offline replicas
   - `UC-022` Resolve concurrent move cycles deterministically during projection
   - `UC-023` Rescue a concurrently added or moved child under a deleted parent
4. **Review, `last-seen` & Attribution (`UC-024`..`UC-032`):**
   - `UC-024` Attach an optional rationale note to a recent local edit batch
   - `UC-025` View unreviewed remote changes since local `last-seen` checkpoint
   - `UC-026` Inspect semantic diff details for add, delete, rename, edit, and move
   - `UC-027` Inspect old and new tree paths for a moved node
   - `UC-028` Inspect author attribution and optional rationale note
   - `UC-029` Inspect compound or multi-author conflicting changes on a node
   - `UC-030` Navigate from a digest entry to the affected node or tombstoned context
   - `UC-031` Mark reviewed changes to advance local `last-seen` to the reviewed snapshot
   - `UC-032` Preserve mid-review newly arrived changes as unreviewed after advancing `last-seen`
5. **Data Portability & Evaluation Support (`UC-033`..`UC-036`):**
   - `UC-033` Export a local document to a portable `.weft` backup file
   - `UC-034` Import or restore a document from a local `.weft` backup file
   - `UC-035` Toggle Silent-Merge Study Mode for controlled usability evaluation
   - `UC-036` Execute reproducible convergence, benchmark, and diff-accuracy suites

- [ ] **Step 2: Author `docs/02-requirements/Use-Case-Diagram.md`**

Create an Obsidian-compatible Mermaid `flowchart LR` grouping `ACT-1`..`ACT-5` and all 36 use cases inside the Weft system boundary by the 5 domains, accompanied by prose and an explicit note explaining Mermaid's lack of native UML stick-figure actor/oval use-case notation (per Master Prompt §2.4).

- [ ] **Step 3: Validate Use-Case count (36 >= 30), completeness, and FR/NFR references, then commit**

Run:
```powershell
$ucRaw = Get-Content 'docs/02-requirements/Use-Case-Catalogue.md' -Raw
$frRaw = Get-Content 'docs/02-requirements/Functional-Requirements.md' -Raw
$nfrRaw = Get-Content 'docs/02-requirements/Non-Functional-Requirements.md' -Raw
$ucHeaders = [regex]::Matches($ucRaw, '(?m)^###\s+(UC-\d{3})\b')
if ($ucHeaders.Count -ne 36) { throw "Expected 36 use cases, found $($ucHeaders.Count)" }
1..36 | ForEach-Object {
  $id = ('UC-{0:D3}' -f $_)
  if ($ucRaw -notmatch $id) { throw "Missing $id" }
}
$requiredFields = @(
  'Goal and Description',
  'Primary and Supporting Actors',
  'Trigger',
  'Preconditions',
  'Main Success Flow',
  'Alternate and Exception Flows',
  'Postconditions',
  'Related FR and NFR',
  'Priority and Release',
  'Acceptance Criteria',
  'Notes and Assumptions'
)
$sections = $ucRaw -split '(?m)^###\s+UC-\d{3}' | Select-Object -Skip 1
foreach ($s in $sections) {
  foreach ($field in $requiredFields) {
    if ($s -notmatch [regex]::Escape($field)) { throw "Missing section '$field' in a UC" }
  }
}
[regex]::Matches($ucRaw, '\bFR-\d{3}\b') | ForEach-Object {
  if ($frRaw -notmatch $_.Value) { throw "Unknown $($_.Value) referenced in UC catalogue" }
}
[regex]::Matches($ucRaw, '\bNFR-\d{3}\b') | ForEach-Object {
  if ($nfrRaw -notmatch $_.Value) { throw "Unknown $($_.Value) referenced in UC catalogue" }
}
if ($ucRaw -match '(?i)(cloud relay|user account|selective revert|infer why|pre-merge gate)') { throw "Out-of-scope keyword leaked into Use-Case Catalogue" }
Write-Output "STAGE2B_AUDIT_OK (UC=$($ucHeaders.Count))"
```
Expected: Prints `STAGE2B_AUDIT_OK (UC=36)` with exit code 0.

Commit:
```powershell
git add docs/02-requirements/Use-Case-Catalogue.md docs/02-requirements/Use-Case-Diagram.md
git commit -m "docs(stage-2): author 36-use-case catalogue and diagram"
```

---

### Task 6: Stage 2c — Requirements Traceability Matrix, Stage 0–2 Cross-Reference Audit & Index Sync

**Files:**
- Create: `docs/02-requirements/Requirements-Traceability-Matrix.md`
- Modify: `docs/00-Home.md`, `docs/00-project/Open-Questions-and-Assumptions.md`, `docs/00-project/Change-Log.md`

**Interfaces:**
- Consumes: All Stage 0–2 artifacts (`OBJ-1`..`OBJ-7`, `ACT-1`..`ACT-5`, `UC-001`..`UC-036`, `FR-001`..`FR-032`, `NFR-001`..`NFR-012`, `AC-001`..`AC-044`)
- Produces: Complete end-to-end traceability matrix and Stage 0–2 exit-criteria verification ready for Plan 2 (Stages 3–5).

- [ ] **Step 1: Author `docs/02-requirements/Requirements-Traceability-Matrix.md`**

Include:
1. **Objective-to-Use-Case & Requirement Coverage Table:** Every `OBJ-1`..`OBJ-7` mapped to stakeholders/actors, UCs, FRs/NFRs, and evaluation evidence.
2. **Full Forward Traceability Matrix (`FR-001`..`FR-032` & `NFR-001`..`NFR-012`):** Linking `ID -> OBJ -> ACT -> UC -> AC -> Planned Verification / Test -> Evaluation Evidence`.
3. **Consistency & Scope Audit Summary:** Explicitly record counts (7 Objectives, 5 Actors, 36 Use Cases, 32 FRs, 12 NFRs, 44 ACs), confirm 0 orphaned requirements, 0 uncovered objectives, and 0 out-of-scope leaks.

- [ ] **Step 2: Sync `docs/00-Home.md`, `Open-Questions-and-Assumptions.md`, and `Change-Log.md`**

Update `docs/00-Home.md` with links to all Stage 2 documents, mark Stage 0–2 checklists complete, record any Stage 2 open questions (ready for Stage 3 ADRs) in `Open-Questions-and-Assumptions.md`, and log Stage 2 completion in `Change-Log.md`.

- [ ] **Step 3: Run full Stage 0–2 traceability and Obsidian `[[Wikilink]]` integrity audit, then commit**

Run:
```powershell
$rtm = Get-Content 'docs/02-requirements/Requirements-Traceability-Matrix.md' -Raw
1..7 | ForEach-Object { if ($rtm -notmatch "OBJ-$_") { throw "OBJ-$_ missing from RTM" } }
1..5 | ForEach-Object { if ($rtm -notmatch "ACT-$_") { throw "ACT-$_ missing from RTM" } }
1..36 | ForEach-Object { $id = ('UC-{0:D3}' -f $_); if ($rtm -notmatch $id) { throw "$id missing from RTM" } }
1..32 | ForEach-Object { $id = ('FR-{0:D3}' -f $_); if ($rtm -notmatch $id) { throw "$id missing from RTM" } }
1..12 | ForEach-Object { $id = ('NFR-{0:D3}' -f $_); if ($rtm -notmatch $id) { throw "$id missing from RTM" } }
1..44 | ForEach-Object { $id = ('AC-{0:D3}' -f $_); if ($rtm -notmatch $id) { throw "$id missing from RTM" } }
$allDocs = Get-ChildItem docs -Recurse -File -Filter *.md
$names = $allDocs | ForEach-Object { $_.BaseName }
foreach ($d in $allDocs) {
  $raw = Get-Content $d.FullName -Raw
  [regex]::Matches($raw, '\[\[([^\]|#]+)') | ForEach-Object {
    $target = $_.Groups[1].Value.Trim()
    if ($names -notcontains $target) { throw "Broken wikilink [[$target]] in $($d.FullName)" }
  }
}
Write-Output "STAGE2_COMPLETE_TRACEABILITY_OK"
```
Expected: Prints `STAGE2_COMPLETE_TRACEABILITY_OK` with exit code 0.

Commit:
```powershell
git add docs/02-requirements/Requirements-Traceability-Matrix.md docs/00-Home.md docs/00-project/Open-Questions-and-Assumptions.md docs/00-project/Change-Log.md
git commit -m "docs(stage-2): complete traceability matrix and stage 0-2 audit"
```
