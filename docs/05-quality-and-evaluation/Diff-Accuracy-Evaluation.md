---
title: Diff Accuracy Evaluation Protocol
status: Proposed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-5
  - evaluation
  - semantic-diff
  - precision-recall-f1
  - accuracy
related:
  - "[[00-Home]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0013-Clashing-Edits]]"
  - "[[Risk-Register]]"
  - "[[Test-Strategy]]"
  - "[[Evaluation-Results]]"
---

# Diff Accuracy Evaluation Protocol

> **Status:** `Proposed` (Defines the authored ground-truth evaluation corpus, multi-label `(NodeId, FacetLabel)` precision/recall/F1 scoring oracle, auxiliary attribution checks, and explicit ambiguity taxonomy executed headlessly in `crates/weft-eval` during `WBS-6.3` (`M7b`); contains zero fabricated F1 scores.)

This protocol satisfies `OBJ-5`, `FR-027`, `FR-028`, `NFR-006`, and `AC-038` (`TEST-027`, `TEST-028`, `TEST-038`, `TEST-045`) in exact alignment with [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] §4 and [[Review-and-Semantic-Diff-Design]] §2.

---

## 1. Ground-Truth Scoring Pipeline

```mermaid
flowchart LR
  CORP["Authored Ground-Truth Corpus (Categories A-I with Expected Labels G)"] --> RUN["Replay Multi-Replica Scripted Edits and Sync in weft-eval"]
  RUN --> DIG["Run WeftDocument::compute_digest(last_seen, target, local_actors)"]
  DIG --> PRED["Extract Predicted Set P of (NodeId, FacetLabel) and Conflict Flags"]
  CORP --> CMP["Multi-Label Set Comparison (TP, FP, FN) and Payload Oracles"]
  PRED --> CMP
  CMP --> MET["Emit Per-Class P/R/F1, Micro-F1, Conflict-Flag F1, and Confusion Matrix"]
```

*Figure 1: Automated semantic diff accuracy pipeline comparing predicted `DiffDigest` facets against authored ground-truth expectations `G` inside `crates/weft-eval`.*

---

## 2. Authored Ground-Truth Corpus Design (`Categories A–I`)

The `diff_accuracy_runner` corpus spans nine deterministic scenario categories (`41` scenarios) covering isolated primitives, compound sequential edits, concurrent multi-author collisions, move cycles, delete-vs-child rescues, attribution/rationale metadata, (Stage 6d) document-level renames, (Stage 6e) formatting, and (`2026-12-23`) clashing edits:

| Category & Scenario IDs | Authored Operation Pattern | Ground-Truth Expectations (`G`, Conflict Flag & Aux Oracles) | Linked Reqs / ADRs |
|---|---|---|---|
| **A. Isolated Single Operations (`SC-A01`..`SC-A06`)** | Remote peer executes strictly one distinct operation per target node: (1) root/child `Add`, (2) leaf `Delete` & 3-node subtree cascade `Delete`, (3) `Rename`, (4) multi-line `Edit`, (5) cross-parent `Move` preserving `NodeId`, and (6) sibling `Reorder`. | Each target emits its exact single `FacetLabel` (`Add`, `Delete`, `Rename`, `Edit`, `Move`); reparented/reordered nodes **never** emit false `Delete + Add`; cascade children emit `Delete`; `is_compound_or_conflict == false`; `Move` asserts exact `old_path` and `new_path` title chains. | `FR-005`..`FR-010`, `FR-027`, `AC-027`, `ADR-0002` |
| **B. Multi-Step Sequential Edits (`SC-B01`..`SC-B04`)** | Within one unreviewed window `[H_seen..H_target]`, a remote peer commits multiple discrete auto-commits on the same node: (1) `Add` then `Rename`, (2) `Add` then `Edit` then `Move`, (3) `Rename` then `Edit` then `Move`, (4) `Add` then `Edit` then `Delete` (transiently created and tombstoned node). | All intermediate facets (`[Add, Rename]`, `[Add, Edit, Move]`, `[Rename, Edit, Move]`, `[Add, Edit, Delete]`) appear intact without dropping earlier operations; `is_compound_or_conflict == true` because `facets.len() > 1`. | `FR-027`, `FR-028`, `ADR-0007` §2 |
| **C. Concurrent Multi-Author & DAG Branch Edits (`SC-C01`..`SC-C05`)** | (1) Local edit + remote edit on `N_shared` alongside solo local-only edit on `N_solo` (`FR-025`); (2) Peer A `Move`s `N` while offline Peer B `Edit`s `N` (`Move + Edit`); (3) Concurrent `Rename` LWW tie where Peer A's pre-join title wins in `T_after` over Peer C's concurrent branch `H_C || H_A`; (4) Concurrent remote edit + revert to identical `body`; (5) Skewed timestamps (`C.timestamp < A.timestamp`). | `N_solo` excluded (`solo_local_nodes_excluded >= 1`); `N_shared` emits both local & remote contributors + `is_compound_or_conflict == true`; `Move + Edit` emits `{Move, Edit}` (never `Delete + Add`); LWW-overridden `N` still emits `Rename` + Peer C + `is_compound_or_conflict == true`. | `FR-025`, `FR-028`, `ADR-0007` §1 & §3 |
| **D. Concurrent Cyclic Moves (`SC-D01`..`SC-D02`)** | (1) 2-node offline cycle: Peer A moves `X` under `Y` while Peer B moves `Y` under `X`; (2) 3-node cycle (`X -> Y -> Z -> X`) across 3 peers. | Winning moves emit `Move`; deterministically broken node emits `{Move, CycleResolved}` (when moved by peer in Δ) and `is_compound_or_conflict == true`; `CycleResolved` payload names `broken_parent_id` and `reassigned_parent_id == None`. | `FR-022`, `AC-022`, `ADR-0003` |
| **E. Concurrent Delete vs. Child Rescue (`SC-E01`..`SC-E03`)** | (1) Peer A deletes `P` (with pre-existing `C_old`, `G_old`) while Peer B concurrently adds `C_new` under `P`; (2) Peer B concurrently moves external live `M` under `P`; (3) Peer B concurrently moves pre-existing `C_old` out under surviving `Q` (`ADR-0003` boundary). | `P`, `C_old`, `G_old` emit `Delete`; `C_new` emits `{Add, Rescued}` + `is_compound_or_conflict == true`; `M` emits `{Move, Rescued}` + `is_compound_or_conflict == true`; pre-existing `C_old` (`SC-E03`) emits `{Delete, Move}` + `is_compound_or_conflict == true` because $\Delta$ carries a `move_node` (`parent_id`) patch on `C_old` concurrent with `P`'s cascade tombstone, resolving `Move.new_parent = Some(Q)` and `Move.new_path` via `TombstoneRecord.last_parent_id` ([[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] §2, [[Review-and-Semantic-Diff-Design]] §2.1). | `FR-008`, `FR-023`, `AC-023`, `ADR-0003` |
| **F. Rationale & Actor Attribution Edge Cases (`SC-F01`..`SC-F04`)** | (1) Checkpoint spanning subset of nodes (`(start..end] ∩ Δ`); (2) Commits with no checkpoint; (3) Commits from unmapped `ActorId` (including opaque `Change::author()`); (4) Two distinct `ActorId`s sharing `"Sam"`. | Provided rationale attaches strictly to touched nodes (`RationaleStatus::Provided`); untouched nodes & non-checkpointed edits emit `RationaleStatus::NotProvided`; unmapped actor emits `"Unknown actor (<short-id>)"`; duplicate `"Sam"` entries both include `short_id`. | `FR-026`, `FR-028`, `NFR-007`, `ADR-0004`, `ADR-0006` |
| **G. Document-Level Renames (`SC-G01`..`SC-G04`, Stage 6d)** | (1) Remote peer renames the document once (after the reviewer's own earlier rename); (2) Peer C renames concurrently with Peer A's pre-join renames and Peer A's title wins LWW (`T_before == T_after`); (3) Remote peer renames and reverts within one window; (4) Remote peer renames the document and edits a section under one rationale checkpoint. | `(Document, Rename)` for every scenario plus `(N1, Edit)` in (4); document conflict flag `false` for (1) and (4), `true` for (2) and (3); aux oracles check old/new titles, contributor labels, `NotProvided`/`Provided` rationale on the document entry, that the reviewer's own rename is excluded, and that a title change adds no section entry. (2) is tagged ambiguity category 1 and (3) category 4. | `FR-033`, `FR-025`, `FR-026`, `FR-028`, `ADR-0009` |
| **H. Formatting Changes (`SC-H01`..`SC-H05`, Stage 6e)** | (1) Remote peer bolds a word in one rich section and types a new bold sentence in another; (2) a paragraph becomes a heading in one section and a list item is indented in another; (3) a text edit and a formatting change in one section in one window; (4) two remote peers format different words of one section concurrently; (5) remote peer formats a plain section for the first time. | `(N, Edit)` for every edited section and no other label; conflict flag `true` only for (4) (two contributors); aux oracles check `formatting_changed` (`true` for the bolded word, the heading, the indent, (3), (4) and (5); `false` for the new bold sentence), equal plain excerpts for formatting-only edits ((1) and (5)), contributor labels, and that both formats survive the merge in (4). | `FR-036`, `FR-035`, `FR-025`, `FR-027`, `FR-028`, `ADR-0010` §5 |
| **I. Clashing Edits (`SC-I01`..`SC-I08`, `2026-12-23`)** | Two peers change one section without hearing from each other and a third person reviews it: (1) one number changed two ways; (2) one word changed two ways; (3) the same misspelling corrected by both; (4) two different marks at one place; (5) a sentence one removes and the other extends; (6) a "not" beside another addition; (7) changes that fit together (different words, different letters of one word, a new sentence); (8) a clash that one peer settled before the review. | `(N, Edit)` and conflict flag `true` for every scenario, as for any section two people edited; aux oracles check the merged text, the kind, the words before and now and the versions of each clash, both contributor labels, that (7) raises none, and that (8) is not raised again and holds the chosen word. | `FR-053`, `FR-054`, `ADR-0013` |

---

## 3. Multi-Label Precision, Recall, and F1 Matching Rules (`ADR-0007`)

For each scenario $s$ in the corpus (evaluated over remote/conflicted nodes after `FR-025` solo-edit exclusion):

1. **Ground-Truth & Predicted Label Sets:**
   Let $\mathcal{L} = \{\text{Add}, \text{Delete}, \text{Rename}, \text{Edit}, \text{Move}, \text{Rescued}, \text{CycleResolved}\}$.
   - Scoring targets are sections and, since Stage 6d, the document itself: $T = \text{NodeId} \cup \{\text{Document}\}$.
   - Ground-truth set: $G_s \subseteq T \times \mathcal{L}$ (Categories A–F, H and I use node targets only; Category G adds $(\text{Document}, \text{Rename})$).
   - Predicted set from `DiffDigest`:
     $$P_s = \{ (e.\text{node\_id}, \text{tag}(f)) \mid e \in \text{digest.entries}, f \in e.\text{facets} \} \cup \{ (\text{Document}, \text{Rename}) \mid \text{digest.document\_rename} \neq \text{None} \}$$
2. **Exact-Match Set Counts (Summed Across Corpus for Micro-Averaging):**
   $$\text{TP} = \sum_s |P_s \cap G_s|, \quad \text{FP} = \sum_s |P_s \setminus G_s|, \quad \text{FN} = \sum_s |G_s \setminus P_s|$$
3. **Micro-Averaged Aggregate Precision, Recall, and F1 (Primary Metric):**
   $$\text{Micro-Precision} = \frac{\text{TP}}{\text{TP} + \text{FP}}, \quad \text{Micro-Recall} = \frac{\text{TP}}{\text{TP} + \text{FN}}, \quad \text{Micro-F1} = \frac{2 \cdot \text{Micro-Precision} \cdot \text{Micro-Recall}}{\text{Micro-Precision} + \text{Micro-Recall}}$$
   *(Edge case: if both numerator and denominator are `0` for a subset, score `1.0` when $P = G = \emptyset$ and `0.0` when one set is non-empty.)*
4. **Per-Class Breakdown & Auxiliary Oracles:**
   - Compute per-label `TP`, `FP`, `FN`, `Precision`, `Recall`, and `F1` independently for each of the 7 `SemanticFacet` classes in $\mathcal{L}$.
   - Compute **Conflict-Flag Binary Precision / Recall / F1** comparing predicted `e.is_compound_or_conflict` (and `document_rename.is_conflict` for the document target) against ground-truth conflict labels across all candidate targets in the corpus.
   - Verify auxiliary payload assertions (`Move` `old_path`/`new_path` strings, `Rename` `old_title`/`new_title`, `ContributorInfo` labels, `RationaleStatus`, the words, versions and kinds of Category I clashes, and zero leaked `N_solo` nodes) as hard boolean oracle pass counts alongside the F1 table.

---

## 4. Explicit Ambiguity Categorization (No Forced False Certainty)

To avoid hiding edge-case trade-offs behind a single aggregate score (`RISK-05`, `OBJ-7`), `diff_accuracy_runner` categorizes four inherent semantic ambiguities explicitly in both ground-truth construction and Stage 7 error analysis:

| Ambiguity Category | Underlying Mechanism | Canonical Weft Rule ([[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]) | Reporting Discipline in Stage 7 |
|---|---|---|---|
| **1. LWW-Overridden Concurrent Write** | Peer C sets `N.title = "Alt"` concurrently with Peer A's `"Spec"`, and Peer A's value wins Automerge LWW (`T_before == T_after`). | Inspecting DAG commits in $\Delta$ detects Peer C's write, emits `Rename` + Peer C contributor + `is_compound_or_conflict = true` (`ADR-0007` §1.3). | Never penalize surfacing LWW-overridden peer attempts as false positives; score explicitly in `SC-C03`. |
| **2. Automatic Rescue / Cycle Displacement vs. Explicit Move** | A child `C` has unchanged `raw_parent_id` and `order_key`, yet its projected `parent_id` shifts solely because its parent was tombstoned (`Rescued`) or a cycle broke (`CycleResolved`). | Emit `Rescued` / `CycleResolved` rather than fabricating a spurious `Move` unless an explicit user `move`/`reorder` occurred in $\Delta$. | Track any confusion between `Move` and `Rescued`/`CycleResolved` separately in per-class confusion counts. |
| **3. Cascade Tombstone vs. Concurrent Rescue (`AC-008` vs. `AC-023`)** | Deleting `P` cascades `deleted = true` to pre-existing `C_old`, `G_old`, whereas unseen concurrent `C_new` stays live and is rescued. | Ground truth marks `P`, `C_old`, `G_old` as `Delete` and `C_new` as `{Add, Rescued}`; concurrent move-out of pre-existing `C_old` (`SC-E03`) marks `{Delete, Move}` + `is_compound_or_conflict = true` via the $\Delta$ `move_node` / `reorder_node` patch rule on tombstoned nodes (resolving `Move.new_path` via `TombstoneRecord.last_parent_id` per [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] §2 and [[Review-and-Semantic-Diff-Design]] §2.1). | Document this pre-existing vs. concurrent distinction explicitly alongside `SC-E03` accuracy. |
| **4. Intra-Window Edit-and-Revert Cancellation** | Remote peer modifies text or title and reverts it back to the original string in a later commit before sync. | Because remote commits touched the node in $\Delta$, `compute_digest` reports the touched facet (`Edit`/`Rename`) with `is_compound_or_conflict = true` rather than hiding remote churn. | Report churn-preserved vs. net-state semantics explicitly without forcing artificial consensus. |

All measured counts (`TP`, `FP`, `FN`, per-class P/R/F1, micro-F1, and conflict-flagging accuracy) remain `Pending Stage 7 Execution` in [[Evaluation-Results]].
