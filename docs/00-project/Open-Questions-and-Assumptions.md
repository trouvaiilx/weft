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
  - "[[Research-Plan]]"
  - "[[Source-Register]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[2026-12-09-weft-design]]"
---

# Open Questions and Assumptions

> **Status:** `Active` (All entries carry `Assumption` or `Open question` labels until resolved and promoted with verified evidence.)

This register tracks working assumptions (`ASM-*`) and unresolved technical or governance questions (`OQ-*`) carried across Stages 0–7.

---

## 1. Working Assumptions (`ASM-01`..`ASM-06`)

| ID | Statement | Status | Basis & Validation Plan |
|---|---|---|---|
| **ASM-01** | In-memory tree projection and React tree rendering remain sufficiently responsive for typical hierarchical documents (under ~2,000 nodes) without virtualized diffing or incremental caching. | `Assumption` | Stated as provisional baseline in [[2026-12-09-weft-design]] §6; will be empirically tested via `criterion` scale sweeps in `weft-eval` (Stage 5/7). |
| **ASM-02** | Collaborators operate over a trusted local area network and accept self-asserted `display_name` strings and device-local timestamps without cryptographic authentication. | `Assumption` | Reflects non-goal of accounts/auth in [[Scope-and-Boundaries]]; documented explicitly as a trust limitation in [[Stakeholders-and-Actors]] and Stage 7. |
| **ASM-03** | A single-type titled plain-text node tree (`title` + Automerge `Text` `body`) adequately models hierarchical documents for evaluating all five structural operations (`add`, `delete`, `rename`, `edit`, `move`). | `Assumption` | Selected user design in [[2026-12-09-weft-design]] §5.1; validated during Stage 2 use cases and Stage 7 diff-accuracy/usability evaluation. |
| **ASM-04** | Approximately 8–12 volunteer participants can be recruited for a within-subjects usability comparison between Review Mode and Silent-Merge Mode. | `Assumption` | Sourced from [[Project-Outline-Reference]] §5; subject to university ethics clearance (`OQ-05`) and volunteer availability. |
| **ASM-05** | Direct TCP/WebSocket LAN connections (with manual `IP:port` fallback alongside optional mDNS) will function reliably across Windows, macOS, and Linux test machines or VMs despite host firewalls or blocked multicast. | `Assumption` | Motivated manual `IP:port` requirement in [[2026-12-09-weft-design]] §5.7; verified during Stage 6 cross-platform LAN testing. |
| **ASM-06** | `automerge` `v0.12.0` historical snapshot reading (`ReadDoc::get_at`, `get_heads`, `fork_at`), change-graph inspection (`get_changes`, `ActorId`, `Author`, `timestamp`, `message`), and incremental sync state (`sync::State`) are sufficient for semantic attribution when paired with an application-level batch rationale schema rather than custom CRDT storage. | `Assumption` | Grounded in [[2026-12-09-weft-design]] §4; core `automerge v0.12.0` APIs verified in [[Literature-Review]] §3 (`SRC-17`), with rationale-batch grouping (`OQ-02`) and identity mapping (`OQ-07`) pending Stage 3 ADR validation. |

---

## 2. Open Questions (`OQ-01`..`OQ-08`)

