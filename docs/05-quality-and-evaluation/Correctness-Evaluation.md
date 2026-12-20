---
title: Correctness Evaluation Protocol
status: Proposed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-5
  - evaluation
  - correctness
  - proptest
  - invariants
related:
  - "[[00-Home]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[Test-Strategy]]"
  - "[[Evaluation-Results]]"
---

# Correctness Evaluation Protocol

> **Status:** `Proposed` (Defines the Stage 5 property-based convergence, structural invariant, interrupted-sync, and attribution oracle protocol executed headlessly in `crates/weft-eval` via `proptest 1.12.0` during `WBS-5.2` and `WBS-6.1`; builds directly on empirical lessons from Stage 3c `spikes/move-tree-spike/`.)

This protocol satisfies `OBJ-3`, `OBJ-5`, `NFR-001`, `NFR-002`, and `NFR-011` (`TEST-021`..`TEST-023`, `TEST-033`, `TEST-034`, `TEST-043`, `TEST-045`..`TEST-048`). Every randomized scenario executes headlessly against `weft-core` (`ACT-5`) with zero Tauri or webview runtime dependencies (`NFR-008`, `AC-040`).

---

## 1. State-Machine Execution & Oracle Loop

```mermaid
flowchart TD
  INIT["Initialize K Replicas (K in 2..=5) from Genesis Document and Seeded RNG"] --> STEP["Execute Next Generated Action (Add, Delete, Rename, RenameDocument, Edit, Format, Move, Reorder, Checkpoint, Sync, InterruptedSync)"]
  STEP --> INV["Assert 6 Structural Invariants on Active Replica ProjectedTree"]
  INV -->|"More Actions"| STEP
  INV -->|"Schedule Complete"| FULL["Execute Permuted Full-Mesh Pairwise Sync Rounds to Mutual Quiescence"]
  FULL --> MIRROR["Run Independent Mirror Schedule with Reversed Pairwise Sync Order"]
  MIRROR --> CONV["Assert Identical current_heads, Identical ProjectedTree, and Save/Load Round-Trip Equality"]
  CONV --> ORACLES["Assert Semantic Diff, Solo-Edit Exclusion, Snapshot-Lock, and Unknown-Actor Oracles"]
```

*Figure 1: Headless `proptest` state-machine workflow checking continuous post-step tree invariants, arbitrary-order multi-replica convergence, persistence round-trips, and review-layer semantic diff oracles.*

---

## 2. `proptest 1.12.0` Action Generators

Unlike Stage 3c's 3-replica prototype (`spikes/move-tree-spike/tests/convergence_spike.rs`), production `crates/weft-eval` drives `WeftService` / `WeftDocument` across $K \in \{2, 3, 4, 5\}$ offline replicas using eleven symbolic action generators (`RenameDocument` added in Stage 6d, `Format` in Stage 6e):

