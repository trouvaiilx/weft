---
title: Open Questions and Assumptions
status: Active
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-0
  - assumptions
  - open-questions
related:
  - "[[00-Home]]"
  - "[[Documentation-Conventions]]"
  - "[[Repository-Baseline]]"
  - "[[2026-12-09-weft-design]]"
---

# Open Questions and Assumptions

> **Status:** `Active` (All entries carry `Assumption` or `Open question` labels until resolved and promoted with verified evidence.)

This register tracks working assumptions (`ASM-*`) and unresolved technical or governance questions (`OQ-*`) carried out of Stage 0 into Stages 1–7.

---

## 1. Working Assumptions (`ASM-01`..`ASM-06`)

| ID | Statement | Status | Basis & Validation Plan |
|---|---|---|---|
| **ASM-01** | In-memory tree projection and React tree rendering remain sufficiently responsive for typical hierarchical documents (under ~2,000 nodes) without virtualized diffing or incremental caching. | `Assumption` | Stated as provisional baseline in [[2026-12-09-weft-design]] §6; will be empirically tested via `criterion` scale sweeps in `weft-eval` (Stage 5/7). |
| **ASM-02** | Collaborators operate over a trusted local area network and accept self-asserted `display_name` strings and device-local timestamps without cryptographic authentication. | `Assumption` | Reflects non-goal of accounts/auth in [[Scope-and-Boundaries]]; documented explicitly as a trust limitation in [[Stakeholders-and-Actors]] and Stage 7. |
| **ASM-03** | A single-type titled plain-text node tree (`title` + Automerge `Text` `body`) adequately models hierarchical documents for evaluating all five structural operations (`add`, `delete`, `rename`, `edit`, `move`). | `Assumption` | Selected user design in [[2026-12-09-weft-design]] §5.1; validated during Stage 2 use cases and Stage 7 diff-accuracy/usability evaluation. |
| **ASM-04** | Approximately 8–12 volunteer participants can be recruited for a within-subjects usability comparison between Review Mode and Silent-Merge Mode. | `Assumption` | Sourced from [[Project-Outline-Reference]] §5; subject to university ethics clearance (`OQ-05`) and volunteer availability. |
| **ASM-05** | Direct TCP/WebSocket LAN connections (with manual `IP:port` fallback alongside optional mDNS) will function reliably across Windows, macOS, and Linux test machines or VMs despite host firewalls or blocked multicast. | `Assumption` | Motivated manual `IP:port` requirement in [[2026-12-09-weft-design]] §5.7; verified during Stage 6 cross-platform LAN testing. |
| **ASM-06** | The Automerge Rust crate exposes heads-based historical read/checkout and change-graph inspection (`get_changes`, `ActorId`, timestamps, change messages) sufficient for semantic attribution without custom CRDT storage. | `Assumption` | Grounded in [[2026-12-09-weft-design]] §4; must be verified directly against official Automerge Rust crate docs in Stage 1 (`OQ-02`, `OQ-06`). |

---

## 2. Open Questions (`OQ-01`..`OQ-06`)

| ID | Question | Status | Impact & Target Resolution Stage |
|---|---|---|---|
| **OQ-01** | **Move-tree cycle tie-breaking rule:** What exact Kleppmann-style or deterministic total-order rule should break concurrent cyclic `move` operations (and interact with concurrent delete-vs-child rescue) during tree projection? | `Open question` | Directly governs CRDT tree convergence and diff accuracy; resolve via Stage 1 CRDT tree literature review + Stage 3 technical spike, ADR, and `proptest` invariants. |
| **OQ-02** | **Automerge rationale-batch metadata strategy:** How should optional author rationale notes ("Checkpoint / Add rationale note") associate with recent debounced auto-committed edits in Automerge metadata? | `Open question` | Affects `weft-core` commit boundary and attribution digest; resolve via Stage 1 Automerge API verification + Stage 3 ADR. |
| **OQ-03** | **Local persistence backend & crash safety:** Should local storage use atomic per-document files on disk or an embedded SQLite store for Automerge bytes, sync states, and `last_seen_heads`, and in what order must writes flush to prevent torn checkpoints? | `Open question` | Affects `ACT-3` durability and interrupted-sync recovery; resolve in Stage 3 persistence ADR. |
| **OQ-04** | **Fractional indexing & sibling tie-breaking:** Which `order_key` generation scheme and deterministic concurrent tie-breaker (`NodeId` / `ActorId` comparison) guarantees collision-free sibling ordering without unbounded key growth? | `Open question` | Affects `move` and concurrent sibling insertion invariants; resolve via Stage 1 research + Stage 3 data-model ADR. |
| **OQ-05** | **University ethics approval & report template specifics:** What formal ethics approval steps and consent forms does the university require before recruiting the 8–12 usability participants, and what BIT304 report template applies? | `Open question` | Hard gate on Stage 7 participant recruitment and data collection; confirm with academic supervisor before Stage 5 study execution. |
| **OQ-06** | **Pinned crate and frontend package versions:** Which exact stable versions and compatible licenses of `automerge`, `tauri`, LAN transport (`tokio-tungstenite` or alternative), `mdns-sd`, `proptest`, `criterion`, and React/TypeScript packages will be pinned? | `Open question` | Required before scaffolding Cargo/pnpm workspaces; verify official registries and APIs in Stage 1 and finalize before Stage 6. |
