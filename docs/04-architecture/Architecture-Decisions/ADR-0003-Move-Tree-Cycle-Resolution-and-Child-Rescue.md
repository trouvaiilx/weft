---
title: "ADR-0003: Move-Tree Cycle Resolution and Child Rescue"
status: "Proposed (Empirically Validated by Move-Tree Spike)"
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - move-tree
  - projection
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Source-Register]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Component-Design]]"
---

# ADR-0003: Move-Tree Cycle Resolution and Child Rescue

## Status

`Proposed (Empirically Validated by Move-Tree Spike)` — Resolves `OQ-01` ([[Open-Questions-and-Assumptions]]); empirically validated via isolated Rust + `proptest` spike in `spikes/move-tree-spike/` (Stage 3c) ahead of Stage 3d ([[Data-Model]]) and Stage 6 (`crates/weft-core`).

---

## Context & Open Question

Under [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], nodes reside in a flat Automerge `nodes` map referencing `parent_id` and `deleted`. Although single-replica local moves reject moving a node beneath itself or its live descendants (`FR-009`, `WeftError::InvalidMoveCycle`), offline replicas can concurrently execute two locally valid operations whose CRDT union violates tree acyclicity or subtree visibility:

1. **Concurrent Move Cycle (`FR-022`, `UC-022`, `AC-022`):** Peer A moves `X` under `Y` while Peer B concurrently moves `Y` under `X` (or forms a longer `X -> Y -> Z -> X` cycle).
2. **Concurrent Delete vs. Child Add/Move (`FR-023`, `UC-023`, `AC-023`):** Peer A deletes parent `P` (which already contains pre-existing child `C_old` and grandchild `G_old` per `FR-008`, `AC-008`) while Peer B concurrently adds a new live child `C_new` under `P` or moves an existing external live node `M` under `P`.

**Open Question `OQ-01`** asks:

> *What exact deterministic total-order projection rule (contrasted against Kleppmann et al.'s `[SRC-04]` in-CRDT undo/redo move log) should break concurrent cyclic `move` operations and govern concurrent delete-vs-child rescue in `weft-core`?*

---

## Decision Drivers

- **Zero Lost Collaborative Work (`FR-022`, `FR-023`, [[2026-12-09-weft-design]] §5.6):** Neither cyclic moves nor concurrent delete-vs-child collisions may silently hide live nodes authored by a collaborating peer.
- **Preserved Subtree Deletion (`FR-008`, `AC-008`):** Deleting parent `P` sequentially must hide `P` and `P`'s pre-existing non-concurrent descendants (`C_old`, `G_old`) while preserving their `NodeId`, `title`, `body`, and prior `parent_id` for review inspection (`FR-029`).
- **Strong Eventual Consistency Without Custom CRDT Reimplementation (`NFR-001`, `NFR-002`, [[Scope-and-Boundaries]] §2):** Every replica holding identical Automerge heads—and every historical snapshot `project_tree(Some(&at_heads))`—must materialize the exact same cycle-free `ProjectedTree` purely deterministically, independent of message arrival order.
- **Explicit Conflict Visibility (`FR-022`, `FR-023`, `FR-028`):** Every broken cycle edge and every rescued child must be surfaced cleanly via `ProjectionAnomaly` and semantic diff facets (`SemanticFacet::CycleResolved`, `SemanticFacet::Rescued`).

---

## Alternatives Considered

### Option A: In-CRDT Kleppmann et al. (`[SRC-04]`) Undo/Redo Move Operation Log
- **Description:** Store an explicit event-sourced log of all `Move(op_id, old_parent, new_parent)` records inside an Automerge list and replay undo/redo transformations in total order when cycles occur, reverting the losing move to its previous parent.
- **Trade-offs:** Preserves prior-parent rollback semantics (`[SRC-04]`), *but* essentially embeds a second event-sourced CRDT log inside Automerge (Approach 3, rejected in [[2026-12-09-weft-design]] §4), increases storage/replay overhead on long histories (`NFR-005`), and complicates historical `get_at(&heads)` snapshot reads (`[SRC-17]`).

### Option B: Naive `P.deleted = true` Only + Heuristic Rescue of All Live Children
- **Description:** Set `deleted = true` exclusively on `P` in `delete_node_subtree(P)` without cascading tombstones to `P`'s existing subtree, and rescue any `!deleted` child pointing to a `deleted` parent.
- **Trade-offs:** Simple mutation path, *but* makes pre-existing child `C_old` indistinguishable from concurrently added `C_new` in static snapshot projection—either falsely rescuing `C_old` and breaking `FR-008`/`AC-008` subtree deletion, or hiding `C_new` and breaking `FR-023`/`AC-023` child rescue. Relying on raw Lamport clock comparison (`C.move_seq > P.delete_seq`) also fails when offline Peer A accumulated a higher Lamport counter on unrelated edits before deleting `P` than offline Peer B had when adding `C_new`.

### Option C: Subtree Tombstone Cascade on Known Live Descendants + Pure Deterministic `(move_seq, move_actor, NodeId)` Projection (Chosen)
- **Description:**
  1. `delete_node_subtree(P)` marks `deleted = true` atomically in one transaction on `P` **and** all descendants of `P` currently live in that replica's `ProjectedTree` (`C_old`, `G_old`). Concurrently added or moved children on disconnected peers (`C_new`, `M`) were absent from `P`'s local subtree and thus keep `deleted = false`.
  2. Each `NodeRecord` records `parent_id`, `move_seq: u64` (Lamport counter), and `move_actor: String` (hex `ActorId`), updated on `add_node` and `move_node`.
  3. `WeftDocument::project_tree(at_heads)` performs a pure, deterministic two-phase projection over the Automerge snapshot: first rescuing live (`!deleted`) nodes whose `parent_id` is tombstoned or missing up to the nearest surviving live ancestor (or document root `None`), then accepting parent edges in descending total order `(move_seq, move_actor, NodeId)` and breaking any edge that creates a cycle to document root `None`.
- **Trade-offs:** Pre-existing descendants deleted together with `P` are explicitly marked `deleted = true` (which slightly increases write size proportional to subtree size during delete, and means a concurrent move of a *pre-existing* child `C_old` out of `P` ends with `C_old.deleted = true` unless un-tombstoned), *but* satisfies both `AC-008` (pre-existing subtree deletion) and `AC-023` (concurrent new/external child rescue), requires zero event-sourced log inside Automerge, works identically at any historical `at_heads`, and guarantees mathematically cycle-free trees across all replicas.

---

## Decision

### 1. Lamport Move Metadata & Subtree Delete Rules

- **Lamport Clock (`move_seq` / `move_actor`):** Whenever a replica invokes `add_node` or `move_node` (reparenting), it computes:
  $$\text{next\_seq} = \max_{v \in \text{nodes}} (v.\text{move\_seq}) + 1$$
  (or `1` if `nodes` is empty) and writes `parent_id`, `move_seq = next_seq`, and `move_actor = local_actor_hex` onto the target `NodeRecord` inside a single `AutoCommit` transaction.
- **Local Move Cycle Guard (`FR-009`):** Before mutating Automerge, `move_node(node_id, Some(target_parent), ...)` walks `ProjectedTree` ancestors from `target_parent` upward. If `target_parent == node_id` or `node_id` is an ancestor of `target_parent`, it returns `Err(WeftError::InvalidMoveCycle { node_id, target_parent })` with zero CRDT mutation (`AC-009`). Moving to or beneath a tombstoned target parent returns `Err(WeftError::NodeTombstoned(...))` or `Err(WeftError::InvalidParent(...))`.
- **Subtree Deletion (`FR-008`, `AC-008`):** `delete_node_subtree(node_id)` verifies `node_id` exists (`NodeNotFound`) and is currently live (`NodeTombstoned` if already deleted), collects all currently live descendants of `node_id` from the replica's current `ProjectedTree`, and sets `deleted = true` on `node_id` and those known live descendants in one atomic Automerge transaction while preserving `parent_id`, `title`, `body`, and `order_key`. Any child `C_new` added or external node `M` moved beneath `node_id` concurrently on another offline replica was unseen at deletion time and therefore retains `deleted = false`.

### 2. Pure Deterministic `project_tree(at_heads)` Algorithm

Given an Automerge snapshot at `at_heads` (or latest `current_heads` when `None`), `project_tree` executes deterministically without mutating the CRDT:

1. **Snapshot Materialization:** Read all `NodeRecord` entries at `at_heads` via `ReadDoc::get_at` (`[SRC-17]`). Partition nodes into:
   - `tombstones`: every node with `deleted == true` -> recorded as `TombstoneRecord { id, last_parent_id: raw_parent_id, title, body }` ([[Component-Design]] §2.2).
   - `live`: every node with `deleted == false`.
2. **Phase A — Deleted / Missing Parent Rescue (`FR-023`):**
   For each live node $u \in \text{live}$ (iterated in deterministic `NodeId` order):
   - If $u.\text{raw\_parent\_id} = \text{None}$, set $\text{candidate\_parent}[u] = \text{None}$.
   - If $u.\text{raw\_parent\_id} = \text{Some}(p)$ and $p \in \text{live}$ ($p \ne u$), set $\text{candidate\_parent}[u] = \text{Some}(p)$.
   - If $u.\text{raw\_parent\_id} = \text{Some}(p)$ where $p \notin \text{nodes}$ or $p \in \text{tombstones}$ (or $p = u$):
     Walk upward through `nodes[cur].raw_parent_id` maintaining a `visited` set (initialized with $\{u, p\}$) until reaching either:
     - a live ancestor $a \in \text{live}$ ($a \ne u$) $\Rightarrow \text{rescued\_parent} = \text{Some}(a)$; OR
     - `None`, a missing ID, or an already-visited node $\Rightarrow \text{rescued\_parent} = \text{None}$ (document root).
     Set $\text{candidate\_parent}[u] = \text{rescued\_parent}$, mark $u.\text{rescued} = \text{true}$, and record `ProjectionAnomaly::ChildRescued { child_id: u, deleted_parent_id: p, rescued_parent_id: rescued_parent }` ([[Component-Design]] §2.2).
3. **Phase B — Total-Order Cycle Breaking (`FR-022`):**
   Sort all $u \in \text{live}$ by **descending** key `(u.move_seq, u.move_actor, u.id)` (`Ord` on `(u64, String, NodeId)`).
   Initialize `effective_parent[u] = None` for all $u \in \text{live}$.
   For each $u$ in this descending priority order:
   - Let $c = \text{candidate\_parent}[u]$.
   - If $c = \text{Some}(p)$:
     Walk upward from $p$ via `effective_parent` until reaching `None` or encountering $u$.
     - If $u$ is **not** reached (no cycle formed): set `effective_parent[u] = Some(p)`.
     - If $u$ **is** reached (edge $u \to p$ closes a cycle with higher-priority accepted edges): **break the edge** by leaving `effective_parent[u] = None` (document root), mark $u.\text{cycle\_broken} = \text{true}$, and record `ProjectionAnomaly::CycleBroken { node_id: u, broken_parent_id: p, reassigned_parent_id: None }`.
4. **Phase C — Canonical Child Lists & Sorting ([[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]):**
   Assemble `roots` (`effective_parent[u] == None`) and each `ProjectedNode::children`, sorting every sibling vector strictly by `(order_key, NodeId)`.

### 3. Mathematical Guarantees (`NFR-001`, `NFR-002`)

- **Acyclicity:** By induction over Phase B, `effective_parent` starts empty (acyclic) and only adds $u \to p$ when $u$ is unreachable above $p$; thus no cycle can ever exist in `ProjectedTree`.
- **No Dangling / Hidden Live Nodes:** Phase A ensures every `candidate_parent[u]` is either `None` or in `live`, and Phase B only keeps edges to `live` nodes or `None`.
- **Replica & Order Independence:** Because `ReadDoc::get_at` returns identical converged values on all replicas sharing identical `heads`, and Phases A–C are pure functions over deterministic `BTreeMap` / sorted keys, every converged replica emits the exact same `ProjectedTree` and `anomalies` vector regardless of sync order.

---

## Consequences

- **Positive:**
  - Highest-priority causal move `(move_seq, move_actor, NodeId)` wins deterministically in concurrent cycles while the displaced branch survives intact at root with an explicit `CycleBroken` flag.
  - Concurrent new or externally moved children beneath a tombstoned parent are rescued cleanly to the nearest surviving ancestor or root without breaking sequential subtree deletion (`AC-008`, `AC-023`).
  - Zero in-CRDT undo log required; historical tree projection `project_tree(Some(&at_heads))` operates uniformly at any snapshot.
- **Negative / Costs:**
  - Broken cycle edges re-parent to document root (`None`) rather than rolling back to the losing node's pre-move parent (`[SRC-04]`).
  - Deleting a large live subtree touches `deleted = true` on each currently known live descendant in that subtree.
- **Risks & Mitigations:**
  - *Concurrent move of a pre-existing child out of a deleted parent:* If Peer A deletes `P` (marking pre-existing `C_old.deleted = true`) while Peer B concurrently moves `C_old` under surviving `Q`, `C_old` remains tombstoned under `Q` (`AC-008` delete-wins over pre-existing subtree). This boundary behavior is documented explicitly and tested in the Stage 3c spike (`spikes/move-tree-spike/`).

---

## Verification Plan

- **Stage 3c Technical Spike (`spikes/move-tree-spike/`, Task 3 — Completed `2026-12-09`):**
  1. Deterministic test `concurrent_two_node_cycle_converges_acyclic` (Peer A moves `X` under `Y`, Peer B moves `Y` under `X` -> identical cycle-free `ProjectedView` and `CycleBroken` flag across replicas; also verifies local `InvalidMoveCycle` self-move guard).
  2. Deterministic test `concurrent_delete_parent_rescues_added_and_moved_children` (Peer A deletes `P` with pre-existing subtree `C_old` / `G_old` and `root_parent` while Peer B adds `C_new`, moves+edits `external_m` under `P`, and adds `c_root_new` under `root_parent` -> `P`/`C_old`/`G_old`/`root_parent` hidden as tombstones, `C_new`/`external_m` rescued to `Grandparent`, `c_root_new` rescued to root `None`, all flagged `ChildRescued`).
  3. Deterministic test `concurrent_delete_subtree_vs_move_preexisting_child_out` (verifies the documented boundary case where Peer A deletes `P` cascading to pre-existing `C_old` while Peer B concurrently moves `C_old` under surviving `Q` -> `C_old` stays tombstoned with `last_parent_id = Some(Q)`).
  4. Randomized `proptest` `three_replica_random_ops_converge_to_canonical_acyclic_tree` (`ProptestConfig::with_cases(256)` across 3 independent replicas executing random `add`, `delete`, `rename`, `edit`, `move`, `commit`, and `sync` -> asserts identical `heads()` and canonical `ProjectedView` across all 3 replicas, zero cycles, zero visible nodes under tombstoned parents, sorted `(order_key, NodeId)` sibling order, and `save`/`load` roundtrip equivalence).
  - **Exact Verification Commands & Observed Results (`rustc 1.98.1`, `automerge 0.12.0`, `proptest 1.12.0`, `uuid 1.29.3`):**
    - `cargo clippy --manifest-path spikes/move-tree-spike/Cargo.toml --all-targets -- -D warnings` -> exit `0` (zero warnings).
    - `cargo test --manifest-path spikes/move-tree-spike/Cargo.toml -- --nocapture` -> exit `0`, **`5 passed; 0 failed; 0 ignored`** in `tests/convergence_spike.rs` (including all `256` `proptest` cases; test binary runtime `101.42s`).
  - **API & Algorithm Nuances Discovered (`automerge 0.12.0`):**
    - *Genesis root map initialization:* Creating root `nodes` and `checkpoints` maps in a single initial genesis commit before syncing to peers avoids concurrent `put_object(ROOT, "nodes", ObjType::Map)` calls generating distinct conflicting `ObjId`s on offline peers (`empty_for_sync` peers bootstrap cleanly via `sync::State`).
    - *`&mut self` vs. `&self` on `AutoCommit`:* `AutoCommit::get_heads(&mut self)` and `sync(&mut self)` require `&mut self` (and `get_heads` closes any pending open transaction via `ensure_transaction_closed`), whereas `ReadDoc` methods (`get`, `get_at`, `keys`, `keys_at`, `text`, `text_at`, `get_change_by_hash`) and `Transactable::pending_ops(&self)` take `&self`. Accordingly, production `WeftDocument::project_tree(&self, at_heads)` stays strictly **`&self`** without calling `AutoCommit::get_heads(&mut self)`, reading live uncommitted state via `ReadDoc` + `pending_ops(&self)` alongside cached `last_committed_heads` so UI tree reads never silently flush debounced edits ([[Component-Design]] §2.5, [[Data-Model]] §2).
    - *Explicit `ChangeHash` validation before `ReadDoc::*_at`:* `ReadDoc::get_at` delegates to `ChangeGraph::heads_to_nodes`, which silently skips unknown `ChangeHash` entries via `filter_map` rather than returning an error. `project_tree` must validate every hash via `get_change_by_hash` (returning `InvalidHeads`) prior to reading snapshot state.
    - *Deprecated `Value::to_*` helpers:* `Value::to_str`, `to_bool`, `to_u64`, and `to_i64` are deprecated in `automerge 0.12.0`; use `as_str`, `as_bool`, `as_u64`, and `as_i64` for warning-free builds.
- **Stage 5–7 (`weft-eval`):** Expand to full production `WeftDocument` fixed-seed `proptest` suites and semantic diff `Rescued` / `CycleResolved` accuracy checks (`AC-038`).
