# Weft Stages 3–5 (Architecture, ADRs, Move-Tree Spike, Planning & Evaluation) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete Weft's Stage 3 layered architecture and Architecture Decision Records (`ADR-0001`–`ADR-0008`, resolving `OQ-01`–`OQ-04` and `OQ-07`–`OQ-08`), empirically validate the flat node-map move-tree projection and `automerge 0.12.0` APIs via an isolated Rust `proptest` technical spike, establish Stage 4 WBS/roadmap/risk/DoD plans, and author Stage 5 correctness, performance, diff-accuracy, and ethics-gated usability evaluation protocols before Stage 6 product implementation.

**Architecture:** Strict core/UI separation (`crates/weft-core` with zero Tauri dependencies, `crates/weft-sync` behind `SyncTransport`, `crates/weft-eval` headless harnesses, `apps/desktop` thin Tauri v2 + React/TS/Vite shell), Approach 1 flat Automerge node-map with deterministic cycle-breaking & child-rescue tree projection, external local `last_seen_heads`, and in-document batch rationale checkpoints.

**Tech Stack:** Rust `1.98.1` / Cargo, `automerge 0.12.0`, `proptest 1.12.0`, `criterion 0.8.2`, `tokio-tungstenite 0.30.0`, `mdns-sd 0.22.1`, Tauri `2.13.0`, React/TypeScript/Vite, Obsidian-compatible Markdown + YAML frontmatter + `[[Wikilinks]]` + Mermaid diagrams, Windows PowerShell 5.1.

**Spec:** `docs/superpowers/specs/2026-12-09-weft-design.md`

---

## Global Constraints

- **Project identity:** *Design and Evaluation of a Review-Oriented, Offline-First Synchronization Layer for Hierarchical Collaborative Documents Using Automerge in Rust* (BIT304 Final Year Project I; team IDs `E2400077`, `E2400067`, `E2400072`; repository root `c:\Users\Yuuji\weft`).
- **Verified toolchain & pinned candidate crates:** Windows host (`rustc 1.98.1`, `cargo 1.98.1`, Node `v24.21.0`, `pnpm 12.11.2`); verified Stage 1 crates (`automerge 0.12.0`, `tauri 2.13.0`, `tokio-tungstenite 0.30.0`, `mdns-sd 0.22.1`, `proptest 1.12.0`, `criterion 0.8.2`); cross-platform evaluation targets Windows, macOS, and Linux.
- **Non-negotiable exclusions:** No cloud backend or hosted relay, no user accounts/authentication/roles/permissions, no real-time cursors/comments/notifications/rich-text/binary attachments, no pre-merge PR gating, no selective per-change revert, no inferred author intent, no Tauri/UI dependencies in `weft-core`, and no fabricated benchmark numbers, deadlines, citations, or usability-study results.
- **Stage gating & ethics:** Stages 0–4 deliverables precede Stage 6 product implementation; usability study execution (`NFR-012`, `UC-035`) is strictly gated on university/supervisor ethics approval (`OQ-05`) and participant consent.
- **Epistemic labeling:** Clearly separate **Confirmed**, **Proposed**, **Assumption**, **Open question**, and **Out of scope**; never cite external `"Master Prompt"` files outside the repo (use vault `[[Wikilinks]]`).
- **Obsidian vault conventions:** All vault notes (`docs/00-*` through `docs/05-*`) use 6-field YAML frontmatter (`title`, `status`, `created: 2026-12-09`, `updated: 2026-12-09`, `tags`, `related`), valid `[[Wikilinks]]`, stable IDs (`ADR-`, `WBS-`, `RISK-`, `TEST-`, `FR-`, `NFR-`, `UC-`, `AC-`, `OQ-`, `ASM-`), Mermaid diagrams with quoted labels and explanatory prose, and zero placeholders (`TBD`/`TODO`).
- **Software engineering & shell discipline:** Work on branch `stage-3-to-5-architecture-planning`, commit incrementally per task (do NOT push to `origin` unless explicitly asked), and write verification commands in Windows PowerShell 5.1 syntax (no `&&`/`||`, no POSIX `grep`/`head`).

---

## Review Focus

The five failure modes most likely to compromise Stages 3–5—each pinned to an explicit automated or audit check in its owning task:

1. **Unverified `automerge 0.12.0` API assumptions or broken move-tree cycle/rescue invariants** -> pinned in **Task 3, Step 3** (`cargo test --manifest-path spikes/move-tree-spike/Cargo.toml` running deterministic cycle/rescue tests plus ≥256 randomized 3-replica `proptest` convergence cases).
2. **Unresolved `OQ-01..04, 07, 08` or vague prose instead of concrete Rust interfaces, error variants, and ADRs** -> pinned in **Task 1, Step 3**, **Task 2, Step 3**, and **Task 4, Step 3** (audits verifying concrete Rust signatures/traits/errors and explicit `OQ-* -> ADR-*` resolution).
3. **Core/UI or transport boundary leakage into `weft-core`** -> pinned in **Task 1, Step 3** and **Task 4, Step 3** (checks verifying `weft-core` interfaces reference zero Tauri, webview, or concrete WebSocket/mDNS types).
4. **Fabricated calendar deadlines, unverified performance thresholds, or premature evaluation results** -> pinned in **Task 5, Step 3** and **Task 6, Step 4** (audits confirming provisional roadmap labeling, graduated `50/500/2000` × `100/1000/10000` benchmark profiles, and `Evaluation-Results.md` marked `Pending Stage 7 Execution` with zero invented numbers).
5. **Broken Obsidian `[[Wikilinks]]`, unmapped `FR-*`/`NFR-*`/`AC-*` verification IDs, or sloppy spike packaging** -> pinned in **Task 3, Step 3** (explicit **Throwaway Architectural Spike** `README.md`) and **Task 6, Step 4** (full Stage 0–5 vault, `TEST-*`, and `Requirements-Traceability-Matrix.md` audit).