| ID | Question | Status | Impact & Target Resolution Stage |
|---|---|---|---|
| **OQ-01** | **Move-tree cycle tie-breaking rule:** What exact deterministic total-order projection rule (contrasted against Kleppmann et al.'s `[SRC-04]` in-CRDT undo/redo move log) should break concurrent cyclic `move` operations and govern concurrent delete-vs-child rescue in `weft-core`? | `Open question` | Directly governs CRDT tree convergence and diff accuracy; Stage 1 literature (`[[Literature-Review]]` §4) framed the trade-off; resolve via Stage 3 technical spike, ADR, and `proptest` invariants. |
| **OQ-02** | **Automerge rationale-batch metadata strategy:** Given that Stage 1 API verification (`automerge v0.12.0`, `SRC-17`) confirmed `CommitOptions::with_message` attaches messages only at commit time—whereas continuous debounced auto-commit produces immutable `ChangeHash` commits before a user clicks "Checkpoint / Add rationale note"—should rationale notes be stored as an explicit in-document checkpoint record referencing `[start_heads..end_heads]` or via deferred transaction batching? | `Open question` | Affects `weft-core` commit boundary, auto-commit durability, and attribution digest; resolve in Stage 3 Rationale ADR. |
| **OQ-03** | **Local persistence backend & crash safety:** Should local storage use atomic per-document files on disk or an embedded SQLite store for Automerge bytes, encoded `sync::State` (`encode`/`decode` verified in `SRC-17`), and external `last_seen_heads`, and in what order must writes flush to prevent torn checkpoints? | `Open question` | Affects `ACT-3` durability and interrupted-sync recovery; resolve in Stage 3 Persistence ADR. |
| **OQ-04** | **Fractional indexing & sibling tie-breaking:** Which `order_key` generation scheme (informed by Wallace's P2P fractional indexing with random jitter `[SRC-16]` and LSEQ adaptive dense IDs `[SRC-07]`) and deterministic tie-breaker (`NodeId` / `ActorId`) guarantees collision-free sibling ordering without unbounded key growth? | `Open question` | Affects `move` and concurrent sibling insertion invariants; resolve via Stage 3 Data-Model ADR. |
| **OQ-05** | **University ethics approval & report template specifics:** What formal ethics approval steps and consent forms does the university require before recruiting the 8–12 usability participants, and what BIT304 report template applies? | `Open question` | Hard gate on Stage 7 participant recruitment and data collection; confirm with academic supervisor before Stage 5 study execution. |
| **OQ-06** | **Pinned crate and frontend package versions:** Official `2026-12-09` stable crates verified in Stage 1 (`[[Source-Register]]` `SRC-17`–`SRC-23`) are `automerge` `0.12.0` (MIT), `tauri` `2.13.0` (Apache-2.0 OR MIT), `tokio-tungstenite` `0.30.0` (MIT), `mdns-sd` `0.22.1` (Apache-2.0 OR MIT), `proptest` `1.12.0` (MIT OR Apache-2.0), and `criterion` `0.8.2` (Apache-2.0 OR MIT), with `automerge_repo` (`0.3.0`) and `samod-core` (`0.16.0`) evaluated and deferred in favor of direct `sync::State`. Exact `Cargo.lock` pins and React/TypeScript/Vite frontend package versions remain to be locked at workspace initialization. | `Open question` | Required before scaffolding Cargo/pnpm workspaces; finalize exact lockfile pins in Stage 3/6 setup. |
| **OQ-07** | **Automerge `0.12.0` `ActorId` vs. `Author` attribution binding:** Stage 1 API verification (`SRC-17`) revealed that `automerge 0.12.0` exposes `Change::author() -> Option<Author<'_>>` alongside `Change::actor_id()`. Should Weft map `display_name` purely through an in-document `actors: Map<ActorId, ActorProfile>` directory, populate `Author`, or combine both while honoring unauthenticated LAN limits (`SRC-05`)? | `Open question` | Affects identity schema and multi-device attribution semantics; resolve in Stage 3 Identity & Attribution ADR. |
| **OQ-08** | **Compound semantic diff facet aggregation:** When multiple structural/content operations hit the same `NodeId` across `[last_seen_heads..target_heads]` (e.g., `add` + immediate `rename`, or `move` + `rename` + `edit` across multiple authors), what canonical classification and scoring rules ensure unambiguous digest presentation and ground-truth precision/recall/F1 evaluation (`OBJ-5`)? | `Open question` | Affects diff-accuracy oracle and UI digest formatting; specify in Stage 2 requirements and finalize in Stage 3 Semantic Diff ADR. |
