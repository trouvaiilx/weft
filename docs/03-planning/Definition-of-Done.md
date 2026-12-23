---
title: Definition of Done
status: Proposed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-4
  - planning
  - definition-of-ready
  - definition-of-done
  - quality-gates
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Acceptance-Criteria]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[Persistence-and-Transport]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Risk-Register]]"
---

# Definition of Done

> **Status:** `Proposed` (Establishes mandatory Definition of Ready and Definition of Done quality gates for documentation notes, Rust crates, Tauri desktop UI, and Stage 7 evaluation deliverables across `WBS-4`..`WBS-7`.)

No work package in [[Work-Breakdown-Structure]] or milestone in [[Milestones-and-Roadmap]] may be marked complete until every applicable gate below passes with directly observed verification output.

---

## 1. Documentation & Obsidian Vault Notes (`docs/`)

### Definition of Ready (DoR)
- Upstream dependency stages or design specs exist and have clear epistemic status labels (`Confirmed`, `Proposed`, `Assumption`, `Open question`, `Out of scope`).
- Target file path, note purpose, and canonical identifier prefix (`FR-`, `NFR-`, `UC-`, `AC-`, `ADR-`, `WBS-`, `RISK-`, `TEST-`) conform to [[Documentation-Conventions]].

### Definition of Done (DoD)
- [ ] **YAML Frontmatter:** File begins with all 6 mandatory fields (`title`, `status`, `created: 2026-12-09`, `updated: YYYY-MM-DD`, `tags`, `related`).
- [ ] **Epistemic Honesty:** Zero unverified claims promoted to `Confirmed`; zero fabricated citations, deadlines, benchmark figures, or study results.
- [ ] **Zero Placeholders & Zero Broken Links:** PowerShell vault audit confirms zero unfinished-marker abbreviations and 100% valid Obsidian wikilinks resolving to existing notes in `docs/`.
- [ ] **Mermaid Compatibility:** Diagrams use supported Mermaid syntax with quoted labels containing parentheses/brackets, zero angle brackets or semicolons inside node labels, zero HTML tags, and accompanying prose captions.
- [ ] **Traceability & Git:** Upstream/downstream IDs are linked in [[Requirements-Traceability-Matrix]] (when applicable) and committed cleanly on the working branch without pushing unless explicitly requested.

---

## 2. Rust Core, Sync & Evaluation Crates (`weft-core`, `weft-sync`, `weft-eval`)

### Definition of Ready (DoR)
- Relevant Stage 3 ADRs (`ADR-0002`–`ADR-0008`), Stage 3d subsystem spec, and mapped `FR-*` / `NFR-*` / `AC-*` / `TEST-*` criteria are finalized.
- `Cargo.lock` dependency pins (`OQ-06`) match Stage 1 verified crates (`automerge 0.12.0`, `tokio-tungstenite 0.30.0`, `mdns-sd 0.22.1`, `proptest 1.12.0`, `criterion 0.8.2`).

### Definition of Done (DoD)
- [ ] **Formatting Gate:** `cargo fmt --all -- --check` exits `0`.
- [ ] **Strict Lint Gate:** `cargo clippy --workspace --all-targets -- -D warnings` exits `0` with zero warnings.
- [ ] **Workspace Test Gate:** `cargo test --workspace` exits `0`, covering unit tests, deterministic cycle/rescue regression tests, persistence fault-injection tests, and `weft-eval` `proptest` convergence suites with zero skipped or relaxed assertions.
- [ ] **Core Modularity Boundary (`NFR-008`, `AC-040`):** `cargo tree -p weft-core` (and `cargo tree -p weft-eval`) confirms **zero** Tauri (`tauri`, `wry`, `tao`), webview, or frontend runtime dependencies; `cargo tree -p weft-core` also confirms **zero** `tokio`, `tokio-tungstenite`, `mdns-sd`, or `iroh` dependencies (networking stays in `weft-sync`, Stage 6f amendment `2026-12-21`).
- [ ] **Privacy-Safe Logging (`NFR-010`, `AC-042`; `NFR-013`, `AC-062`):** Diagnostic logs and error messages omit node `title`, `body` (including formatted bodies and link targets), diff excerpts, rationale `note` strings, invite codes and room secrets by default, verified by unit assertions and static inspection.
- [ ] **Offline-Safe Live Tests (`NFR-013`, Stage 6f):** Live collaboration tests run on loopback with relays disabled, so the test gate never needs internet access; cross-network behaviour is checked manually and recorded in [[Development-Log]].
- [ ] **Crash-Safe Persistence (`NFR-004`, `AC-014`):** Atomic temp-write, `sync_all()`, Windows-safe rename retries, and strict flush order (`doc.automerge` before `sync_states/<peer>.bin`) verified against simulated mid-write faults.
- [ ] **Git Hygiene:** Clean incremental commit with passing verification commands recorded; build artifacts excluded by `.gitignore`.
- [ ] **Checks on GitHub:** `.github/workflows/checks.yml` passes on the pull request. It runs the Rust and frontend gates; what it cannot see (the desktop window, macOS, two computers) is still tried by hand and recorded.
- [ ] **Others' work:** A new font, icon or library has a licence Weft can use, and fonts and icons are added to `THIRD-PARTY-NOTICES.md`.
- [ ] **Version:** A pull request that changes the app raises the version once, as [[Versioning]] says, and adds to `CHANGELOG.md`.