---

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `docs/04-architecture/Architecture-Overview.md` | Task 1 | Layered architecture, component responsibilities, core/UI boundary, privacy logging & cross-platform rules |
| `docs/04-architecture/System-Context.md` | Task 1 | System boundary, external peers/storage/OS environment, LAN trust boundaries |
| `docs/04-architecture/Component-Design.md` | Task 1 | Concrete Rust traits/types/error model (`weft-core`, `weft-sync`, `weft-eval`) and Tauri IPC boundary |
| `docs/04-architecture/Architecture-Decisions/ADR-0001-Template.md` | Task 2 | Standardized ADR template for Weft architectural decisions |
| `docs/04-architecture/Architecture-Decisions/ADR-0002-Flat-Node-Map-and-Fractional-Indexing.md` | Task 2 | Resolves `OQ-04`: flat Automerge node-map + jittered fractional `order_key` + `NodeId` tie-breaker |
| `docs/04-architecture/Architecture-Decisions/ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue.md` | Tasks 2, 3 | Resolves `OQ-01`: deterministic move-tree cycle breaking + concurrent delete-vs-child rescue |
| `docs/04-architecture/Architecture-Decisions/ADR-0004-Rationale-Batch-Metadata-Schema.md` | Tasks 2, 3 | Resolves `OQ-02`: in-document `checkpoints` batch rationale schema alongside debounced auto-commit |
| `docs/04-architecture/Architecture-Decisions/ADR-0005-Local-Persistence-and-Crash-Recovery.md` | Task 2 | Resolves `OQ-03`: atomic file persistence, flush ordering, external `last_seen_heads`, `.weft` schema |
| `docs/04-architecture/Architecture-Decisions/ADR-0006-Identity-Attribution-and-Automerge-Author.md` | Task 2 | Resolves `OQ-07`: `LocalUserId`, `ActorId`, `actors` directory, `Author` interop & trust limits |
| `docs/04-architecture/Architecture-Decisions/ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring.md` | Task 2 | Resolves `OQ-08`: hybrid diff algorithm, compound conflict classification, multi-peer DAG edge cases |
| `docs/04-architecture/Architecture-Decisions/ADR-0008-LAN-Transport-and-Frontend-Stack.md` | Task 2 | Resolves transport & frontend choices (`tokio-tungstenite`, `mdns-sd`, Tauri v2 + React/TS/Vite) |
| `spikes/move-tree-spike/Cargo.toml` | Task 3 | Isolated throwaway spike crate manifest pinning `automerge = "0.12.0"` and `proptest = "1.12.0"` |
| `spikes/move-tree-spike/README.md` | Task 3 | Throwaway spike scope, tested hypotheses, exact reproduction command, and discard boundary |
| `spikes/move-tree-spike/src/lib.rs` | Task 3 | Prototype flat node-map, deterministic cycle-breaking & child-rescue projection, checkpoint schema |
| `spikes/move-tree-spike/tests/convergence_spike.rs` | Task 3 | Deterministic edge-case tests + ≥256-case 3-replica `proptest` convergence & invariant suite |
| `docs/04-architecture/Data-Model.md` | Task 4 | Automerge document schema, node/checkpoint records, and deterministic projection specification |
| `docs/04-architecture/Synchronization-Design.md` | Task 4 | LAN peer session, catalog discovery, `sync::State` exchange, retry & resume sequence/state diagrams |
| `docs/04-architecture/Review-and-Semantic-Diff-Design.md` | Task 4 | Hybrid semantic diff, `last_seen_heads` / `target_heads` state machine, multi-peer DAG handling |
| `docs/04-architecture/Identity-and-Attribution.md` | Task 4 | `LocalUserId`/`ActorId` lifecycle, unknown/duplicate actor display, self-edit exclusion |
| `docs/04-architecture/Persistence-and-Transport.md` | Task 4 | Atomic local store, crash recovery, `.weft` archive schema versioning, WebSocket/mDNS framing |
| `docs/03-planning/Work-Breakdown-Structure.md` | Task 5 | Hierarchical `WBS-0`..`WBS-7` covering all 5 plans, thin vertical slices, and completion criteria |
| `docs/03-planning/Milestones-and-Roadmap.md` | Task 5 | Provisional milestones `M0`..`M7`, Mermaid dependency graph, MVP vs. Extended vs. Excluded tiers |
| `docs/03-planning/Risk-Register.md` | Task 5 | `RISK-01`..`RISK-12` with probability, impact, mitigation, contingency, owner role, and trigger |
| `docs/03-planning/Definition-of-Done.md` | Task 5 | Definition of Ready and Definition of Done across docs, Rust crates, Tauri UI, and evaluation |
| `docs/05-quality-and-evaluation/Test-Strategy.md` | Task 6 | Test pyramid and complete `FR-001..032` / `NFR-001..012` / `AC-001..044` -> `TEST-*` mapping |
| `docs/05-quality-and-evaluation/Correctness-Evaluation.md` | Task 6 | `proptest` properties, generators, shrinking, fixed-seed logging, canonical projection invariants |
| `docs/05-quality-and-evaluation/Performance-Evaluation.md` | Task 6 | `criterion` graduated workload profiles (`50/500/2000` × `100/1000/10000`), RSS & storage metrics |
| `docs/05-quality-and-evaluation/Diff-Accuracy-Evaluation.md` | Task 6 | Ground-truth corpus design and multi-label precision/recall/F1 matching & ambiguity protocol |
| `docs/05-quality-and-evaluation/Usability-Study-Plan.md` | Task 6 | Ethics-gated (`OQ-05`) 8–12 volunteer counterbalanced Review vs. Silent-Merge protocol |
| `docs/05-quality-and-evaluation/Evaluation-Results.md` | Task 6 | `Pending Stage 7 Execution` results template with zero fabricated data |
| `docs/00-Home.md`, `Documentation-Conventions.md`, `Open-Questions-and-Assumptions.md`, `Requirements-Traceability-Matrix.md`, `Change-Log.md` | Task 6 | Full Stage 0–5 vault index sync, prefix registration (`WBS-`, `TEST-`), `ADR-*` & `TEST-*` linkage |

---

### Task 1: Stage 3a — Architecture Overview, System Context & Component Design (`docs/04-architecture/`)

**Files:**
- Create: `docs/04-architecture/Architecture-Overview.md`
- Create: `docs/04-architecture/System-Context.md`
- Create: `docs/04-architecture/Component-Design.md`
- Stage existing Plan 2 file: `docs/superpowers/plans/2026-12-09-stage-3-to-5-architecture-planning-evaluation.md`

