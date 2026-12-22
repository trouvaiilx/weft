---
title: Open Questions and Assumptions
status: Active
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-0
  - stage-6a
  - stage-6b
  - stage-6c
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
  - "[[Architecture-Overview]]"
  - "[[Data-Model]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Risk-Register]]"
  - "[[Test-Strategy]]"
  - "[[Correctness-Evaluation]]"
  - "[[Performance-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Usability-Study-Plan]]"
  - "[[Evaluation-Results]]"
  - "[[2026-12-10-stage-6a-weft-core-and-eval]]"
  - "[[2026-12-10-stage-6b-weft-sync]]"
  - "[[2026-12-10-stage-6c-desktop-app]]"
  - "[[Development-Log]]"
  - "[[Known-Limitations]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Open Questions and Assumptions

> **Status:** `Active` (All entries carry `Assumption` or `Open question` labels until resolved and promoted with verified evidence.)

This register tracks working assumptions (`ASM-*`) and unresolved technical or governance questions (`OQ-*`) carried across Stages 0–7.

---

## 1. Working Assumptions (`ASM-01`..`ASM-06`)

| ID | Statement | Status | Basis & Validation Plan |
|---|---|---|---|
| **ASM-01** | In-memory tree projection and React tree rendering remain sufficiently responsive for typical hierarchical documents (under ~2,000 nodes) without virtualized diffing or incremental caching. | `Assumption` | Stated as provisional baseline in [[2026-12-09-weft-design]] §6; bound to `NFR-005`, `UC-036`, and `AC-037` for empirical `criterion` scale sweeps (`50 / 500 / 2,000` nodes × `100 / 1,000 / 10,000` changes) in [[Performance-Evaluation]] (`TEST-037`, Stage 7). |
| **ASM-02** | Collaborators operate over a trusted local area network and accept self-asserted `display_name` strings and device-local timestamps without cryptographic authentication. | `Assumption` | Reflects non-goal of accounts/auth in [[Scope-and-Boundaries]]; bound to `FR-015`, `FR-028`, `NFR-007`, `UC-016`, and `UC-028` and framed explicitly as an unauthenticated-LAN trust boundary in [[Stakeholders-and-Actors]], [[System-Context]], [[Identity-and-Attribution]], and Stage 7 (`OBJ-7`). *Amended `2026-12-21` (Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]]): live documents may also reach collaborators across the internet; there, only holders of the document's invite code can connect (`FR-038`), but names and timestamps stay self-asserted and an invite proves possession of the code, not identity.* |
| **ASM-03** | A single-type titled node tree (`title` + Automerge `Text` `body`, plain unless formatted with native marks and block markers) adequately models hierarchical documents for evaluating all five structural operations (`add`, `delete`, `rename`, `edit`, `move`). *Amended `2026-12-21` (Stage 6e, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]); originally "A single-type titled plain-text node tree". Formatting changes are scored inside `edit`, so the five-operation evaluation is unchanged.* | `Assumption` | Selected user design in [[2026-12-09-weft-design]] §5.1 (amended §5.1a); modeled across `FR-005`..`FR-010`, `UC-001`..`UC-036`, and [[Data-Model]]; empirical diff-accuracy (`NFR-006`, [[Diff-Accuracy-Evaluation]]) and usability (`NFR-012`, [[Usability-Study-Plan]]) validation pending Stage 7. |
| **ASM-04** | Approximately 8–12 volunteer participants can be recruited for a within-subjects comparison between Review Mode and Silent-Merge Mode. | `Assumption` | Sourced from [[Project-Outline-Reference]] §5 and operationalized in `FR-031`, `NFR-012`, `UC-035`, `AC-044`, and [[Usability-Study-Plan]] (`TEST-044`); strictly gated on university ethics clearance (`OQ-05`) and volunteer availability (`RISK-04`, `RISK-10`). |
| **ASM-05** | Direct TCP/WebSocket LAN connections (with manual `IP:port` fallback alongside optional mDNS) will function reliably across Windows, macOS, and Linux test machines or VMs despite host firewalls or blocked multicast. | `Assumption` | Motivated `FR-016`, `NFR-009`, `UC-018`, `AC-041`, [[Persistence-and-Transport]], and [[ADR-0008-LAN-Transport-and-Frontend-Stack|ADR-0008]]; verified during Stage 6/7 cross-platform LAN matrix (`TEST-041`, `RISK-03`). |
| **ASM-06** | `automerge` `v0.12.0` historical snapshot reading (`ReadDoc::get_at`, `get_heads`, `fork_at`), change-graph inspection (`get_changes`, `ActorId`, `Author`, `timestamp`, `message`), and incremental sync state (`sync::State`) are sufficient for semantic attribution when paired with an application-level batch rationale schema rather than custom CRDT storage. | `Assumption` | Grounded in [[2026-12-09-weft-design]] §4 and Stage 2 requirements (`FR-015`, `FR-019`, `FR-024`..`FR-028`, `NFR-001`); `automerge v0.12.0` APIs empirically validated in `spikes/move-tree-spike/` alongside [[ADR-0004-Rationale-Batch-Metadata-Schema|ADR-0004]] and [[ADR-0006-Identity-Attribution-and-Automerge-Author|ADR-0006]], awaiting full production implementation and Stage 7 `weft-eval` verification (`TEST-026`, `TEST-038`). |

