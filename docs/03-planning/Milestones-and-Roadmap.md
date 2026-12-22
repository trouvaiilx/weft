---
title: Milestones and Roadmap
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-4
  - planning
  - milestones
  - roadmap
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Requirements-Overview]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[2026-12-09-stage-0-to-2-foundations-research-requirements]]"
  - "[[2026-12-09-stage-3-to-5-architecture-planning-evaluation]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Risk-Register]]"
  - "[[Definition-of-Done]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[2026-12-17-stage-6d-document-lifecycle]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[2026-12-21-stage-6e-prosemirror-editor]]"
  - "[[2026-12-21-stage-6f-live-collaboration]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
---

# Milestones and Roadmap

> **Status:** `Proposed` (**Provisional — pending course deadline confirmation.** Milestone ordering and exit gates are binding engineering dependencies; zero calendar dates, sprint durations, or external submission deadlines are fabricated prior to formal confirmation against the BIT304 academic calendar and `OQ-05`.)

This roadmap aligns Weft's five-plan delivery sequence (`Plan 1`–`Plan 5`) with provisional milestones `M0`..`M7`, explicit dependency gates, and release-tier boundaries (`MVP` vs. `Evaluation / Extended` vs. `Excluded`).

---

## 1. Provisional Milestone Dependency Graph

```mermaid
flowchart LR
  M0["M0: Stage 0 Baseline (Plan 1, Done)"] --> M1["M1: Stage 1 Research and APIs (Plan 1, Done)"]
  M1 --> M2["M2: Stage 2 Requirements and RTM (Plan 1, Done)"]
  M2 --> M3["M3: Stage 3 Architecture and Spike (Plan 2, Done)"]
  M3 --> M4["M4: Stage 4 Planning and Stage 5 Protocols (Plan 2, Done)"]
  M4 --> M5["M5: weft-core and weft-eval Verified (Plan 3)"]
  M5 --> M6["M6: weft-sync LAN and Recovery Verified (Plan 4)"]
  M6 --> M7A["M7a: Desktop UI via impeccable (Plan 5)"]
  M7A --> M7A1["M7a.1: Document Rename and Local Delete (Stage 6d)"]
  M7A1 --> M7A2["M7a.2: Section Body Editor and Rich Text (Stage 6e)"]
  M7A2 --> M7A3["M7a.3: Live Collaboration over LAN and Internet (Stage 6f)"]
  OQ5["Gate OQ-05: University Ethics and Report Template"] --> M7B["M7b: Technical and Usability Evaluation (Plan 5)"]
  M7A3 --> M7B
  M7B --> M7C["M7c: Final Synthesis and BIT304 Report (Plan 5)"]
```

*Figure 1: Dependency-driven provisional milestone chain (`M0`..`M7c`). No product implementation begins before `M4` (Stages 0–4 complete); human-subject execution in `M7b` is hard-gated on institutional ethics clearance (`OQ-05`).*

---

## 2. Milestone Schedule & 5-Plan Mapping (`Provisional`)