**Interfaces:**
- Consumes: `docs/superpowers/specs/2026-12-09-weft-design.md`, `docs/02-requirements/Functional-Requirements.md` (`FR-001`..`FR-032`), `Non-Functional-Requirements.md` (`NFR-001`..`NFR-012`), `Open-Questions-and-Assumptions.md` (`OQ-01`..`OQ-08`), `Source-Register.md` (`SRC-17`–`SRC-23`)
- Produces: Canonical Rust crate boundaries (`weft-core`, `weft-sync`, `weft-eval`, `apps/desktop`), core traits (`SyncTransport`, `LocalStore`), domain types (`DocumentId`, `NodeId`, `LocalUserId`, `ProjectedTree`, `DiffDigest`, `WeftError`), and Tauri IPC command boundary consumed by Tasks 2–6.

- [ ] **Step 1: Author `docs/04-architecture/Architecture-Overview.md` and `docs/04-architecture/System-Context.md`**

- `Architecture-Overview.md`: 6-field YAML frontmatter (`status: Proposed`), architectural goals/principles (`NFR-008` UI-independent core, `NFR-003` offline-first, `NFR-009` cross-platform Windows/macOS/Linux, `NFR-010` privacy-safe structured logging omitting node bodies/titles by default), Obsidian Mermaid `flowchart TB` layered diagram (`apps/desktop` React/Tauri -> `weft-sync` -> `weft-core` -> `automerge 0.12.0` + `LocalStore`), and cross-cutting error/diagnostic rules.
- `System-Context.md`: 6-field YAML frontmatter (`status: Proposed`), Mermaid context diagram showing `ACT-1` (Local User), `ACT-2` (Collaborating LAN Peer), `ACT-3` (Local Filesystem Store), `ACT-4` (LAN TCP/WebSocket + optional mDNS), and `ACT-5` (Headless Evaluation Runner), plus explicit trust-boundary table (unauthenticated LAN peers, local filesystem boundary, no external cloud).

- [ ] **Step 2: Author `docs/04-architecture/Component-Design.md`**

Define concrete crate structure (`crates/weft-core`, `crates/weft-sync`, `crates/weft-eval`, `apps/desktop/src-tauri`, `apps/desktop/src`) and exact Rust public interfaces (signatures + docstrings + typed `WeftError` enum):
- `weft-core`: `WeftService<S: LocalStore>`, `WeftDocument` operations (`create_document`, `open_document`, `add_node`, `edit_node_body`, `rename_node`, `delete_node_subtree`, `move_node`, `reorder_node`, `project_tree`, `add_rationale_checkpoint`, `compute_digest`, `mark_reviewed`, `export_weft`, `import_weft`), `SyncTransport` trait (`list_shared_docs`, `exchange_sync_messages`), and `LocalStore` trait (`save_doc_bytes`, `load_doc_bytes`, `save_last_seen`, `load_last_seen`, `save_sync_state`, `load_sync_state`, `save_local_profile`, `load_local_profile`). Explicitly verify **zero** `tauri::`, `tokio_tungstenite::`, or `mdns_sd::` types inside `weft-core` signatures.
- `weft-sync`: `LanSyncServer` / `LanSyncClient` implementing `SyncTransport` + `MdnsDiscovery` optional adapter.
- `weft-eval`: Headless `proptest`, `criterion`, and diff-accuracy runners consuming `weft-core` directly.
- `apps/desktop`: Thin Tauri command handlers (`#[tauri::command]`) delegating to `WeftService` and emitting state snapshots to React/TypeScript (including `study_mode: Review | SilentMerge`).

- [ ] **Step 3: Verify Stage 3a boundary rules, frontmatter, and wikilinks, then commit**

Run:
```powershell
$ErrorActionPreference = 'Stop'
$files = @(
  'docs/04-architecture/Architecture-Overview.md',
  'docs/04-architecture/System-Context.md',
  'docs/04-architecture/Component-Design.md'
)
$allNames = (Get-ChildItem docs -Recurse -File -Filter *.md) | ForEach-Object { $_.BaseName }
foreach ($f in $files) {
  $raw = Get-Content $f -Raw -Encoding UTF8
  if (-not ($raw -match '^---\r?\n[\s\S]*?\r?\n---')) { throw "Missing YAML frontmatter in $f" }
  foreach ($k in @('title:', 'status:', 'created: 2026-12-09', 'updated: 2026-12-09', 'tags:', 'related:')) {
    if ($raw -notmatch [regex]::Escape($k)) { throw "Missing '$k' in $f" }
  }
  if ($raw -match '\b(TBD|TODO|FIXME)\b') { throw "Placeholder in $f" }
  if ($raw -match '(?i)master prompt') { throw "External Master Prompt citation in $f" }
  if ($raw -notmatch '```mermaid') {
    if ($f -ne 'docs/04-architecture/Component-Design.md') { throw "Missing Mermaid diagram in $f" }
  }
  [regex]::Matches($raw, '\[\[([^\]|#]+)') | ForEach-Object {
    $t = $_.Groups[1].Value.Trim()
    if ($allNames -notcontains $t) { throw "Broken wikilink [[$t]] in $f" }
  }
}
$comp = Get-Content 'docs/04-architecture/Component-Design.md' -Raw -Encoding UTF8
foreach ($sym in @('WeftError', 'SyncTransport', 'LocalStore', 'WeftService', 'ProjectedTree', 'DiffDigest', 'LocalUserId')) {
  if ($comp -notmatch "\b$sym\b") { throw "Missing symbol $sym in Component-Design.md" }
}
$coreBlock = ($comp -split '## .*weft-sync')[0]
if ($coreBlock -match 'tauri::|tokio_tungstenite::|mdns_sd::') { throw "Boundary leak into weft-core section" }
Write-Output "STAGE3A_AUDIT_OK"
```
Expected: Prints `STAGE3A_AUDIT_OK` with exit code 0.

Commit:
```powershell
git add docs/superpowers/plans/2026-12-09-stage-3-to-5-architecture-planning-evaluation.md docs/04-architecture/Architecture-Overview.md docs/04-architecture/System-Context.md docs/04-architecture/Component-Design.md
git commit -m "docs(stage-3): author architecture overview, system context, and component design"
```

---

### Task 2: Stage 3b — Architecture Decision Records (`ADR-0001`..`ADR-0008`)

**Files:**
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0001-Template.md`
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0002-Flat-Node-Map-and-Fractional-Indexing.md`
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue.md`
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0004-Rationale-Batch-Metadata-Schema.md`
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0005-Local-Persistence-and-Crash-Recovery.md`
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0006-Identity-Attribution-and-Automerge-Author.md`
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring.md`
- Create: `docs/04-architecture/Architecture-Decisions/ADR-0008-LAN-Transport-and-Frontend-Stack.md`

