---
title: "ADR-0007: Hybrid Semantic Diff, Multi-Peer DAG Rules, and Compound Conflict Scoring"
status: Proposed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - semantic-diff
  - evaluation
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Related-Systems-Review]]"
  - "[[Source-Register]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Component-Design]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
---

# ADR-0007: Hybrid Semantic Diff, Multi-Peer DAG Rules, and Compound Conflict Scoring

## Status

`Proposed` — Resolves `OQ-08` ([[Open-Questions-and-Assumptions]]); specifies the canonical semantic diff algorithm (`WeftDocument::compute_digest`), multi-peer DAG boundary behavior, and `weft-eval` multi-label scoring protocol for Stage 3d ([[Review-and-Semantic-Diff-Design]]) and Stage 5 ([[Diff-Accuracy-Evaluation]]).

---

## Context & Open Question

Weft's central research thesis is that CRDT convergence alone is not reviewability ([[2026-12-09-weft-design]] §1.2, `[SRC-13]`). Between a user's local `last_seen_heads` and a snapshot-locked `target_heads`, collaborators may execute overlapping structural and textual edits (`add`, `delete`, `rename`, `edit`, `move`), cyclic moves (`FR-022`), delete-vs-child rescues (`FR-023`), or multi-author concurrent overwrites on the same `NodeId`. **Open Question `OQ-08`** asks:

> *When multiple structural/content operations hit the same `NodeId` across `[last_seen_heads..target_heads]` (e.g., `add` + immediate `rename`, or `move` + `rename` + `edit` across multiple authors), what canonical classification and scoring rules ensure unambiguous digest presentation and ground-truth precision/recall/F1 evaluation (`OBJ-5`)?*

In addition, multi-peer asynchronous sync introduces a critical DAG edge case: when a peer joins from Peer A initializing `last_seen_heads = H_A` (`FR-024`, `UC-019`) and later syncs with an offline third Peer C whose commits branched from an earlier common ancestor `H_0` concurrently with `H_A`, the diff engine must attribute Peer C's diverged commits accurately without relying on linear history or wall-clock timestamps.

---

## Decision Drivers

- **Zero Move-vs-Delete+Add Misclassification (`FR-027`, `NFR-006`, `[SRC-10]`, `[SRC-25]`):** Because every node holds an immutable `NodeId`, reparented or reordered nodes—even when concurrently renamed and heavily edited—must never degrade into false `Delete + Add`.
- **Snapshot-Locked Multi-Peer DAG Accuracy (`FR-024`, `FR-030`, `UC-032`):** Digest entries must cover strictly the causal change interval $\Delta(H_{\text{seen}}, H_{\text{target}}) = \text{Ancestors}(H_{\text{target}}) \setminus \text{Ancestors}(H_{\text{seen}})$, remaining immune to commits arriving concurrently past `target_heads` and handling concurrent third-peer forks (`H_C || H_A`) accurately.
- **No Dropped Secondary Operations or Hidden Multi-Author Collisions (`FR-025`, `FR-028`, `UC-029`, `AC-025`, `AC-028`):** Compound edits must retain every semantic facet, surface every contributing actor (even when local LWW values prevailed over a concurrent remote write), and set `is_compound_or_conflict = true`.
- **Unambiguous Evaluation Metric (`NFR-006`, `AC-038`):** `weft-eval` requires a mathematically specified multi-label scoring protocol covering single operations, compound sequences, and conflict-flagging accuracy.

---

## Alternatives Considered

### Option A: Pure Low-Level Automerge `diff(&before, &after)` Patch Stream
- **Description:** Call `doc.diff(last_seen_heads, target_heads)` (`[SRC-17]`) and translate raw map-key `Patch` events directly into `DiffEntry` records.
- **Trade-offs:** Fast incremental patch enumeration, *but* operates on raw CRDT map keys without resolving tree-wide `old_path`/`new_path` breadcrumbs, cycle breaking (`CycleResolved`), or deleted-parent rescue (`Rescued`), and hides `ActorId` / `CheckpointRecord` provenance unless augmented by `get_changes`.