| Generator Action | Symbolic Parameters & Strategy | Domain Behavior & Edge-Case Exercise | Target Reqs & ADRs |
|---|---|---|---|
| **`Add`** | `replica_idx`, `parent_slot: usize`, `after_sibling_slot: Option<usize>`, `title_seed`, `body_seed` | Selects a live node at `parent_slot % live.len()` (or root `None`) and invokes `add_node` using deterministic RNG-seeded base-62 jittered `order_key`. | `FR-005`, `ADR-0002` |
| **`Delete`** | `replica_idx`, `target_slot: usize` | Selects a live node and calls `delete_node_subtree`, cascading `deleted = true` to currently live descendants while leaving unseen concurrent children on peer replicas live. | `FR-008`, `FR-023`, `ADR-0003` |
| **`Rename`** | `replica_idx`, `target_slot: usize`, `new_title` | Updates `title` on a live node without altering `NodeId`, `body`, or subtree; occasionally collides titles across peers. | `FR-007`, `FR-021` |
| **`RenameDocument`** (Stage 6d) | `replica_idx`, `title_seed`, `collide_pool: bool` | Calls `WeftDocument::set_title` with a padded unique title or a title from a small shared pool (so concurrent renames collide and some writes are no-ops); asserts the trimmed title is visible and that a write happened only when the title changed. After the final Forward/Mirror full-mesh sync, every replica must report the same document title. | `FR-033`, `FR-021`, `NFR-001` |
| **`Edit`** | `replica_idx`, `target_slot: usize`, `splice_spec` | Applies overlapping character insertions, deletions, and `\n` multi-line edits to `NodeRecord.body` via Automerge `Text`. Since Stage 6e a rich body is edited as the editor would, by rewriting its last run through `edit_node_body_blocks` (marks kept), because `edit_node_body` refuses rich bodies. | `FR-006`, `FR-021` |
| **`Format`** (Stage 6e) | `replica_idx`, `target_slot: usize`, `format_mode`, `seed` | Reads the body as blocks (one paragraph per line for a plain body) and applies one step: toggle bold or italic on part of a run, cycle the block type (paragraph, heading 1–3, bulleted, numbered), indent or outdent (up to 6 parents), link or unlink a run, split off a formatted list item, or join a block into the previous one (or add a hard line break); writes it with `edit_node_body_blocks` and asserts a rich body reads back exactly as written (normalized). Mixed with `Edit` and syncs, it exercises the first formatting of plain bodies, concurrent mark and block changes, and merges after interrupted syncs. | `FR-035`, `FR-021`, `NFR-001`, `ADR-0010` |
| **`Move`** | `replica_idx`, `node_slot: usize`, `target_parent_slot: Option<usize>`, `after_slot: Option<usize>` | Reparents a live node to root or any non-descendant live node (triggering concurrent move cycles across partitioned replicas); separately samples invalid self/descendant targets expecting `InvalidMoveCycle`. | `FR-009`, `FR-022`, `ADR-0003` |
| **`Reorder`** | `replica_idx`, `node_slot: usize`, `slot_position` | Calls `reorder_node` to shift a sibling before, between, or after existing siblings—including stress sequences that intentionally create equal-key tie scenarios to exercise `UC-009` `7a` recovery. | `FR-010`, `ADR-0002` |
| **`Checkpoint`** | `replica_idx`, `note_text` | Flushes pending commits and invokes `add_rationale_checkpoint` spanning the replica's most recent un-annotated edits (`[start_heads..end_heads]`); separately tests whitespace-only notes expecting `EmptyRationaleNote`. | `FR-011`, `FR-026`, `ADR-0004` |
| **`Sync`** | `peer_a: usize`, `peer_b: usize`, `include_duplicate_replay: bool` | Drives full bidirectional `sync::State` exchange between `(peer_a, peer_b)` until both report quiescence; optionally replays a stale message to verify duplicate-delivery idempotence (`NFR-001`). | `FR-019`, `NFR-001` |
| **`InterruptedSync`** | `peer_a: usize`, `peer_b: usize`, `deliver_frames: usize` | Delivers strictly $m \in [1, \text{total}-1]$ sync frames before simulating socket drop, persists partial `doc.automerge` + encoded `sync::State` (`encode()`/`decode()`), allows further local edits on either replica, and later resumes `Sync`. | `FR-020`, `NFR-004`, `ADR-0005` |

---

## 3. Deterministic Shrinking & Fixed-Seed Reproduction Policy (`NFR-011`)

To make every failure actionable (`RISK-01`) and every Stage 7 run scientifically reproducible (`AC-043`):

1. **Index-Based Symbolic Shrinking:** Action generators sample tree targets using modulo/bounded integer indices (`slot: usize`) rather than raw `Uuid` bytes, and inject deterministic `JitterSource` PRNG streams seeded from the test case seed. When `proptest` shrinks a long failing trace (for example, 80 operations), shrinking deletes irrelevant operations and lowers replica/node indices cleanly toward the minimal counterexample (such as a 2-move cycle or 1-delete-1-add pair).
2. **Dual Execution Profiles:**
   - **PR / Iterative Verification (`WBS-5.2`):** Runs `256`–`512` cases per property suite with deterministic seed logging so `cargo test -p weft-eval` remains responsive during development.
   - **Stage 7 Release Campaign (`WBS-6.1`):** Runs `>= 1,000` cases across multi-replica (2–5 peer) partition schedules with explicit `PROPTEST_RNG_ALGORITHM=cc` / fixed `TestRng` seed persisted alongside Git commit SHA, `rustc --version`, `automerge 0.12.0`, and `proptest 1.12.0` pins.
3. **Permanent Regression Promotion:** Any counterexample discovered during Stage 6 or Stage 7 (including `.proptest-regressions` seeds) is promoted into a named deterministic unit regression test in `weft-core` / `weft-eval` before closing `M5` or `M7b`.

---

## 4. Canonical `ProjectedTree` Equality & Structural Invariants

### 4.1 Multi-Replica Convergence Assertions (`NFR-001`, `AC-033`)

At the end of every generated schedule, `weft-eval` runs two synchronization schedules from the identical diverged pre-sync states:
- **Forward Order:** Permuted pairwise sync edges until all $K$ replicas reach mutual quiescence.
- **Mirror Order:** Reversed pairwise sync order across an independent clone of the pre-sync replicas.