**Interfaces:**
- Consumes: `docs/00-project/Open-Questions-and-Assumptions.md` (`OQ-01`..`OQ-08`), `docs/01-research/Literature-Review.md`, `Source-Register.md` (`SRC-04`, `SRC-07`, `SRC-16`–`SRC-23`), `docs/04-architecture/Component-Design.md`
- Produces: Explicit architectural decisions `ADR-0001`–`ADR-0008` resolving `OQ-01`–`OQ-04` and `OQ-07`–`OQ-08` (with `ADR-0003` and `ADR-0004` provisionally queued for Task 3 empirical spike verification).

- [ ] **Step 1: Author `ADR-0001` (template) and `ADR-0002`–`ADR-0004` (core data/move/rationale ADRs)**

Every ADR uses 6-field YAML frontmatter and contains sections: `Status`, `Context & Open Question`, `Decision Drivers`, `Alternatives Considered` (≥2 real alternatives with trade-offs), `Decision`, `Consequences`, and `Verification Plan`:
- `ADR-0001-Template.md`: Reusable ADR template (`status: Confirmed`).
- `ADR-0002-Flat-Node-Map-and-Fractional-Indexing.md`: Resolves `OQ-04` (`status: Proposed`): flat `nodes: Map<NodeId, NodeRecord>` in Automerge root, base-62 jittered fractional `order_key` (informed by `[SRC-07]`, `[SRC-16]`), deterministic tie-breaker `(order_key, NodeId)` for concurrent sibling inserts.
- `ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue.md`: Resolves `OQ-01` (`status: Proposed — Pending Spike`): stores `parent_id`, `move_seq` (Lamport counter), and `move_actor` (or per-move operation timestamp/actor total order) alongside `deleted: bool`; projection sorts moves deterministically and rejects/breaks any edge creating a cycle while rescuing live children whose ancestor is tombstoned (`deleted == true`) up to the nearest surviving ancestor or document root, flagging the rescue in diff output.
- `ADR-0004-Rationale-Batch-Metadata-Schema.md`: Resolves `OQ-02` (`status: Proposed — Pending Spike`): continuous debounced `AutoCommit::commit()` for offline durability (`FR-011`) paired with an in-document `checkpoints: Map<CheckpointId, CheckpointRecord>` (`author_actor`, `start_heads`, `end_heads`, `note`, `created_at_ms`) when a user invokes optional **"Checkpoint / Add rationale note"** (`FR-026`, `UC-024`), avoiding retroactive mutation of immutable Automerge commits.

- [ ] **Step 2: Author `ADR-0005`–`ADR-0008` (persistence, identity, diff/scoring, transport & UI stack ADRs)**

- `ADR-0005-Local-Persistence-and-Crash-Recovery.md`: Resolves `OQ-03` (`status: Proposed`): atomic per-document Automerge snapshot + local JSON state files (`last_seen_heads`, `sync_states`, `local_profile`) written via temp-file + `sync_all` + atomic rename (`doc.automerge` flushed before `sync_state` before `last_seen_heads`); defines `.weft` archive v1 JSON/binary envelope that strips local `last_seen_heads` on peer export by default while supporting optional full backup retention.
- `ADR-0006-Identity-Attribution-and-Automerge-Author.md`: Resolves `OQ-07` (`status: Proposed`): defines `LocalUserId` explicitly as the installation's persistent local profile UUID (`local_profile.json`), paired 1:1 with the document's local Automerge `ActorId` (or mapping multiple rotated `ActorId`s on that installation back to `LocalUserId`), synced via in-document `actors: Map<ActorId, ActorProfile>`; documents optional `automerge 0.12.0` `Author` header interop and explicit unknown-actor / duplicate-display-name / unauthenticated LAN trust caveats.
- `ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring.md`: Resolves `OQ-08` (`status: Proposed`): hybrid `project_tree(last_seen_heads)` vs. `project_tree(target_heads)` comparison paired with `get_changes(&last_seen_heads)` DAG traversal; defines exact multi-facet classification (`Add`, `Delete`, `Rename`, `Edit`, `Move`, `Rescued`) and multi-author conflict flagging, multi-peer DAG edge-case rules (when a third peer syncs diverged history prior to join heads), and multi-label micro-averaged precision/recall/F1 matching rules for `weft-eval`.
- `ADR-0008-LAN-Transport-and-Frontend-Stack.md`: Resolves LAN transport + frontend stack (`OQ-06` baseline pins, `status: Proposed`): `tokio-tungstenite 0.30.0` framed binary/JSON protocol over TCP (manual `IP:port` primary + optional `mdns-sd 0.22.1` LAN discovery) implementing `SyncTransport`; Tauri `2.13.0` + React + TypeScript + Vite (chosen over Leptos/Yew/Svelte for mature Tauri ecosystem and `impeccable` UI tooling compatibility, with zero domain logic in TypeScript).

- [ ] **Step 3: Audit all 8 ADRs for structure, `OQ-*` coverage, and wikilinks, then commit**