### Option B: Pure End-State Tree Snapshot Comparison (`T_before` vs. `T_after`)
- **Description:** Project `T_before = project_tree(last_seen_heads)` and `T_after = project_tree(target_heads)` and classify solely from `T_before` vs. `T_after` field differences per `NodeId`.
- **Trade-offs:** Clean structural classification for net changes, *but* cannot detect *who* performed edits (`FR-028`), cannot exclude solo self-authored edits (`FR-025`), misses intermediate compound facets (such as `Add` followed by `Rename` in separate commits, or a concurrent remote write overridden by local LWW), and cannot bind rationale `checkpoints` ([[ADR-0004-Rationale-Batch-Metadata-Schema]]).

### Option C: Hybrid Snapshot Tree Projection + Causal DAG Delta Traversal (Chosen)
- **Description:** Combine `T_before = project_tree(Some(last_seen_heads))` and `T_after = project_tree(Some(target_heads))` with exact causal change inspection over $\Delta(H_{\text{seen}}, H_{\text{target}}) = \text{Ancestors}(H_{\text{target}}) \setminus \text{Ancestors}(H_{\text{seen}})$, extracting per-node facets, all touching `ActorId`s, LWW conflicts, and overlapping rationale checkpoints.
- **Trade-offs:** Requires computing two tree projections plus scanning the bounded causal delta $\Delta$ (which scales smoothly up to the 2,000-node / 10,000-change evaluation envelope in `NFR-005`), *but* preserves 100% `NodeId` identity accuracy, handles multi-peer concurrent DAG branches cleanly, and catches multi-author conflicts even when Automerge scalar LWW hides the losing write in `T_after`.

---

## Decision

### 1. Multi-Peer DAG Boundary & Snapshot Locking Rules

Given `last_seen_heads` ($H_{\text{seen}}$) and `target_heads` ($H_{\text{target}}$):

1. **Head Validation:** Verify every hash in $H_{\text{seen}}$ and $H_{\text{target}}$ exists in `doc`; otherwise return `Err(WeftError::InvalidHeads { .. })` ([[Component-Design]] §2.3).
2. **Exact Causal Delta $\Delta(H_{\text{seen}}, H_{\text{target}})$:**
   - Obtain changes in the causal window strictly between $H_{\text{seen}}$ and $H_{\text{target}}$:
     $$\Delta(H_{\text{seen}}, H_{\text{target}}) = \{ c \in \text{Ancestors}(H_{\text{target}}) \mid c \notin \text{Ancestors}(H_{\text{seen}}) \}$$
   - Implementation detail (`automerge 0.12.0`, `[SRC-17]`): Forking a lightweight read-only snapshot at `target_heads` (`doc.fork_at(target_heads)`)—or filtering `doc.get_changes(last_seen_heads)` to the causal ancestor closure of `target_heads`—ensures that if background sync delivers newer commits `H_latest` while the user is reviewing `target_heads`, those newer commits **never** leak into $\Delta$ (`FR-030`, `UC-032`).