---

## 2. Open Questions (`OQ-01`..`OQ-08`)

| ID | Question | Status | Impact & Target Resolution Stage |
|---|---|---|---|
| **OQ-01** | **Move-tree cycle tie-breaking rule:** What exact deterministic total-order projection rule (contrasted against Kleppmann et al.'s `[SRC-04]` in-CRDT undo/redo move log) should break concurrent cyclic `move` operations and govern concurrent delete-vs-child rescue in `weft-core`? | `Proposed (Resolved in Stage 3 ADR; Spike-Validated)` | **Resolved in [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]** and [[Data-Model]] §5 (subtree tombstone cascade on live descendants + 3-phase pure deterministic `project_tree` with upward ancestor rescue and descending `(move_seq, move_actor, NodeId)` cycle breaking). **Empirically validated** in `spikes/move-tree-spike/` (`5 passed; 0 failed` including 256-case `proptest` on `2026-12-09`); full production `weft-eval` verification defined in [[Correctness-Evaluation]] (`TEST-022`, `TEST-023`, `TEST-033`, `TEST-034`). |
| **OQ-02** | **Automerge rationale-batch metadata strategy:** Given that Stage 1 API verification (`automerge v0.12.0`, `SRC-17`) confirmed `CommitOptions::with_message` attaches messages only at commit time—whereas continuous debounced auto-commit produces immutable `ChangeHash` commits before a user clicks "Checkpoint / Add rationale note"—should rationale notes be stored as an explicit in-document checkpoint record referencing `[start_heads..end_heads]` or via deferred transaction batching? | `Proposed (Resolved in Stage 3 ADR; Spike-Validated)` | **Resolved in [[ADR-0004-Rationale-Batch-Metadata-Schema]]**, [[Data-Model]], and [[Review-and-Semantic-Diff-Design]] §2.3 (continuous debounced `AutoCommit::commit()` omitting synthetic messages + in-document `checkpoints: Map<CheckpointId, CheckpointRecord>` binding `[start_heads..end_heads]` intersected with $\Delta$). **Empirically validated** (`get_at`, `list_range` via `get_checkpoints(None)`, linear `fork_at` + `get_changes` via `changes_between` — while `list_range_at` and divergent-branch `changes_between` were compile-checked pending Plan 3 `weft-core` unit tests) in `spikes/move-tree-spike/`; production tests bound in `TEST-011`, `TEST-026`. |
| **OQ-03** | **Local persistence backend & crash safety:** Should local storage use atomic per-document files on disk or an embedded SQLite store for Automerge bytes, encoded `sync::State` (`encode`/`decode` verified in `SRC-17`), and external `last_seen_heads`, and in what order must writes flush to prevent torn checkpoints? | `Proposed (Resolved in Stage 3 ADR)` | **Resolved in [[ADR-0005-Local-Persistence-and-Crash-Recovery]]** and [[Persistence-and-Transport]] §1–§3 (`FsLocalStore` isolated per-`DocumentId` directories, same-dir temp file -> `write_all` -> `sync_all()` -> handle close -> atomic rename, strict `doc.automerge` -> `sync_state` -> `last_seen.json` flush ordering, `.weft` v1 archive envelope); Stage 6 fault-injection checks bound in `TEST-014`, `TEST-020`, `TEST-036`. |
| **OQ-04** | **Fractional indexing & sibling tie-breaking:** Which `order_key` generation scheme (informed by Wallace's P2P fractional indexing with random jitter `[SRC-16]` and LSEQ adaptive dense IDs `[SRC-07]`) and deterministic tie-breaker (`NodeId` / `ActorId`) guarantees collision-free sibling ordering without unbounded key growth? | `Proposed (Resolved in Stage 3 ADR)` | **Resolved in [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]** and [[Data-Model]] §3 (base-62 fractional `order_key` with running `upper` bound, non-`'0'` termination, 2-digit jitter, `(order_key, NodeId)` canonical sort tie-breaking, and minimal tied-run recovery); Stage 6/7 verification in `TEST-010`, `TEST-034`, `TEST-048`. |
| **OQ-05** | **University ethics approval & report template specifics:** What formal ethics approval steps and consent forms does the university require before recruiting the 8–12 usability participants, and what BIT304 report template applies? | `Open question` | **Remains Open (Hard Gate on Stage 7 Human Study & Final Formatting):** Governs participant recruitment and data collection for `NFR-012`, `AC-044`, `TEST-044`, `WBS-6.5`, and [[Usability-Study-Plan]] plus final report template in `WBS-7.2` (`RISK-04`); software `StudyMode::SilentMerge` toggle (`FR-031`, `TEST-031`) proceeds offline in Stage 6. Confirm with academic supervisor prior to `M7b`. |
| **OQ-06** | **Pinned crate and frontend package versions:** Official `2026-12-09` stable crates verified in Stage 1 ([[Source-Register]] `SRC-17`–`SRC-23`) and locked across Stage 6a–6c `Cargo.lock` (originally locked under `rustc 1.98.1` / `cargo 1.98.1` and verified in Stage 6c under `rustc 1.100.1` / `cargo 1.100.1`) are `automerge` `0.12.0` (MIT), `base64` `0.22.1`, `serde` `1.0.230`, `serde_json` `1.0.157`, `thiserror` `2.0.21`, `uuid` `1.29.3`, `proptest` `1.12.0` (MIT OR Apache-2.0), `criterion` `0.8.2` (Apache-2.0 OR MIT), `tokio` `1.54.1`, `tokio-tungstenite` `0.30.0` (MIT; transitive `tungstenite` `0.30.0`), `mdns-sd` `0.22.1` (Apache-2.0 OR MIT), `futures-util` `0.3.34`, `tauri` `2.13.0`, `tauri-build` `2.8.0`, and `tauri-plugin-dialog` `2.9.0` ([[ADR-0008-LAN-Transport-and-Frontend-Stack]]). Stage 6c frontend packages frozen in `apps/desktop/pnpm-lock.yaml` (`pnpm 12.11.2`, `node v24.21.0`) are `react` `19.3.1`, `react-dom` `19.3.1`, `lucide-react` `1.89.0`, `@tauri-apps/api` `2.13.0`, and `@tauri-apps/plugin-dialog` `2.9.0`, with devDependencies `vite` `6.4.6`, `typescript` `5.9.3`, `@vitejs/plugin-react` `4.7.0`, `vitest` `5.1.2`, `@testing-library/react` `16.3.3`, `@testing-library/jest-dom` `8.0.0`, `@types/react` `19.3.3`, `@types/react-dom` `19.3.0`, and `jsdom` `31.0.1` (`automerge_repo` `0.3.0` and `samod-core` `0.16.0` remain deferred). | `Resolved (Cargo.lock & pnpm-lock.yaml Locked in Stage 6c)` | **All Workspace Rust Crates & Desktop Frontend Dependencies Locked (`WBS-5.1`–`WBS-5.5`, `M7a`):** Required by `NFR-011`, `UC-036`, `AC-043`, and `TEST-043`; Stage 6a (`weft-core`, `weft-eval`), Stage 6b (`weft-sync`), and Stage 6c (`weft-desktop`) Rust pins are frozen in `Cargo.lock` (Stage 6f adds `iroh` `1.7.0` and `blake3` `1.8.9` to `weft-sync`, both MIT OR Apache-2.0 compatible) and all `apps/desktop` JS/TS packages are frozen in `apps/desktop/pnpm-lock.yaml` ([[Development-Log]]) prior to Stage 7 (`M7b`). |
| **OQ-07** | **Automerge `0.12.0` `ActorId` vs. `Author` attribution binding:** Stage 1 API verification (`SRC-17`) revealed that `automerge 0.12.0` exposes `Change::author() -> Option<Author<'_>>` alongside `Change::actor_id()`. Should Weft map `display_name` purely through an in-document `actors: Map<ActorId, ActorProfile>` directory, populate `Author`, or combine both while honoring unauthenticated LAN limits (`SRC-05`)? | `Proposed (Resolved in Stage 3 ADR)` | **Resolved in [[ADR-0006-Identity-Attribution-and-Automerge-Author]]** and [[Identity-and-Attribution]] (strict separation of private `LocalUserId` in `local_profile.json` from shared `ActorId`, in-document `actors` directory, `Change::author()` interop without fabricated names, `Unknown actor (<short-id>)`, duplicate disambiguation, solo-edit exclusion, and unauthenticated LAN caveat `ASM-02`); verified in `TEST-015`, `TEST-025`, `TEST-028`, `TEST-039`, `TEST-048`. |
| **OQ-08** | **Compound semantic diff facet aggregation:** When multiple structural/content operations hit the same `NodeId` across `[last_seen_heads..target_heads]` (e.g., `add` + immediate `rename`, or `move` + `rename` + `edit` across multiple authors), what canonical classification and scoring rules ensure unambiguous digest presentation and ground-truth precision/recall/F1 evaluation (`OBJ-5`)? | `Proposed (Resolved in Stage 3 ADR)` | **Resolved in [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]** and [[Review-and-Semantic-Diff-Design]] (hybrid `project_tree` snapshots + `changes_between` DAG patch traversal, multi-facet `SemanticFacet` rules, `is_compound_or_conflict` flagging, multi-peer `H_A \|\| H_C` protection, and `(NodeId, FacetLabel)` micro-F1 oracle); Stage 5–7 accuracy corpus specified in [[Diff-Accuracy-Evaluation]] (`TEST-027`, `TEST-038`, `TEST-045`). |