---

## 3. Tauri Desktop Application (`apps/desktop`)

### Definition of Ready (DoR)
- `weft-core` (`WBS-5.1`, `WBS-5.4`) and `weft-sync` (`WBS-5.3`) APIs consumed by `src-tauri` are stable and verified.
- Desktop UI/UX structure is designed using the `impeccable` skill (`c:\Users\Yuuji\weft\.agent\skills\impeccable\SKILL.md`) and **user approval** has been obtained for user-facing UI/UX choices ([[2026-12-09-weft-design]] §3.3).

### Definition of Done (DoD)
- [ ] **Typecheck & Frontend Build:** `pnpm --dir apps/desktop typecheck` (or `tsc --noEmit`) and `pnpm --dir apps/desktop build` succeed cleanly with zero errors.
- [ ] **Thin IPC Boundary (`NFR-008`):** `apps/desktop/src-tauri` contains zero direct Automerge CRDT map mutation, custom tree projection, or semantic diff computation—strictly delegating to `WeftService` and `weft-sync`.
- [ ] **Frontend Purity & Scope ([[Scope-and-Boundaries]]):** React/TS views render IPC snapshots without duplicate domain logic and exclude all `Out of scope` features (cloud sync, accounts/RBAC, live cursors, selective revert, or inferred intent). Rich text is in scope since the `2026-12-21` amendment: the editor maps block lists to and from ProseMirror for display only, while validation, storage and the plain projection stay in `weft-core` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]); this item originally also excluded "rich text".
- [ ] **Functional & Study Workflows:** Workspace switching, tree editing (`add`/`edit`/`rename`/`delete`/`move`/reorder), optional rationale checkpointing, manual `IP:port` + optional mDNS LAN sync, `.weft` import/export, review digest with node/tombstone jump, snapshot-locked `"Mark reviewed"`, and `Review` vs. `SilentMerge` study toggle (`FR-031`) verified end-to-end.
- [ ] **Cross-Platform Smoke Verification (`NFR-009`):** Desktop client builds and executes core local editing + manual `IP:port` LAN sync cleanly on Windows, macOS, and Linux targets (or verified VMs), with any OS firewall/mDNS caveats logged.

---

## 4. Stage 7 Evaluation & Final Report Deliverables (`WBS-6`, `WBS-7`)

### Definition of Ready (DoR)
- Stage 5 evaluation protocols ([[Test-Strategy]], [[Correctness-Evaluation]], [[Performance-Evaluation]], [[Diff-Accuracy-Evaluation]], [[Usability-Study-Plan]]) and frozen `WBS-5` product build are complete.
- **Usability Study Hard Gate (`OQ-05`):** Institutional/supervisor ethics clearance and approved participant consent forms are confirmed prior to any volunteer recruitment or human-subject data collection (`WBS-6.5`).

### Definition of Done (DoD)
- [ ] **Correctness (`NFR-001`, `NFR-002`):** `weft-eval` `proptest` convergence and invariant suites execute against the final frozen code baseline with seeds, iteration counts, and zero failures recorded in [[Evaluation-Results]].
- [ ] **Graduated Performance (`NFR-005`):** All 9 points of the graduated benchmark matrix (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes) execute via `criterion` plus RSS and storage-size measurements on documented hardware/OS, with zero extrapolated numbers.
- [ ] **Diff Accuracy (`NFR-006`):** Ground-truth corpus oracle evaluates precision, recall, and F1 across all five operations and compound/multi-author conflicts, logging raw confusion counts alongside aggregate scores.
- [ ] **Usability Study (`NFR-012`, `ASM-04`):** Counterbalanced within-subjects comparison (`Review` vs. `SilentMerge`) completes under approved ethics protocol (`OQ-05`) with anonymized aggregate timing, accuracy, and participant feedback recorded honestly.
- [ ] **Synthesis & Traceability Closure (`OBJ-7`):** [[Requirements-Traceability-Matrix]] links every `OBJ-1`..`OBJ-7`, `FR-001`..`FR-052`, and `NFR-001`..`NFR-015` to observed verification artifacts; design trade-offs and trust limitations (`ASM-02`) are documented in the BIT304 final report (`OQ-05` template).