3. **Joining Peer + Third Offline Peer Edge Case (`H_A || H_C`):**
   - Suppose Peer B pulls from Peer A at $H_A$ and initializes $H_{\text{seen}} = H_A$ (`FR-024`, `UC-019`).
   - Offline Peer C previously diverged from common ancestor $H_0$ and created commits $C_1, C_2$ reaching $H_C$ (concurrent with $H_A$, regardless of whether Peer C's wall-clock or Lamport timestamps are numerically older or newer than $H_A$).
   - When Peer B later syncs with Peer C reaching $H_{\text{target}} = H_{AC}$:
     - $C_1, C_2 \in \text{Ancestors}(H_{AC})$ and $C_1, C_2 \notin \text{Ancestors}(H_A)$, so $\Delta(H_A, H_{AC}) = \{C_1, C_2\}$ captures **every** commit from Peer C and **zero** pre-join commits from Peer A.
     - `T_before = project_tree(Some(&H_A))` reflects what Peer B actually saw at join; `T_after = project_tree(Some(&H_{AC}))` reflects the merged convergence of $H_A$ and $H_C$.
     - **Concurrent LWW-Overridden Write Protection:** If Peer C concurrently modified a scalar attribute (e.g., `N5.title = "V_C"`) while Peer A's pre-join commit (`N5.title = "V_A"`) still wins Automerge's scalar LWW tie-break in `T_after`, `T_before` and `T_after` show the same `"V_A"`, **yet** inspecting patches/operations across $\Delta(H_A, H_{AC})$ reveals Peer C touched `N5`. `compute_digest` retains `N5` in `DiffDigest.entries` with Peer C attributed and `is_compound_or_conflict = true` (`FR-025`, `FR-028`) so Peer C's concurrent edit is never silently swallowed!

### 2. Per-`NodeId` Semantic Facet Classification Rules (`SemanticFacet`)

Candidate nodes are the union of: (a) all `NodeId`s touched by operations in $\Delta(H_{\text{seen}}, H_{\text{target}})$ (excluding pure `checkpoints`/`actors` metadata commits), and (b) all `NodeId`s whose `ProjectedNode` parent, order, title, body, tombstone status, or `ProjectionAnomaly` differs between `T_before` and `T_after`.

For each candidate `node_id` (let `B` be state at $H_{\text{seen}}$ and `A` be state at $H_{\text{target}}$):

| Facet ([[Component-Design]] §2.2) | Exact Trigger Rule | Payload & Notes |
|---|---|---|
| **`Add`** | `node_id` absent from raw `nodes` at $H_{\text{seen}}$ and present in `nodes` at $H_{\text{target}}$ (including if also subsequently tombstoned inside $\Delta$). | Marks newly created node (`T_after` live or tombstoned). |
| **`Delete`** | `node_id` existed with `deleted == false` at $H_{\text{seen}}$ (or was created with `deleted == false` inside $\Delta$) and has `deleted == true` at $H_{\text{target}}$. | Preserves `is_tombstoned = true`, pre-deletion `title`, `body`, and prior path for `FR-029` inspection. |
| **`Rename { old_title, new_title }`** | Either (i) `node_id` existed at $H_{\text{seen}}$ with `B.title != A.title`, OR (ii) `node_id` was `Add`ed in $\Delta$ with initial title $T_0$ and a *subsequent* commit in $\Delta$ modified `title` to $T_1 \ne T_0$. | Preserves initial vs. final title across compound `add + rename` (`OQ-08`). |
| **`Edit { before_excerpt, after_excerpt }`** | Either (i) `node_id` existed at $H_{\text{seen}}$ with `\n`-normalized `B.body != A.body`, OR (ii) `node_id` was `Add`ed in $\Delta$ and a *subsequent* commit in $\Delta$ mutated `body`. | Line endings normalized (`\n`, [[Architecture-Overview]] §4.3); generates bounded plain-text diff excerpts around changed spans. |
| **`Move { old_path, new_path, old_parent, new_parent }`** | Either (i) `node_id` was live in `T_before` and is live in `T_after`, AND (`B.parent_id != A.parent_id` OR `B.order_key != A.order_key`)—excluding pure automatic rescue/cycle changes already explained solely by `Rescued` / `CycleResolved` when the node's `raw_parent_id` and `order_key` did not change, unless a user `move`/`reorder` occurred in $\Delta$; OR (ii) `node_id` was live at $H_{\text{seen}}$ (or created live in $\Delta$) and received a `move_node` / `reorder_node` (`parent_id` or `order_key`) patch in $\Delta$ before or concurrently with tombstoning in `T_after` (`SC-E03` concurrent delete-subtree vs. move-out boundary). | `old_path` uses ancestor `title`s resolved in `T_before`; `new_path` uses ancestor `title`s resolved in `T_after` (for tombstoned nodes in case (ii), `new_parent = TombstoneRecord.last_parent_id` and `new_path` resolves upward from `last_parent_id` through `T_after`, `UC-027` `7a`). |
| **`Rescued { deleted_parent_id, rescued_parent_id }`** | `T_after.anomalies` contains `ProjectionAnomaly::ChildRescued` for `node_id` (and was not already in the identical `ChildRescued` state in `T_before`). | Flags `FR-023` delete-vs-child rescue transparently. |
| **`CycleResolved { broken_parent_id, reassigned_parent_id }`** | `T_after.anomalies` contains `ProjectionAnomaly::CycleBroken` for `node_id` (and was not already identical in `T_before`). | Flags `FR-022` deterministic move-cycle resolution. |

- **Concurrent Overwrite with Zero Net State Change:** If a remote commit in $\Delta$ wrote to `node_id`'s `title`, `body`, `parent_id`, or `order_key` and LWW/concurrent edits resulted in `B == A` (or `H_A` beat `H_C`), emit the corresponding touched facet (`Rename` / `Edit` / `Move`) annotated with the remote contributor and `is_compound_or_conflict = true` so concurrent conflicts are never dropped.

### 3. Solo Self-Edit Exclusion & Compound/Conflict Flagging (`FR-025`, `FR-028`)

- **Contributor Collection:** For each candidate `node_id`, gather every `ActorId` whose commit in $\Delta(H_{\text{seen}}, H_{\text{target}})$ mutated `node_id`. For `Rescued` or `CycleResolved` entries, also include the `ActorId`(s) in $\Delta$ whose `delete` on `deleted_parent_id` or cyclic `move` on the cycle peer triggered the structural anomaly.
- **Exclusion Rule (`FR-025`, `AC-025`):** Exclude `node_id` from `DiffDigest.entries` and increment `solo_local_nodes_excluded` **if and only if**:
  1. Every collected `ActorId` for `node_id` is in `local_actor_ids`, AND
  2. Zero remote commits in $\Delta$ touched `node_id`, AND
  3. Zero remote-triggered `Rescued` / `CycleResolved` anomalies affect `node_id`.
- **Compound / Conflict Flag (`is_compound_or_conflict`):** Set to `true` whenever ANY of the following hold:
  1. `facets.len() > 1` (compound operation such as `Move + Edit`, `Move + Rename`, `Add + Rename`, `Edit + Delete`);
  2. `contributors.len() > 1` (multiple authors—including local + remote—touched `node_id`);
  3. `facets` contains `Rescued` or `CycleResolved`;
  4. Automerge records a concurrent multi-value conflict on scalar properties of `node_id` across $\Delta$.

### 4. Multi-Label Precision / Recall / F1 Scoring Protocol (`weft-eval`, `NFR-006`, `AC-038`)

For automated ground-truth evaluation in `weft-eval`:

- **Prediction Unit:** Each scripted scenario produces a ground-truth set of `(NodeId, FacetLabel)` pairs $G$ (over remote/conflicted nodes after `FR-025` filtering), where `FacetLabel ∈ {Add, Delete, Rename, Edit, Move, Rescued, CycleResolved}`. `compute_digest` emits predicted set $P = \{ (e.\text{node\_id}, \text{tag}(f)) \mid e \in \text{entries}, f \in e.\text{facets} \}$. (Note: For cascade subtree deletions `AC-008`, scripted ground-truth labels align with `ADR-0003` so both the target root `P` and cascaded tombstones `C, G` carry expected `Delete` labels, avoiding label mismatch.)
- **Multi-Label Micro-Averaged Metrics (Primary Aggregate Score):**
  $$\text{TP} = |P \cap G|, \quad \text{FP} = |P \setminus G|, \quad \text{FN} = |G \setminus P|$$
  $$\text{Micro-Precision} = \frac{\text{TP}}{\text{TP} + \text{FP}}, \quad \text{Micro-Recall} = \frac{\text{TP}}{\text{TP} + \text{FN}}, \quad \text{Micro-F1} = \frac{2 \cdot \text{Micro-Precision} \cdot \text{Micro-Recall}}{\text{Micro-Precision} + \text{Micro-Recall}}$$
  (With `0/0` edge cases defined explicitly as `1.0` when both $P = \emptyset$ and $G = \emptyset$, and `0.0` otherwise.)
- **Per-Class & Conflict-Flag Breakdown:** `weft-eval` additionally reports per-class `(Precision, Recall, F1, TP, FP, FN)` for each of the 7 `FacetLabel` classes, plus binary conflict-detection accuracy/F1 comparing predicted `is_compound_or_conflict` against ground-truth compound/multi-author/anomaly node flags (`AC-038`).

---

## Consequences

- **Positive:**
  - Eliminates false `Delete + Add` labels on moved/renamed/edited nodes (`FR-027`, `NFR-006`).
  - Handles multi-peer concurrent DAG branches (`H_A || H_C`) and mid-review snapshot locking (`FR-030`) cleanly without relying on wall clocks.
  - Provides an exact, reproducible multi-label micro-F1 oracle for `weft-eval` (`AC-038`).
- **Negative / Costs:**
  - Computing `T_before`, `T_after`, and inspecting commits in $\Delta$ performs more work per digest than reading raw `AutoCommit::diff` alone; latency must be profiled empirically across the 3×3 matrix (`NFR-005`).
- **Risks & Mitigations:**
  - *Cross-commit compound detection (`add` + `rename` inside one unreviewed interval):* Scanning commit-level `diff_incremental` / per-commit patches over $\Delta$ cleanly catches intra-window `Add + Rename` and LWW-overridden concurrent writes, verified directly in `weft-eval` unit and accuracy tests.

---

## Verification Plan

- **Unit & Regression Tests (`weft-core` / Stage 6):**
  1. Single-op & compound classification (`add`, `delete`, `rename`, `edit`, `move`, `move+edit`, `move+rename`, `add+rename`) (`AC-027`, `AC-028`).
  2. Multi-peer DAG test: Peer A commits $H_A$, Peer C diverges concurrently from $H_0$ to $H_C$, Peer B joins at $H_A$ (`last_seen = H_A`), syncs with Peer C, and verifies Peer C's changes (including LWW-overridden conflicts) appear cleanly while $H_A$ commits stay filtered (`AC-024`, `AC-025`).
  3. Snapshot-locked `"Mark reviewed"` regression (`H0 -> H1`, mid-review arrival `H2`, verifying `[H1..H2]` stays unreviewed) (`AC-030`).
- **Ground-Truth Accuracy Harness (`weft-eval` / Stage 5–7):** Score labeled corpus via micro-averaged precision/recall/F1, per-class breakdown, and `is_compound_or_conflict` accuracy (`AC-032`, `AC-038`).

## Amendment (`2026-12-21`, Stage 6e)

Formatting changes in section bodies are reported as part of `edit`; no facet or label is added (`FR-036`, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §5). `SemanticFacet::Edit` carries `formatting_changed: bool` (`#[serde(default)]`). It is true when a character present at both ends of the window, the same Automerge text element, is shown with other marks or in another block type, level or nesting. A body whose text is unchanged but whose formatting changed gives an `edit` with equal excerpts and no conflict flag; a body touched in $\Delta$ with neither text nor formatting changed is still churn (ambiguity category 4). Operations on block marker objects and their `parents` / `attrs` are traced to the owning node like operations on the body itself, so attribution, `FR-025` exclusion and compound counting are unchanged. The corpus gains Category H (`SC-H01`..`SC-H05`), scored on the same labels with a `formatting_changed` auxiliary oracle ([[Diff-Accuracy-Evaluation]] §2).
