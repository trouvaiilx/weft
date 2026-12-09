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
  - "[[Requirements-Overview]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Requirements-Traceability-Matrix]]"
  - "[[2026-12-09-weft-design]]"
---

# Open Questions and Assumptions

> **Status:** `Active` (All entries carry `Assumption` or `Open question` labels until resolved and promoted with verified evidence.)

This register tracks working assumptions (`ASM-*`) and unresolved technical or governance questions (`OQ-*`) carried across Stages 0–7.

---

## 1. Working Assumptions (`ASM-01`..`ASM-06`)

| ID | Statement | Status | Basis & Validation Plan |
|---|---|---|---|
| **ASM-01** | In-memory tree projection and React tree rendering remain sufficiently responsive for typical hierarchical documents (under ~2,000 nodes) without virtualized diffing or incremental caching. | `Assumption` | Stated as provisional baseline in [[2026-12-09-weft-design]] §6; bound to `NFR-005`, `UC-036`, and `AC-037` for empirical `criterion` scale sweeps in `weft-eval` (Stage 5/7). |
| **ASM-02** | Collaborators operate over a trusted local area network and accept self-asserted `display_name` strings and device-local timestamps without cryptographic authentication. | `Assumption` | Reflects non-goal of accounts/auth in [[Scope-and-Boundaries]]; bound to `FR-015`, `FR-028`, `NFR-007`, `UC-016`, and `UC-028` and documented explicitly as a trust limitation in [[Stakeholders-and-Actors]] and Stage 7. |
| **ASM-03** | A single-type titled plain-text node tree (`title` + Automerge `Text` `body`) adequately models hierarchical documents for evaluating all five structural operations (`add`, `delete`, `rename`, `edit`, `move`). | `Assumption` | Selected user design in [[2026-12-09-weft-design]] §5.1; modeled cleanly across all five operations (`FR-005`..`FR-009`) and 36 Stage 2 use cases (`UC-001`..`UC-036`); empirical diff-accuracy (`NFR-006`) and usability (`NFR-012`) validation pending Stage 7. |
| **ASM-04** | Approximately 8–12 volunteer participants can be recruited for a within-subjects usability comparison between Review Mode and Silent-Merge Mode. | `Assumption` | Sourced from [[Project-Outline-Reference]] §5 and operationalized in `FR-031`, `NFR-012`, `UC-035`, and `AC-044`; strictly gated on university ethics clearance (`OQ-05`) and volunteer availability. |
| **ASM-05** | Direct TCP/WebSocket LAN connections (with manual `IP:port` fallback alongside optional mDNS) will function reliably across Windows, macOS, and Linux test machines or VMs despite host firewalls or blocked multicast. | `Assumption` | Motivated `FR-016`, `NFR-009`, `UC-018`, and `AC-041`; verified during Stage 6 cross-platform LAN testing. |
| **ASM-06** | `automerge` `v0.12.0` historical snapshot reading (`ReadDoc::get_at`, `get_heads`, `fork_at`), change-graph inspection (`get_changes`, `ActorId`, `Author`, `timestamp`, `message`), and incremental sync state (`sync::State`) are sufficient for semantic attribution when paired with an application-level batch rationale schema rather than custom CRDT storage. | `Assumption` | Grounded in [[2026-12-09-weft-design]] §4 and Stage 2 requirements (`FR-015`, `FR-019`, `FR-024`..`FR-028`, `NFR-001`); core `automerge v0.12.0` APIs verified in [[Literature-Review]] §3 (`SRC-17`), with rationale-batch grouping (`OQ-02`) and identity mapping (`OQ-07`) pending Stage 3 ADR validation. |

---

## 2. Open Questions (`OQ-01`..`OQ-08`)