Run:
```powershell
$ErrorActionPreference = 'Stop'
$adrDir = 'docs/04-architecture/Architecture-Decisions'
$adrs = Get-ChildItem $adrDir -File -Filter 'ADR-*.md' | Sort-Object Name
if ($adrs.Count -ne 8) { throw "Expected 8 ADRs, found $($adrs.Count)" }
$allNames = (Get-ChildItem docs -Recurse -File -Filter *.md) | ForEach-Object { $_.BaseName }
$combined = ''
foreach ($a in $adrs) {
  $raw = Get-Content $a.FullName -Raw -Encoding UTF8
  $combined += "`n" + $raw
  foreach ($sec in @('title:', 'status:', 'created: 2026-12-09', 'updated: 2026-12-09', 'tags:', 'related:', 'Decision Drivers', 'Alternatives Considered', 'Decision', 'Consequences')) {
    if ($raw -notmatch [regex]::Escape($sec)) { throw "Missing '$sec' in $($a.Name)" }
  }
  if ($raw -match '\b(TBD|TODO|FIXME)\b') { throw "Placeholder in $($a.Name)" }
  if ($raw -match '(?i)master prompt') { throw "External Master Prompt citation in $($a.Name)" }
  [regex]::Matches($raw, '\[\[([^\]|#]+)') | ForEach-Object {
    $t = $_.Groups[1].Value.Trim()
    if ($allNames -notcontains $t) { throw "Broken wikilink [[$t]] in $($a.Name)" }
  }
}
foreach ($oq in @('OQ-01','OQ-02','OQ-03','OQ-04','OQ-06','OQ-07','OQ-08')) {
  if ($combined -notmatch "\b$oq\b") { throw "Missing $oq resolution in ADRs" }
}
Write-Output "STAGE3B_ADR_AUDIT_OK (ADRs=$($adrs.Count))"
```
Expected: Prints `STAGE3B_ADR_AUDIT_OK (ADRs=8)` with exit code 0.

Commit:
```powershell
git add docs/04-architecture/Architecture-Decisions/
git commit -m "docs(stage-3): author ADRs 0001-0008 resolving open architecture questions"
```

---

### Task 3: Stage 3c — Empirical Move-Tree & `automerge 0.12.0` Technical Spike (`spikes/move-tree-spike/`)

**Files:**
- Create: `spikes/move-tree-spike/Cargo.toml`
- Create: `spikes/move-tree-spike/README.md`
- Create: `spikes/move-tree-spike/src/lib.rs`
- Create: `spikes/move-tree-spike/tests/convergence_spike.rs`
- Modify: `docs/04-architecture/Architecture-Decisions/ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue.md`
- Modify: `docs/04-architecture/Architecture-Decisions/ADR-0004-Rationale-Batch-Metadata-Schema.md`

**Interfaces:**
- Consumes: `ADR-0002`, `ADR-0003`, `ADR-0004` (`automerge 0.12.0` + `proptest 1.12.0` APIs)
- Produces: Compilable, test-proven empirical validation of `automerge 0.12.0` (`AutoCommit`, `sync::State`, `ReadDoc::get_at`, `get_changes`), cycle-breaking + concurrent delete-vs-child rescue projection, and `checkpoints` rationale records fed back into `ADR-0003`, `ADR-0004`, and Stage 3d specs.

- [ ] **Step 1: Scaffold the isolated throwaway spike crate (`spikes/move-tree-spike/`)**

- Create `spikes/move-tree-spike/Cargo.toml` (standalone `[workspace]` so it stays isolated from the future root Cargo workspace) pinning `automerge = "0.12.0"`, `uuid = { version = "1", features = ["v4"] }`, and `[dev-dependencies] proptest = "1.12.0"`.
- Create `spikes/move-tree-spike/README.md` clearly labeling it a **Throwaway Architectural Spike** (per design governance: proves `ADR-0003`/`ADR-0004` and `automerge 0.12.0` APIs; not production `weft-core` code; will be replaced by `crates/weft-core` in Plan 3).

- [ ] **Step 2: Write `spikes/move-tree-spike/src/lib.rs` and TDD failing/passing tests in `tests/convergence_spike.rs`**

Implement minimal spike types & functions in `src/lib.rs`:
- `SpikeDoc` wrapping `automerge::AutoCommit` with flat `nodes` map (`parent_id`, `order_key`, `title`, `body` as `ObjType::Text`, `deleted`, `move_seq`, `move_actor`) and `checkpoints` map (`author_actor`, `start_heads`, `end_heads`, `note`).
- Operations: `add_node`, `edit_body`, `rename_node`, `delete_subtree`, `move_node`, `add_checkpoint`, `sync_pair(a, b)`, `project_tree(at_heads: Option<&[ChangeHash]>) -> ProjectedView`.
- Deterministic `project_tree`: sorts active (`!deleted`) nodes by Lamport `(move_seq, move_actor, node_id)` or parent-assignment rule from `ADR-0003`, breaks any parent cycle deterministically, rescues live nodes whose parent is missing/deleted up to nearest surviving ancestor or root (recording `rescued: bool`), and preserves identical canonical order across replicas.
- Tests in `tests/convergence_spike.rs`:
  1. `concurrent_two_node_cycle_converges_acyclic` (Peer A moves X under Y, Peer B moves Y under X -> both converge to identical valid acyclic tree).
  2. `concurrent_delete_parent_rescues_added_and_moved_children` (Peer A deletes parent P while Peer B adds C1 under P and moves C2 under P -> both replicas converge with P hidden and C1/C2 rescued and flagged).
  3. `historical_projection_and_checkpoint_rationale_roundtrip` (`get_heads`, `AutoCommit::commit()`, `add_checkpoint`, `ReadDoc::get_at` / `get_changes` verify rationale note binds `[start_heads..end_heads]` cleanly).
  4. `proptest` (`ProptestConfig::with_cases(256)`): random sequences of `add`, `delete`, `rename`, `edit`, `move`, and `sync` across 3 independent replicas -> assert canonical projected tree equality across all 3 replicas, zero cycles, every visible node has either root or visible parent, and deterministic node ordering.

- [ ] **Step 3: Run `cargo test`, record empirical evidence in `ADR-0003` & `ADR-0004`, and commit**

Run:
```powershell
cargo test --manifest-path spikes/move-tree-spike/Cargo.toml -- --nocapture
if ($LASTEXITCODE -ne 0) { throw "Spike tests failed" }
```
Expected: All deterministic tests and 256-case `proptest` pass with 0 failures.
Update `ADR-0003` and `ADR-0004` (`Status` -> `Proposed (Empirically Validated by Move-Tree Spike)`, adding exact command run, observed test pass count, and any API/algorithm nuance discovered during compilation).

Commit:
```powershell
git add spikes/move-tree-spike/ docs/04-architecture/Architecture-Decisions/ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue.md docs/04-architecture/Architecture-Decisions/ADR-0004-Rationale-Batch-Metadata-Schema.md
git commit -m "spike(stage-3): validate move-tree cycle resolution, child rescue, and automerge 0.12.0 APIs"
```

---

### Task 4: Stage 3d — Detailed Subsystem Architecture Specs (`docs/04-architecture/`)

**Files:**
- Create: `docs/04-architecture/Data-Model.md`
- Create: `docs/04-architecture/Synchronization-Design.md`
- Create: `docs/04-architecture/Review-and-Semantic-Diff-Design.md`
- Create: `docs/04-architecture/Identity-and-Attribution.md`
- Create: `docs/04-architecture/Persistence-and-Transport.md`

**Interfaces:**
- Consumes: `docs/04-architecture/Component-Design.md`, `ADR-0002`..`ADR-0008`, empirical spike findings from `spikes/move-tree-spike/`
- Produces: Complete Stage 3 subsystem designs, pseudocode, error/recovery flows, and Obsidian Mermaid diagrams ready for Stage 4 WBS and Stage 6 Rust implementation.

- [ ] **Step 1: Author `Data-Model.md`, `Synchronization-Design.md`, and `Review-and-Semantic-Diff-Design.md`**

- `Data-Model.md`: Document Automerge root schema (`nodes`, `actors`, `checkpoints`), deterministic projection pseudocode (validated in Task 3 spike), tombstone subtree deletion + rescued child flags, and Mermaid schema diagram.
- `Synchronization-Design.md`: Document session lifecycle (`discover/connect -> exchange shared catalog -> Automerge sync::State loop -> persist`), on-demand cadence + future auto-sync extensibility, interrupted-transfer recovery, plus Mermaid sequence and state diagrams.
- `Review-and-Semantic-Diff-Design.md`: Document hybrid diff algorithm (`project_tree(last_seen_heads)` vs. `project_tree(target_heads)` + `get_changes`), semantic event types (`Add`, `Delete`, `Rename`, `Edit`, `Move`, `Rescued`, `CompoundConflict`), multi-peer DAG edge-case semantics (`OQ-08`), snapshot-locked `"Mark reviewed"` (`last_seen_heads = target_heads`), plus Mermaid review sequence and state (`Synced`/`Unreviewed`/`Reviewed`) diagrams.

- [ ] **Step 2: Author `Identity-and-Attribution.md` and `Persistence-and-Transport.md`**

- `Identity-and-Attribution.md`: `LocalUserId` vs. `ActorId` vs. `actors` directory (`ADR-0006`), self-authored edit exclusion, unknown-actor (`Unknown actor (<short-id>)`) and duplicate-name handling, `Author` interop, and explicit LAN trust boundary table.
- `Persistence-and-Transport.md`: Atomic temp-file + `sync_all` + rename write ordering (`ADR-0005`), `.weft` archive schema versioning and `last_seen` export stripping policy, WebSocket binary/JSON message framing + optional `mdns-sd` service advertisement (`ADR-0008`), plus Mermaid persistence flush-order diagram.

- [ ] **Step 3: Audit all 5 Stage 3d docs for Mermaid diagrams, ADR alignment, and zero broken wikilinks, then commit**

Run:
```powershell
$ErrorActionPreference = 'Stop'
$files = @(
  'docs/04-architecture/Data-Model.md',
  'docs/04-architecture/Synchronization-Design.md',
  'docs/04-architecture/Review-and-Semantic-Diff-Design.md',
  'docs/04-architecture/Identity-and-Attribution.md',
  'docs/04-architecture/Persistence-and-Transport.md'
)
$allNames = (Get-ChildItem docs -Recurse -File -Filter *.md) | ForEach-Object { $_.BaseName }
foreach ($f in $files) {
  $raw = Get-Content $f -Raw -Encoding UTF8
  foreach ($k in @('title:', 'status:', 'created: 2026-12-09', 'updated: 2026-12-09', 'tags:', 'related:')) {
    if ($raw -notmatch [regex]::Escape($k)) { throw "Missing '$k' in $f" }
  }
  if ($raw -match '\b(TBD|TODO|FIXME)\b') { throw "Placeholder in $f" }
  if ($raw -match '(?i)master prompt') { throw "External Master Prompt citation in $f" }
  if ($f -in @('docs/04-architecture/Data-Model.md','docs/04-architecture/Synchronization-Design.md','docs/04-architecture/Review-and-Semantic-Diff-Design.md','docs/04-architecture/Persistence-and-Transport.md')) {
    if ($raw -notmatch '```mermaid') { throw "Missing Mermaid diagram in $f" }
  }
  [regex]::Matches($raw, '\[\[([^\]|#]+)') | ForEach-Object {
    $t = $_.Groups[1].Value.Trim()
    if ($allNames -notcontains $t) { throw "Broken wikilink [[$t]] in $f" }
  }
}
Write-Output "STAGE3D_AUDIT_OK"
```
Expected: Prints `STAGE3D_AUDIT_OK` with exit code 0.

Commit:
```powershell
git add docs/04-architecture/Data-Model.md docs/04-architecture/Synchronization-Design.md docs/04-architecture/Review-and-Semantic-Diff-Design.md docs/04-architecture/Identity-and-Attribution.md docs/04-architecture/Persistence-and-Transport.md
git commit -m "docs(stage-3): author detailed subsystem architecture specifications"
```

---

### Task 5: Stage 4 — Project Planning & Risk Management (`docs/03-planning/`)

**Files:**
- Create: `docs/03-planning/Work-Breakdown-Structure.md`
- Create: `docs/03-planning/Milestones-and-Roadmap.md`
- Create: `docs/03-planning/Risk-Register.md`
- Create: `docs/03-planning/Definition-of-Done.md`

**Interfaces:**
- Consumes: `docs/02-requirements/Requirements-Overview.md`, `Requirements-Traceability-Matrix.md`, `docs/04-architecture/*`
- Produces: `WBS-0`..`WBS-7`, provisional milestones `M0`..`M7`, `RISK-01`..`RISK-12`, and DoR/DoD gates consumed by Task 6 and Plans 3–5.

- [ ] **Step 1: Author `Work-Breakdown-Structure.md` and `Milestones-and-Roadmap.md`**

- `Work-Breakdown-Structure.md`: Define `WBS-0`..`WBS-7` covering Stages 0–7 and vertical-slice implementation (`WBS-5.1` `weft-core` model + persistence -> `WBS-5.2` `proptest` convergence -> `WBS-5.3` `weft-sync` LAN transport -> `WBS-5.4` `last_seen` + semantic diff + rationale -> `WBS-5.5` Tauri + React/TS/Vite desktop UI using `impeccable` + user approvals -> `WBS-6` `weft-eval` benchmarks/diff-accuracy/cross-OS/ethics-gated usability -> `WBS-7` final report), with explicit deliverable and completion criterion per WBS item.
- `Milestones-and-Roadmap.md`: Provisional milestones `M0`..`M7` mapped to the 5-plan roadmap with **zero fabricated calendar dates or deadlines** (explicitly marked `Provisional — pending course deadline confirmation`), Obsidian Mermaid dependency flowchart (`flowchart LR`), and MVP vs. Extended vs. Excluded release matrix.

- [ ] **Step 2: Author `Risk-Register.md` and `Definition-of-Done.md`**

- `Risk-Register.md`: Register `RISK-01`..`RISK-12` (covering move-cycle/rescue corner cases, Automerge history/storage growth over long offline periods, LAN firewall/mDNS blocking across VMs, `OQ-05` ethics approval timeline, compound diff ambiguity, cross-platform WebView/Tauri packaging drift, desktop UI scope creep, interrupted-sync state divergence, crash-safety on Windows file locks, usability participant recruitment/order bias, etc.) with `Probability`, `Impact`, `Mitigation`, `Contingency`, `Owner Role`, and `Trigger`.
- `Definition-of-Done.md`: Explicit Definition of Ready and Definition of Done checklists for documentation notes, Rust core/sync/eval crates (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `cargo tree -p weft-core` zero-Tauri check), Tauri desktop UI, and evaluation deliverables.

- [ ] **Step 3: Audit Stage 4 files for zero fabricated deadlines, complete IDs, and valid wikilinks, then commit**

Run:
```powershell
$ErrorActionPreference = 'Stop'
$files = @(
  'docs/03-planning/Work-Breakdown-Structure.md',
  'docs/03-planning/Milestones-and-Roadmap.md',
  'docs/03-planning/Risk-Register.md',
  'docs/03-planning/Definition-of-Done.md'
)
$allNames = (Get-ChildItem docs -Recurse -File -Filter *.md) | ForEach-Object { $_.BaseName }
foreach ($f in $files) {
  $raw = Get-Content $f -Raw -Encoding UTF8
  foreach ($k in @('title:', 'status:', 'created: 2026-12-09', 'updated: 2026-12-09', 'tags:', 'related:')) {
    if ($raw -notmatch [regex]::Escape($k)) { throw "Missing '$k' in $f" }
  }
  if ($raw -match '\b(TBD|TODO|FIXME)\b') { throw "Placeholder in $f" }
  if ($raw -match '(?i)master prompt') { throw "External Master Prompt citation in $f" }
  if ($raw -match '2027-\d{2}-\d{2}') { throw "Possible fabricated future deadline date in $f" }
  [regex]::Matches($raw, '\[\[([^\]|#]+)') | ForEach-Object {
    $t = $_.Groups[1].Value.Trim()
    if ($allNames -notcontains $t) { throw "Broken wikilink [[$t]] in $f" }
  }
}
$risk = Get-Content 'docs/03-planning/Risk-Register.md' -Raw -Encoding UTF8
1..12 | ForEach-Object { $id = ('RISK-{0:D2}' -f $_); if ($risk -notmatch "\b$id\b") { throw "Missing $id" } }
$wbs = Get-Content 'docs/03-planning/Work-Breakdown-Structure.md' -Raw -Encoding UTF8
0..7 | ForEach-Object { if ($wbs -notmatch "\bWBS-$_\b") { throw "Missing WBS-$_" } }
$road = Get-Content 'docs/03-planning/Milestones-and-Roadmap.md' -Raw -Encoding UTF8
if ($road -notmatch '(?i)provisional') { throw "Roadmap missing provisional disclaimer" }
if ($road -notmatch '```mermaid') { throw "Missing Mermaid dependency graph in Milestones-and-Roadmap.md" }
Write-Output "STAGE4_AUDIT_OK (WBS=0..7, RISK=01..12)"
```
Expected: Prints `STAGE4_AUDIT_OK (WBS=0..7, RISK=01..12)` with exit code 0.

Commit:
```powershell
git add docs/03-planning/
git commit -m "docs(stage-4): author WBS, provisional roadmap, risk register, and DoD"
```

---

### Task 6: Stage 5 — Verification & Evaluation Design + Stage 0–5 Vault Sync (`docs/05-quality-and-evaluation/` & indexes)

**Files:**
- Create: `docs/05-quality-and-evaluation/Test-Strategy.md`
- Create: `docs/05-quality-and-evaluation/Correctness-Evaluation.md`
- Create: `docs/05-quality-and-evaluation/Performance-Evaluation.md`
- Create: `docs/05-quality-and-evaluation/Diff-Accuracy-Evaluation.md`
- Create: `docs/05-quality-and-evaluation/Usability-Study-Plan.md`
- Create: `docs/05-quality-and-evaluation/Evaluation-Results.md`
- Modify: `docs/00-Home.md`
- Modify: `docs/00-project/Documentation-Conventions.md`
- Modify: `docs/00-project/Open-Questions-and-Assumptions.md`
- Modify: `docs/02-requirements/Requirements-Traceability-Matrix.md`
- Modify: `docs/00-project/Change-Log.md`

**Interfaces:**
- Consumes: All Stage 0–4 docs (`FR-001`..`FR-032`, `NFR-001`..`NFR-012`, `AC-001`..`AC-044`, `ADR-0001`..`ADR-0008`, `WBS-0`..`WBS-7`, `RISK-01`..`RISK-12`)
- Produces: Complete Stage 5 test/evaluation protocols (`TEST-001`..`TEST-044+`), pending Stage 7 results template, and synchronized Stage 0–5 vault traceability ready for Stage 6 vertical-slice plans (Plans 3–5).

- [ ] **Step 1: Author `Test-Strategy.md`, `Correctness-Evaluation.md`, and `Performance-Evaluation.md`**

- `Test-Strategy.md`: Unit, integration, property-based (`proptest`), sync-fault-injection, and desktop smoke test pyramid + complete traceability table mapping `TEST-001`..`TEST-044+` to 100% of `FR-001`..`FR-032`, `NFR-001`..`NFR-012`, and `AC-001`..`AC-044`.
- `Correctness-Evaluation.md`: `proptest` state-machine generators (`Add`, `Delete`, `Rename`, `Edit`, `Move`, `Reorder`, `Checkpoint`, `Sync`, `InterruptedSync`), shrinking & fixed-seed reproduction policy, canonical `ProjectedTree` equality check, structural invariants (`acyclic`, `valid parent/child`, `deterministic ordering`, `child rescue on deleted parent`), and semantic diff + unknown-actor test oracle checks.
- `Performance-Evaluation.md`: `criterion 0.8.2` benchmark matrix sweeping graduated workloads (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` accumulated changes), separating local Automerge/diff CPU time from LAN transport latency, RSS memory & on-disk byte growth measurement procedure, reproducibility metadata template (OS, CPU, RAM, Rust version, `--release` flags, sample count, warm-up), with **zero fabricated thresholds or results**.

- [ ] **Step 2: Author `Diff-Accuracy-Evaluation.md`, `Usability-Study-Plan.md`, and `Evaluation-Results.md`**

- `Diff-Accuracy-Evaluation.md`: Authored ground-truth corpus protocol covering single operations, multi-step sequential edits, concurrent multi-author edits, cyclic moves, and delete-vs-child rescue; multi-label precision/recall/F1 matching rules (`ADR-0007`) and explicit ambiguity categorization (no forced false certainty).
- `Usability-Study-Plan.md`: Ethics-gated (`OQ-05`) within-subjects counterbalanced design (8–12 volunteers; Group 1: Review Mode -> Silent-Merge Mode; Group 2: Silent-Merge Mode -> Review Mode on parallel change sets), task scenarios, completion time & change-identification accuracy metrics, post-task System Usability Scale / brief structured debrief, data anonymization & retention rules, and small-convenience-sample statistical limitations.
- `Evaluation-Results.md`: Explicit `status: Pending Stage 7 Execution` template with empty placeholder tables (`Pending — Stage 7`) for correctness, performance, diff accuracy, and usability—strictly zero fabricated measurements.

- [ ] **Step 3: Sync Stage 0–5 vault indexes, `Open-Questions-and-Assumptions.md`, `Requirements-Traceability-Matrix.md`, and `Change-Log.md`**

- `Documentation-Conventions.md`: Add `WBS-`, `TEST-`, `M0`..`M7` prefixes and convert Stage 3–5 plain-text references (`[[Architecture-Overview]]`, `[[Work-Breakdown-Structure]]`, `[[Test-Strategy]]`) to `[[Wikilinks]]`.
- `Open-Questions-and-Assumptions.md`: Update `OQ-01`..`OQ-04`, `OQ-07`, `OQ-08` to record their Stage 3 ADR resolutions (`[[ADR-0002]]`..`[[ADR-0007]]`, noting `ADR-0003`/`ADR-0004` empirically validated by the Task 3 spike while Stage 6 workspace pins remain pending in `OQ-06` and university ethics approval remains open in `OQ-05`).
- `Requirements-Traceability-Matrix.md`: Populate `ADR-*` and `TEST-*` links in the traceability rows for all 32 FRs and 12 NFRs.
- `docs/00-Home.md` & `docs/00-project/Change-Log.md`: Add Stage 3, Stage 4, and Stage 5 document tables/checklists to `00-Home.md` (linking Plan 2 `[[2026-12-09-stage-3-to-5-architecture-planning-evaluation]]` and updating `Current Stage` to `Stages 0–5 Complete; Ready for Stage 6 Vertical-Slice Implementation`), and log Stages 3–5 completion in `Change-Log.md`.

- [ ] **Step 4: Run full Stage 0–5 vault, `TEST-*` traceability, and `Evaluation-Results` audit, then commit**

Run:
```powershell
$ErrorActionPreference = 'Stop'
$allDocs = Get-ChildItem docs -Recurse -File -Filter *.md
$names = $allDocs | ForEach-Object { $_.BaseName }
$vaultDocs = Get-ChildItem 'docs/00-Home.md','docs/00-project','docs/01-research','docs/02-requirements','docs/03-planning','docs/04-architecture','docs/05-quality-and-evaluation' -Recurse -File -Filter *.md
foreach ($d in $vaultDocs) {
  $raw = Get-Content $d.FullName -Raw -Encoding UTF8
  if ($raw -match '(?i)master prompt') { throw "External Master Prompt found in $($d.FullName)" }
  foreach ($k in @('title:', 'status:', 'created:', 'updated:', 'tags:', 'related:')) {
    if ($raw -notmatch "(?m)^$k") { throw "Missing frontmatter '$k' in $($d.FullName)" }
  }
  if ($raw -match '\b(TBD|TODO|FIXME)\b') { throw "Placeholder in $($d.FullName)" }
  [regex]::Matches($raw, '\[\[([^\]|#]+)') | ForEach-Object {
    $t = $_.Groups[1].Value.Trim()
    if ($names -notcontains $t) { throw "Broken wikilink [[$t]] in $($d.FullName)" }
  }
}
$ts = Get-Content 'docs/05-quality-and-evaluation/Test-Strategy.md' -Raw -Encoding UTF8
$rtm = Get-Content 'docs/02-requirements/Requirements-Traceability-Matrix.md' -Raw -Encoding UTF8
1..32 | ForEach-Object { $id = ('FR-{0:D3}' -f $_); if ($ts -notmatch "\b$id\b") { throw "Test-Strategy missing $id" } }
1..12 | ForEach-Object { $id = ('NFR-{0:D3}' -f $_); if ($ts -notmatch "\b$id\b") { throw "Test-Strategy missing $id" } }
1..44 | ForEach-Object { $id = ('AC-{0:D3}' -f $_); if ($ts -notmatch "\b$id\b") { throw "Test-Strategy missing $id" } }
2..8 | ForEach-Object { $adr = ('ADR-{0:D4}' -f $_); if ($rtm -notmatch "\b$adr\b") { throw "RTM missing $adr" } }
if ($rtm -notmatch '\bTEST-\d{3}\b') { throw "RTM missing TEST-* IDs" }
$evalRes = Get-Content 'docs/05-quality-and-evaluation/Evaluation-Results.md' -Raw -Encoding UTF8
if ($evalRes -notmatch 'Pending Stage 7') { throw "Evaluation-Results.md must explicitly state Pending Stage 7" }
cargo test --manifest-path spikes/move-tree-spike/Cargo.toml
if ($LASTEXITCODE -ne 0) { throw "Spike test failed" }
Write-Output "STAGE5_COMPLETE_AUDIT_OK (VaultDocs=$($vaultDocs.Count), BrokenWikilinks=0)"
```
Expected: Prints `STAGE5_COMPLETE_AUDIT_OK (VaultDocs=..., BrokenWikilinks=0)` with exit code 0.

Commit:
```powershell
git add docs/05-quality-and-evaluation/ docs/00-Home.md docs/00-project/Documentation-Conventions.md docs/00-project/Open-Questions-and-Assumptions.md docs/00-project/Change-Log.md docs/02-requirements/Requirements-Traceability-Matrix.md
git commit -m "docs(stage-5): author test and evaluation protocols and sync Stage 0-5 vault"
```