Across all $K$ replicas in **both** runs, assertions verify:
1. Sorted `current_heads` (`Vec<ChangeHash>`) are **identical** across all $K$ replicas and across both Forward and Mirror schedules.
2. Materialized `ProjectedTree` (`roots`, `nodes` `BTreeMap`, `tombstones` `BTreeMap`, and `anomalies`) is **structurally equal** (`tree_i == tree_j`) across all replicas.
3. Serializing via `AutoCommit::save()` and reloading via `WeftDocument::open_document(...)` produces an **identical** `ProjectedTree`.

### 4.2 Continuous Structural Invariants (`NFR-002`, `AC-034`)

After **every** local mutation, **every** `InterruptedSync` boundary, and final convergence, `assert_valid_projected_tree(&tree)` asserts all seven invariants (the seventh added in Stage 6e):

| Invariant | Exact Verification Condition |
|---|---|
| **1. Disjoint Tombstones** | `tree.nodes.keys()` and `tree.tombstones.keys()` have empty intersection (`deleted == false` vs. `deleted == true`). |
| **2. Strict Acyclicity** | Walking `node.parent_id` upward from every $u \in \text{tree.nodes}$ reaches `None` without revisiting any `NodeId`. |
| **3. Parent-Child Symmetry** | If `node.parent_id == None`, `u` appears in `tree.roots`; if `Some(pid)`, `pid` exists in `tree.nodes` (never `tombstones`) and `tree.nodes[pid].children` contains `u`. Conversely, every `cid` in `parent.children` has `nodes[cid].parent_id == Some(parent_id)`. |
| **4. Full Reachability (No Orphans)** | Depth-first traversal from `tree.roots` visits every node in `tree.nodes` exactly once. |
| **5. Deterministic Sibling Order** | `tree.roots` and every `ProjectedNode::children` vector are strictly increasing under `(order_key.as_str(), id)`, and every `order_key` is non-empty base-62 not ending in `'0'`. |
| **6. Rescue & Cycle Transparency** | Every live node whose `raw_parent_id` is tombstoned, missing, or self-referential has `rescued == true`, a valid `ChildRescued` record in `tree.anomalies`, and a surviving ancestor or `None`; every cycle edge broken in Phase B has `cycle_broken == true`, `parent_id == None`, and a matching `CycleBroken` record in `tree.anomalies`. |
| **7. Rich Bodies Well Formed** (Stage 6e) | For every node with `body_blocks`: at least one block; `body` equals the block texts joined with `\n` (the plain projection); only headings have a level, within `1..=3`; at most `6` parents; no empty run, no `U+FFFC` in a run, and adjacent runs differ in marks. Replica equality (§4.1) compares `body_blocks` as part of `ProjectedNode`. |

---

## 5. Semantic Diff, Attribution & Unknown-Actor Test Oracles

Beyond tree convergence, `crates/weft-eval` executes deterministic and property-based verification over the review layer (`FR-024`..`FR-030`, `NFR-007`, `TEST-024`..`TEST-030`, `TEST-045`, `TEST-048`):

1. **Solo Self-Edit Exclusion Oracle (`FR-025`, `AC-025`):** For any interval `[H_seen..H_target]` where a replica's local `ActorId`(s) edited node `N_solo` without remote touches or remote anomalies, `compute_digest` must exclude `N_solo` from `entries` and increment `solo_local_nodes_excluded`; concurrently edited `N_both` must remain in `entries` with both actors and `is_compound_or_conflict == true`.
2. **Unknown-Actor & Author Interop Oracle (`FR-028`, `NFR-007`, `ADR-0006`):**
   - Changes authored by an `ActorId` absent from `root.actors` (including synthetic commits carrying opaque `automerge::Change::author()` bytes) must resolve with `is_unknown_actor == true` and `display_label == "Unknown actor (<short-id>)"`—never guessing a name from `Author` bytes.
   - Two distinct `ActorId`s sharing normalized `display_name` (for example `"Sam"` and `"  sam "`) must both include distinct `short_id` suffixes (`"Sam (<short-id>)"`).
   - Edits without matching `(start_heads..end_heads] ∩ Δ` checkpoints must yield `[RationaleStatus::NotProvided]`.
3. **Multi-Peer Concurrent DAG Oracle (`ADR-0007`, `TEST-045`):** Joining Peer B from Peer A at `H_A` (`last_seen = H_A`), then merging Peer C's concurrent branch `H_C || H_A` (even with `C.timestamp < A.timestamp` and an LWW scalar overwrite losing to Peer A's title), must yield zero pre-join Peer A commits while surfacing Peer C's changes with `is_compound_or_conflict == true`.
4. **Snapshot-Locked Review Oracle (`FR-030`, `AC-030`):** Computing a digest at `H1`, receiving remote sync up to `H2`, and invoking `mark_reviewed(doc_id, H1)` must advance `last_seen_heads` strictly to `H1` so a subsequent `compute_digest` covers exactly `(H1..H2]`.