| ID | Question | Status | Impact & Target Resolution Stage |
|---|---|---|---|
| **OQ-01** | **Move-tree cycle tie-breaking rule:** What exact deterministic total-order projection rule (contrasted against Kleppmann et al.'s `[SRC-04]` in-CRDT undo/redo move log) should break concurrent cyclic `move` operations and govern concurrent delete-vs-child rescue in `weft-core`? | `Open question` | Directly governs Stage 2 requirements `FR-022`, `FR-023`, `NFR-002` (`UC-022`, `UC-023`, `AC-022`, `AC-023`, `AC-034`); Stage 1 literature (`[[Literature-Review]]` §4) framed the trade-off; resolve via Stage 3 Move-Tree Projection Spike, ADR, and `proptest` invariants. |
| **OQ-02** | **Automerge rationale-batch metadata strategy:** Given that Stage 1 API verification (`automerge v0.12.0`, `SRC-17`) confirmed `CommitOptions::with_message` attaches messages only at commit time—whereas continuous debounced auto-commit produces immutable `ChangeHash` commits before a user clicks "Checkpoint / Add rationale note"—should rationale notes be stored as an explicit in-document checkpoint record referencing `[start_heads..end_heads]` or via deferred transaction batching? | `Open question` | Affects `weft-core` commit boundary, auto-commit durability (`FR-011`, `UC-010`), optional checkpointing (`FR-026`, `UC-024`), and attribution digest (`UC-028`, `AC-011`, `AC-026`); resolve in Stage 3 Rationale ADR. |
| **OQ-03** | **Local persistence backend & crash safety:** Should local storage use atomic per-document files on disk or an embedded SQLite store for Automerge bytes, encoded `sync::State` (`encode`/`decode` verified in `SRC-17`), and external `last_seen_heads`, and in what order must writes flush to prevent torn checkpoints? | `Open question` | Governs `ACT-3` durability (`FR-002`, `FR-012`, `FR-014`, `FR-020`, `NFR-004`, `UC-002`, `UC-010`..`UC-015`, `UC-031`) and interrupted-sync recovery (`AC-002`, `AC-012`, `AC-014`, `AC-020`, `AC-036`); resolve in Stage 3 Persistence ADR. |
| **OQ-04** | **Fractional indexing & sibling tie-breaking:** Which `order_key` generation scheme (informed by Wallace's P2P fractional indexing with random jitter `[SRC-16]` and LSEQ adaptive dense IDs `[SRC-07]`) and deterministic tie-breaker (`NodeId` / `ActorId`) guarantees collision-free sibling ordering without unbounded key growth? | `Open question` | Governs sibling reordering (`FR-010`, `UC-009`, `AC-010`) and tree ordering invariants (`NFR-002`, `AC-034`); resolve via Stage 3 Data-Model ADR. |
| **OQ-05** | **University ethics approval & report template specifics:** What formal ethics approval steps and consent forms does the university require before recruiting the 8–12 usability participants, and what BIT304 report template applies? | `Open question` | Hard gate on Stage 5–7 participant recruitment and human-subject data collection (`NFR-012`, `AC-044`, human study execution of `UC-035`) while `FR-031`'s software mode toggle stays testable offline; confirm with academic supervisor before Stage 5 study execution. |
| **OQ-06** | **Pinned crate and frontend package versions:** Official `2026-12-09` stable crates verified in Stage 1 (`[[Source-Register]]` `SRC-17`–`SRC-23`) are `automerge` `0.12.0` (MIT), `tauri` `2.13.0` (Apache-2.0 OR MIT), `tokio-tungstenite` `0.30.0` (MIT), `mdns-sd` `0.22.1` (Apache-2.0 OR MIT), `proptest` `1.12.0` (MIT OR Apache-2.0), and `criterion` `0.8.2` (Apache-2.0 OR MIT), with `automerge_repo` (`0.3.0`) and `samod-core` (`0.16.0`) evaluated and deferred in favor of direct `sync::State`. Exact `Cargo.lock` pins and React/TypeScript/Vite frontend package versions remain to be locked at workspace initialization. | `Open question` | Required by `NFR-011`, `UC-036`, and `AC-043` reproducibility before scaffolding Cargo/pnpm workspaces; finalize exact lockfile pins in Stage 3/6 setup. |
| **OQ-07** | **Automerge `0.12.0` `ActorId` vs. `Author` attribution binding:** Stage 1 API verification (`SRC-17`) revealed that `automerge 0.12.0` exposes `Change::author() -> Option<Author<'_>>` alongside `Change::actor_id()`. Should Weft map `display_name` purely through an in-document `actors: Map<ActorId, ActorProfile>` directory, populate `Author`, or combine both while honoring unauthenticated LAN limits (`SRC-05`)? | `Open question` | Governs identity configuration, solo-edit exclusion, and honest attribution (`FR-015`, `FR-025`, `FR-028`, `NFR-007`, `UC-016`, `UC-025`, `UC-028`, `UC-029`, `AC-015`, `AC-025`, `AC-028`, `AC-039`); resolve in Stage 3 Identity & Attribution ADR. |
| **OQ-08** | **Compound semantic diff facet aggregation:** When multiple structural/content operations hit the same `NodeId` across `[last_seen_heads..target_heads]` (e.g., `add` + immediate `rename`, or `move` + `rename` + `edit` across multiple authors), what canonical classification and scoring rules ensure unambiguous digest presentation and ground-truth precision/recall/F1 evaluation (`OBJ-5`)? | `Open question` | Stage 2 specified multi-facet/multi-author flagging requirements in `FR-027`, `FR-028`, `NFR-006`, `UC-026`..`UC-029`, `AC-027`, `AC-028`, and `AC-038`; finalize exact formal classification and multi-label scoring rules in Stage 3 Semantic Diff ADR. |