| Milestone | Plan & Stages | Linked WBS | Status / Schedule Standing | Concrete Exit Gate |
|---|---|---|---|---|
| **M0** | Plan 1 (Stage 0) | `WBS-0` | `Completed` (2026-12-09) | `.gitignore`, `README.md`, [[00-Home]], and `docs/00-project/*` committed with verified `OBJ-1`..`OBJ-7` and epistemic separation. |
| **M1** | Plan 1 (Stage 1) | `WBS-1` | `Completed` (2026-12-09) | Source-verified [[Source-Register]] (`SRC-01`–`SRC-28`), [[Literature-Review]], and [[Related-Systems-Review]] Problem-Gap Statement committed. |
| **M2** | Plan 1 (Stage 2) | `WBS-2` | `Completed` (2026-12-09) | 32 FRs, 12 NFRs, 36 UCs (`>= 30`), 44 ACs, and [[Requirements-Traceability-Matrix]] verified with zero orphans or scope leaks. |
| **M3** | Plan 2 (Stage 3) | `WBS-3` | `Completed` (2026-12-09) | Stage 3a/3b/3d architecture and ADRs (`ADR-0001`–`ADR-0008`) committed; `spikes/move-tree-spike/` passes deterministic + `>= 256`-case `proptest` convergence checks. |
| **M4** | Plan 2 (Stages 4 & 5a) | `WBS-4`, `WBS-5.0` | `Completed` (2026-12-09) | Stage 4 planning docs (`WBS-0`..`WBS-7`, `RISK-01`..`RISK-12`, DoR/DoD) and Stage 5 verification protocols (`docs/05-quality-and-evaluation/*`) committed and vault-audited. |
| **M5** | Plan 3 (Stage 6a Core) | `WBS-5.1`, `WBS-5.2`, `WBS-5.4` (core diff/`last_seen`) | `Provisional — pending course deadline confirmation` | Cargo workspace initialized (`OQ-06` locked); `weft-core` + `weft-eval` compile cleanly (`cargo fmt`, `clippy -D warnings`, `cargo test`), `cargo tree -p weft-core` shows zero Tauri/transport crates, and headless `proptest` convergence + core semantic diff suites pass. |
| **M6** | Plan 4 (Stage 6b LAN Sync) | `WBS-5.3`, `WBS-5.4` (sync integration) | `Provisional — pending course deadline confirmation` | `weft-sync` implements `SyncTransport` with manual `IP:port`, session-shared catalog filtering, framed `sync::State` exchange, interrupted-transfer resume, `.weft` archive portability, and optional mDNS discovery passing integration fault tests. |
| **M7a** | Plan 5 (Stage 6c Desktop UI) | `WBS-5.5` | `Provisional — pending course deadline confirmation` | `apps/desktop` Tauri v2 + React/TS/Vite shell designed via `impeccable` with explicit user approvals on UI/UX decisions; supports local editing, rationale checkpointing, LAN sync, review digest + jump-to-node/tombstone, and `Review` / `SilentMerge` toggle. |
| **M7a.1** | Stage 6d ([[2026-12-17-stage-6d-document-lifecycle]]) | `WBS-5.6` | `Completed` (merged into `main` through PR #5, `38b371a`) | `FR-033` and `FR-034` implemented and verified (`TEST-049`..`TEST-053`), docs updated in each commit, and a new frozen Stage 6 code baseline recorded; Stage 7 (`M7b`) starts only after the user confirms the product is polished. |
| **M7a.2** | Stage 6e ([[2026-12-21-stage-6e-prosemirror-editor]]) | `WBS-5.7` | `Completed` (merged into `main` through PR #9, `c0c76bf`; code baseline `eea6e52`) | Phase A (TipTap body editor) and Phase C (native rich text) implemented and verified (`TEST-054`..`TEST-059`, `FR-006` amended, `FR-035`, `FR-036`), docs updated in each commit, and a new frozen Stage 6 code baseline recorded; Stage 7 (`M7b`) starts only after the user confirms the product is polished. |
| **M7a.3** | Stage 6f ([[2026-12-21-stage-6f-live-collaboration]]) | `WBS-5.8` | `In progress` (user decisions `2026-12-21`: before Stage 7; merged into `main` through PR #10, `595fb17`; code baseline `55b2468`; faults from the user's first test with another person fixed `2026-12-22` ([[Development-Log]] §8.8), new baseline not yet recorded; manual two-computer check still to be run) | Live collaboration over LAN and internet implemented and verified (`TEST-060`..`TEST-066`, `FR-037`..`FR-046`, `NFR-013`..`NFR-015`), the reported LAN digest bug fixed at its root causes, docs updated, a manual two-computer check recorded, and a new frozen Stage 6 code baseline recorded; Stage 7 (`M7b`) starts only after the user confirms the product is polished. |
| **M7b** | Plan 5 (Stage 7a Evaluation) | `WBS-6.1`–`WBS-6.5` | `Provisional — pending course deadline confirmation` *(Study gated on `OQ-05`)* | Full `proptest` invariants, graduated `criterion` sweeps (`50/500/2,000` × `100/1,000/10,000`), diff-accuracy F1 oracle, cross-OS (Windows/macOS/Linux) matrix, and ethics-approved 8–12 volunteer usability trials executed and logged. |
| **M7c** | Plan 5 (Stage 7b Report) | `WBS-7.1`, `WBS-7.2` | `Provisional — pending course deadline confirmation` *(Format gated on `OQ-05`)* | [[Evaluation-Results]] populated strictly from observed runs; [[Requirements-Traceability-Matrix]] closed; limitations, trust boundaries (`ASM-02`), and BIT304 final report delivered (`OBJ-7`). |

---

## 3. Parallel Governance Track (`OQ-05` & `OQ-06`)

To avoid critical-path blocking once implementation finishes:
1. **Institutional Ethics & Report Template (`OQ-05`):** Submit ethics application, participant information sheet, and consent template to the academic supervisor in parallel with `M4`–`M6` so ethics clearance is ready before `M7b` (`WBS-6.5`) recruitment begins. Software implementation of `FR-031` (`SilentMerge` toggle) proceeds offline without waiting for participant recruitment.
2. **Toolchain Lockfile Freeze (`OQ-06`):** Lock `Cargo.lock` and `pnpm-lock.yaml` at the start of `M5` (`WBS-5.1`) and `M7a` (`WBS-5.5`) using verified Stage 1 crate versions (`automerge 0.12.0`, `tauri 2.13.0`, `tokio-tungstenite 0.30.0`, `mdns-sd 0.22.1`, `proptest 1.12.0`, `criterion 0.8.2`) for reproducible builds (`NFR-011`).

---

## 4. Release Tier Matrix (`MVP` vs. `Evaluation / Extended` vs. `Excluded`)

Aligned directly with [[Requirements-Overview]] §4–§5 and [[Scope-and-Boundaries]], every feature is partitioned into one of three release tiers:

| Tier | Target Milestones | Included Requirements (`FR-*` / `NFR-*`) | Core Capabilities Delivered |
|---|---|---|---|
| **Tier 1: `MVP` (Core Vertical Slice)** | `M5`–`M7a` (core slice) | `FR-001`..`FR-003`, `FR-005`..`FR-009`, `FR-011`..`FR-016`, `FR-019`, `FR-021`..`FR-025`, `FR-027`..`FR-030`, `FR-033`..`FR-047`; `NFR-001`..`NFR-003`, `NFR-006`..`NFR-008`, `NFR-011`, `NFR-013` | Local document create/open/rename/local delete/tree navigation; TipTap body editor with native rich text and formatting review (Stage 6e); opt-in live collaboration over LAN and internet with invites, carets, presence, follow, notices and base-aware writes, and inbound-sync refresh (Stage 6f); up to four independent editor panes (`2026-12-22`); `add`/`edit`/`rename`/`delete` tombstone/`move` reparent; debounced auto-commit & crash-safe restart reload; local `display_name` + `ActorId`; manual `IP:port` LAN sync via `sync::State`; deterministic cycle-breaking & child-rescue projection; external `last_seen_heads` + first-join init + solo-edit exclusion; hybrid semantic diff + honest actor/conflict digest + jump-to-node/tombstone + snapshot-locked `"Mark reviewed"`. |
| **Tier 2: `Evaluation / Extended` (Complete Study & Empirical Release)** | `M5`–`M7c` (full release) | `FR-004`, `FR-010`, `FR-017`, `FR-018`, `FR-020`, `FR-026`, `FR-031`, `FR-032`; `NFR-004`, `NFR-005`, `NFR-009`, `NFR-010`, `NFR-012`, `NFR-014`, `NFR-015` | Multi-document workspace isolation by `DocumentId`; fractional sibling `order_key` reordering; optional `mdns-sd` peer discovery; session-shared catalog filtering & pull; interrupted LAN transfer resume; optional rationale checkpointing (`checkpoints`); `.weft` backup export/import; `Review` vs. `SilentMerge` study toggle; headless `weft-eval` runner API; graduated scale benchmarks (`50/500/2000` × `100/1000/10000`), live propagation latency and room-scale resource characterization, Windows/macOS/Linux matrix, privacy-safe log redaction, and ethics-gated usability study. |
| **Tier 3: `Excluded` (`Won't` / `Out of scope`)** | Never scheduled | `Out of scope` per [[Scope-and-Boundaries]] & [[Requirements-Overview]] §5 | Cloud servers or Weft-operated sync servers (iroh's public relays as an encrypted fallback for live documents were moved into scope by the second `2026-12-21` amendment); user accounts, passwords, or RBAC (invite codes are not accounts); threaded comments, push notifications, or binary attachments (rich text, and real-time cursors, presence and in-app activity notices, were moved into scope by the `2026-12-21` amendments); pre-merge PR staging branches; automated selective per-change CRDT revert; automated synthesis/inference of unrecorded author intent. |
