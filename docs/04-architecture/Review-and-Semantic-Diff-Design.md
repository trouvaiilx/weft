---
title: Review and Semantic Diff Design
status: Proposed
created: 2026-12-09
updated: 2026-12-23
tags:
  - weft
  - stage-3
  - architecture
  - semantic-diff
  - review-layer
  - automerge
related:
  - "[[00-Home]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0013-Clashing-Edits]]"
---

# Review and Semantic Diff Design

> **Status:** `Proposed` (Specifies Weft's post-merge catch-up review state machine, hybrid snapshot-plus-DAG semantic diff engine, checkpoint rationale binding, multi-peer DAG edge cases, and snapshot-locked `"Mark reviewed"` contract per [[ADR-0004-Rationale-Batch-Metadata-Schema]], [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]], and [[Component-Design]].)

Weft's review layer bridges raw Automerge CRDT convergence and human change awareness (*what* changed, *where*, *who* changed it, and *why* when supplied; `[SRC-13]`, `FR-024`..`FR-031`). Rather than blocking merge with pre-commit staging queues ([[Scope-and-Boundaries]] §2), Weft merges incoming changes immediately and anchors personal catch-up digests to each user's private external `last_seen_heads` frontier.

---

## 1. Review State Lifecycle & Snapshot-Locked `"Mark reviewed"`

### 1.1 Review State Machine (`Synced` / `Unreviewed` / `Reviewed`)

```mermaid
stateDiagram-v2
  [*] --> Synced : create_document / first-join pull / import_weft (last_seen = current_heads)
  Synced --> Synced : Solo local edits only (all actors in local_actor_ids, FR-025)
  Synced --> Unreviewed : Remote sync adds remote commits or multi-author collision
  Reviewed --> Reviewed : Solo local edits only (FR-025)
  Reviewed --> Unreviewed : Remote sync adds remote commits or multi-author collision
  Unreviewed --> Unreviewed : Open digest pinned to target_heads = H1 (H2 arrives mid-review)
  Unreviewed --> Reviewed : mark_reviewed(doc_id, H1) when H1 == current_heads (or no remote ops in H1..H2)
  Unreviewed --> Unreviewed : mark_reviewed(doc_id, H1) when H2 arrived mid-review (now reviewing H1..H2)
```

*Figure 1: Per-`(DocumentId, LocalUserId)` review lifecycle separating `Synced`, `Unreviewed`, and `Reviewed` states while guaranteeing mid-review arrivals (`H2`) never slip past snapshot-locked `"Mark reviewed"` (`FR-024`, `FR-025`, `FR-030`).*

### 1.2 Snapshot-Locked Review Sequence (`FR-030`, `UC-031`, `UC-032`)

```mermaid
sequenceDiagram
  autonumber
  actor User as ACT-1 (Reviewer)
  participant UI as ReviewDigestPanel (StudyMode::Review)
  participant SVC as WeftService
  participant DOC as WeftDocument (AutoCommit)
  participant STORE as LocalStore (last_seen.json)

  User->>UI: Open document / Refresh review digest
  UI->>SVC: compute_digest(doc_id, None)
  SVC->>STORE: load_last_seen(doc_id, local_user_id) -> H0
  SVC->>DOC: heads() -> target_heads = H1 (Frozen)
  SVC->>DOC: compute_digest(H0, H1, local_actor_ids)
  DOC-->>SVC: DiffDigest (from_heads H0, target_heads H1, entries)
  SVC-->>UI: Render DiffDigest pinned to H1

  par Concurrent / Mid-Review Sync Arrives (UC-032)
    SVC->>DOC: receive_sync_message -> current_heads becomes H2
    SVC->>STORE: save_doc_bytes + save_sync_state (last_seen stays H0)
  end

  User->>UI: Click Mark reviewed on open digest
  UI->>SVC: mark_reviewed(doc_id, target_heads = H1)
  SVC->>DOC: validate_heads(H1) via get_change_by_hash
  SVC->>STORE: save_last_seen(doc_id, local_user_id, H1)
  Note over STORE: last_seen advances strictly to H1, never H2

  UI->>SVC: compute_digest(doc_id, None)
  SVC->>DOC: compute_digest(H1, H2, local_actor_ids)
  DOC-->>UI: DiffDigest showing strictly (H1..H2] as Unreviewed
```

*Figure 2: Snapshot-locked review acknowledgement flow enforcing `AC-030`: even when newer commits (`H2`) synchronize during review, `"Mark reviewed"` commits `last_seen_heads = H1`, keeping `(H1..H2]` unreviewed.*

---

## 2. Hybrid Semantic Diff Algorithm (`WeftDocument::compute_digest`)

`WeftDocument::compute_digest(&mut self, last_seen_heads, target_heads, local_actor_ids)` ([[Component-Design]] §2.5, [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]) combines **snapshot tree projection** with **causal DAG change inspection** (taking `&mut self` because `AutoCommit::get_changes(&mut self)` and `fork_at(&mut self)` require `&mut AutoCommit` per [[Data-Model]] §2, while `project_tree(&self, ...)` stays strictly `&self`):

### 2.1 Semantic Facets & Conflict Flag Mapping

`weft-core` represents per-node change semantics using the seven `SemanticFacet` variants plus the `is_compound_or_conflict` boolean on `DiffEntry` ([[Component-Design]] §2.2):

| `DiffEntry` Indicator | Exact Trigger Rule (`B = state at H_seen`, `A = state at H_target`) | Payload / User Surface |
|---|---|---|
| `SemanticFacet::Add` | `node_id` absent from `nodes` at $H_{\text{seen}}$ and present in `nodes` at $H_{\text{target}}$ (including if also subsequently deleted within $\Delta$). | `Add` badge; navigates to node (or tombstone context if subsequently deleted). |
| `SemanticFacet::Delete` | `node_id` live (`deleted == false`) at $H_{\text{seen}}$ (or created live inside $\Delta$) and `deleted == true` at $H_{\text{target}}$. | `Delete` badge; `is_tombstoned = true`, preserving `title`, `body`, and prior path (`FR-029`). |
| `SemanticFacet::Rename` | (i) `node_id` existed at $H_{\text{seen}}$ with `B.title != A.title`, OR (ii) `node_id` was `Add`ed in $\Delta$ with initial title $T_0$ and a later commit in $\Delta$ changed `title` to $T_1 \ne T_0$, OR (iii) remote commit in $\Delta$ wrote `title` even if LWW tied/lost (`is_compound_or_conflict = true`). | `{ old_title, new_title }` (`FR-007`, `FR-027`). |
| `SemanticFacet::Edit` | (i) `node_id` existed at $H_{\text{seen}}$ with `\n`-normalized `B.body != A.body`, OR (ii) `node_id` was `Add`ed in $\Delta$ and a later commit in $\Delta$ edited `body`, OR (iii) remote commit in $\Delta$ spliced `body` with zero net difference, OR (iv, Stage 6e) the text is unchanged but its formatting changed (§2.5). | `{ before_excerpt, after_excerpt, formatting_changed }`: bounded plain-text diff excerpt (`FR-027`) and whether formatting changed (`FR-036`, shown as "Formatting changed"). |
| `SemanticFacet::Move` | (i) `node_id` live in both `T_before` and `T_after` AND (`B.parent_id != A.parent_id` OR `B.order_key != A.order_key`) due to user `move_node` / `reorder_node` (excluding pure automatic rescue/cycle shifts when `raw_parent_id` and `order_key` were unchanged unless `move`/`reorder` occurred in $\Delta$), OR (ii) `node_id` was live at $H_{\text{seen}}$ (or added live in $\Delta$) and received a `move_node` / `reorder_node` (`parent_id` or `order_key`) patch in $\Delta$ before or concurrently with tombstoning in `T_after` (such as `SC-E03` concurrent delete-subtree vs. move of pre-existing `C_old`), OR (iii) remote commit wrote `parent_id`/`order_key` overridden by LWW. | `{ old_path, new_path, old_parent, new_parent }` resolved from ancestor `title` chains in `T_before` and `T_after`; for tombstoned nodes in case (ii), `new_parent = TombstoneRecord.last_parent_id` and `new_path` resolves upward from `last_parent_id` through `T_after` (`UC-027`, [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]). |
| `SemanticFacet::Rescued` | `T_after.anomalies` contains `ChildRescued` for `node_id` (not identically present in `T_before.anomalies`). | `{ deleted_parent_id, rescued_parent_id }` (`FR-023`, `AC-023`). |
| `SemanticFacet::CycleResolved` | `T_after.anomalies` contains `CycleBroken` for `node_id` (not identically present in `T_before.anomalies`). | `{ broken_parent_id, reassigned_parent_id }` (`FR-022`, `AC-022`). |
| `is_compound_or_conflict: bool` (`CompoundConflict`) | `true` iff `facets.len() > 1`, OR `contributors.len() > 1`, OR `facets` contains `Rescued` / `CycleResolved`, OR Automerge holds conflicting multi-values / LWW-overridden concurrent writes on `node_id` inside $\Delta$. | Highlights multi-operation / multi-author nodes without flattening (`FR-028`, `AC-028`). |
| `clashes: Vec<TextClash>` | Words in the body that several people changed without having seen each other's change, and nobody has settled (§2.7). Empty for most entries. | `Needs a choice` in place of `Conflict`; each version with who wrote it and a button that keeps it (`FR-053`, `FR-054`). |

### 2.2 Detailed `compute_digest` Algorithm Pseudocode

```text
function compute_digest(
  doc: &mut AutoCommit,
  last_seen_heads: &[ChangeHash],
  target_heads: &[ChangeHash],
  local_actor_ids: &[ActorId]
) -> Result<DiffDigest, WeftError>:
  validate_heads(doc, last_seen_heads)?
  validate_heads(doc, target_heads)?

  if same_head_set(last_seen_heads, target_heads):
    return Ok(DiffDigest::empty(doc_id, last_seen_heads, target_heads))

  // 1. Project canonical trees at both endpoints (`ADR-0003`; strictly `&self` ReadDoc snapshot reads)
  T_before = project_tree(doc, Some(last_seen_heads))?
  T_after  = project_tree(doc, Some(target_heads))?

  // 2. Compute exact causal delta Delta = Ancestors(target_heads) \ Ancestors(last_seen_heads)
  //    using `doc.get_changes(last_seen_heads)` intersected with `doc.fork_at(target_heads)` (`&mut AutoCommit`)
  delta_changes = changes_between(doc, last_seen_heads, target_heads)?

  // 3. Inspect per-change Automerge patches over `delta_changes` (ordered causally)
  //    Build per-node operation trace: touched_fields, touching_actors, intra-window initial vs later edits
  per_node_trace: BTreeMap<NodeId, NodeDeltaTrace> = inspect_delta_patches(doc, delta_changes)?

  // 4. Materialize owned CheckpointRecord vector at target_heads (`&AutoCommit` ReadDoc borrow ends before loop),
  //    then intersect each `(start_heads..end_heads]` with `delta_changes` (`&mut AutoCommit`)
  eligible_checkpoints = []
  checkpoints_at_target: Vec<CheckpointRecord> = get_checkpoints(doc, Some(target_heads))?
  for cp in checkpoints_at_target:
    if validate_heads(doc, cp.start_heads).is_ok() && validate_heads(doc, cp.end_heads).is_ok():
      cp_span = changes_between(doc, cp.start_heads, cp.end_heads)?   // `(start_heads..end_heads]`
      intersection = cp_span intersect delta_changes                   // `(start_heads..end_heads] ∩ Δ`
      if !intersection.is_empty():
        eligible_checkpoints.push((cp, intersection))

  // 5. Build actor directory lookup at `target_heads` (`Identity-and-Attribution`)
  actor_resolver = ActorResolver::from_doc(doc, Some(target_heads))?

  // 6. Candidate nodes: union of nodes touched in `nodes` within Δ and nodes differing between T_before / T_after
  candidates = union(per_node_trace.keys(), structural_or_anomaly_diffs(T_before, T_after))
  local_set = set(local_actor_ids)
  entries = []
  solo_local_nodes_excluded = 0

  for node_id in candidates (sorted NodeId order):
    trace = per_node_trace.get(node_id)
    // Collect all actors touching `node_id` + actors responsible for parent delete / cycle peer move
    actors = collect_contributors(node_id, trace, T_before, T_after, delta_changes)

    // Solo Self-Edit Exclusion (`FR-025`)
    has_remote_actor = actors.any(|a| !local_set.contains(a))
    has_remote_anomaly = trace_or_anomaly_involves_remote(node_id, T_before, T_after, actors, local_set)
    if !has_remote_actor && !has_remote_anomaly:
      solo_local_nodes_excluded += 1
      continue

    facets = classify_facets(node_id, T_before, T_after, trace)
    if facets.is_empty():
      continue

    contributors = actor_resolver.resolve_many(actors, latest_timestamps_per_actor)
    rationales = match_checkpoints(node_id, eligible_checkpoints, actor_resolver)
    if rationales.is_empty():
      rationales = [RationaleStatus::NotProvided]

    is_compound_or_conflict = facets.len() > 1
      || contributors.len() > 1
      || facets.contains(Rescued | CycleResolved)
      || trace.has_lww_override_or_multivalue_conflict()

    is_tombstoned = T_after.tombstones.contains_key(node_id)
    display_title = if is_tombstoned { T_after.tombstones[node_id].title } else { T_after.nodes[node_id].title }
    // Live nodes resolve ancestor titles upward in `T_after`.
    // Tombstoned nodes (`is_tombstoned == true`) resolve prior ancestor path via `TombstoneRecord.last_parent_id`
    // walking upward through `T_after` (falling back to `T_before` ancestor titles when a parent was also tombstoned).
    current_path = resolve_entry_path(node_id, is_tombstoned, T_before, T_after)

    entries.push(DiffEntry {
      node_id, display_title, is_tombstoned, current_path,
      facets, contributors, is_compound_or_conflict, rationales
    })

  return Ok(DiffDigest { doc_id, from_heads, target_heads, solo_local_nodes_excluded, entries })
```

### 2.3 Checkpoint Span Intersection `(start_heads..end_heads] ∩ Δ` (`FR-026`, `FR-028`)

Rationale attachment obeys three strict invariants from [[ADR-0004-Rationale-Batch-Metadata-Schema]]:
1. **Pure Checkpoint Commits Excluded from Node Diff:** A commit that inserts only into root `checkpoints` leaves zero writes inside `nodes`; therefore checking `checkpoints` alone never generates a spurious `DiffEntry`.
2. **Causal Span Intersection `(start_heads..end_heads] ∩ Δ`:** For each checkpoint `cp`, Weft computes the checkpoint's causal batch `(cp.start_heads..cp.end_heads]` via `changes_between(cp.start_heads, cp.end_heads)` and intersects those `ChangeHash`es with $\Delta(H_{\text{seen}}, H_{\text{target}})$.
3. **Author + Node Touch Gate:** `RationaleStatus::Provided` attaches to `node_id` if and only if at least one `Change` $c \in (\text{cp.start\_heads}..\text{cp.end\_heads}] \cap \Delta$ has `c.actor_id() == cp.author_actor` AND modified `node_id` in `nodes`. If zero checkpoints qualify, `DiffEntry::rationales` contains `[RationaleStatus::NotProvided]`, rendered verbatim as `"No rationale note provided"` (`AC-028`, `AC-039`, `NFR-007`).

### 2.4 Document-Level Rename Entry (`FR-033`, Stage 6d)

A rename of the document itself is a write to `root.title`, not to a node, so it is reported beside the section entries as `DiffDigest::document_rename: Option<DocumentRenameEntry>` ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §2). `DiffEntry` is unchanged and the field deserializes as `None` from digests that predate it.

```rust
pub struct DocumentRenameEntry {
    pub old_title: String,            // root.title at last_seen_heads
    pub new_title: String,            // root.title at target_heads, or the lost/intermediate title
    pub contributors: Vec<ContributorInfo>,
    pub is_conflict: bool,
    pub rationales: Vec<RationaleStatus>,
}
```

- **Detection:** while inspecting $\Delta$, every `ROOT` operation with key `title` and a string value is recorded with its change, author and timestamp. No writes in $\Delta$ means no entry. A document that had no title at `last_seen_heads` (created inside the window) produces no entry.
- **Old/new title:** when the title at `last_seen_heads` differs from the title at `target_heads`, the entry shows that change. When they are equal but $\Delta$ wrote a different title, that write did not survive (renamed and reverted, or lost to last-writer-wins): the entry shows `old → that title`, mirroring the node rules for ambiguity categories 1 and 4.
- **Conflict flag:** `is_conflict` is true when more than one author wrote the title in $\Delta$, when `root.title` holds concurrent values at `target_heads`, or when the shown title did not survive.
- **Own renames (`FR-025`):** when every title write in $\Delta$ was made by a local actor, no entry is produced.
- **Rationale:** checkpoint matching (§2.3) also records whether a checkpoint's span contains a title-writing change by the checkpoint's author; such checkpoints attach to the document entry, otherwise it carries `[RationaleStatus::NotProvided]`.
- **Counting and review:** `DiffDigest::review_item_count()` is `entries.len()` plus one for a document rename, and `ReviewState::Unreviewed { unreviewed_change_count }` uses it. `mark_reviewed(target_heads)` advances `last_seen_heads` past the title writes, so the next digest no longer contains the entry. In `SilentMerge` the review panel is unmounted, so the entry is never shown.

Verified by `crates/weft-core/tests/semantic_diff_tests.rs`, `document_lifecycle_tests.rs` and diff-accuracy corpus Category G (`SC-G01`..`SC-G04`, `TEST-051`).

### 2.5 Formatting Changes (`FR-036`, Stage 6e)

Formatting in a section body ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]) is reviewed as part of `edit`; the five review categories are unchanged.

- **Tracing:** `ObjIndex` registers, at both heads, every object inside a body `Text`: block markers and their `parents` list and `attrs` map. Operations in $\Delta$ that create such objects register them too. Operations on them, and mark boundaries spliced into the `Text`, count as edits of the owning node's body (actors, `subsequent_body_touched`, `FR-025` exclusion, compound counting).
- **`formatting_changed`:** computed only when the body was touched in $\Delta$ and is rich on at least one side. `rich_text::char_formats` reads, at each side (`last_seen_heads`, or the creation change for a node added in $\Delta$; and `target_heads`), the format of every character keyed by its Automerge element id: block type, level and parents, marks, and whether a `\n` is a plain body's paragraph break. The flag is true when some element present on both sides has a different format. New or deleted text, formatted or not, does not set it; an empty block whose type changes has no element and is not detected ([[Known-Limitations]] §17). If the elements cannot be lined up with the spans (never expected), the flag falls back to "text unchanged and blocks differ".
- **Facet rules:** text changed gives `Edit` with the plain excerpts and the flag; text unchanged with formatting changed gives `Edit` with equal excerpts, `formatting_changed = true` and no conflict flag; touched with neither changed stays churn (`is_compound_or_conflict = true`, ambiguity category 4), which includes formatting applied and removed in one window.
- **Excerpts** are computed on the plain projection, so they never contain `U+FFFC`. `before_cut` and `after_cut` say which ends leave text out (`2026-12-22`); the `...` in the excerpt stays for older readers.
- **What changed, and where (`2026-12-22`, `FR-036`, `FR-048`):** the same walk over the elements of both sides, matched by Automerge element id, fills three more fields; `rich_text::compare_bodies` does it in one pass. `format_changes` has one entry per run of text whose inline marks changed alike, and one per run of neighbouring blocks that changed kind alike, each with the start of its text. `changed_ranges` has the text that is new, the text that was reformatted, and an empty range where text was removed, in UTF-16 units of the plain body at `target_heads`; `body_length` is that body's length. Labels, attribution, conflict flags and scoring do not read these fields, so the corpus is unchanged.

Verified by `crates/weft-core/tests/semantic_diff_tests.rs` (`AC-051`: bold, heading, new bold text, deleted bold text, list indent, own formatting excluded; formatting churn; a new section formatted in the window; unformatted block writes) and diff-accuracy corpus Category H (`SC-H01`..`SC-H05`, `TEST-057`).


### 2.6 A Digest That Fills In While Others Work (`FR-039`, `FR-043`, `FR-045`, Stage 6f)

The digest algorithm is unchanged; what changed is when it runs.

- **Live documents:** each merged collaborator change emits `doc_changed`; the app recomputes the digest (`compute_digest` with no target, so it is taken at the current heads) once changes have paused for 600 ms, only in `Review`. Live sync never advances `last_seen_heads`, so changes accumulate as unreviewed until "Mark reviewed", which still locks to the `target_heads` the user saw (`FR-030`); changes that arrive while reviewing stay unreviewed (`UC-032`).
- **Checkpoint notes:** a checkpoint is a document change (`checkpoints` record, [[ADR-0004-Rationale-Batch-Metadata-Schema]]), so it reaches collaborators like any edit, and §2.3 attaches its note to the entries it spans; a note added after the edits it covers updates those entries on the next recompute. The live engine also sends a `Checkpoint` activity so collaborators get a notice with the note at once.
- **On-demand sync, receiving side:** an inbound session that changed a document emits `weft://sync-applied`, and the app reloads the workspace (tree and digest) if that document is open (`FR-045`), which removes the need to sync back to see a peer's changes.
- **SilentMerge:** no digest is computed; live editing, carets and presence are the same as in `Review` (`FR-031`, `NFR-012`).

### 2.7 Clashing Edits (`FR-053`, `FR-054`, `2026-12-23`)

Automerge keeps every character everyone typed, so two changes to one word can merge into something nobody wrote. `compute_digest` finds those places after it has built the entries ([[ADR-0013-Clashing-Edits]]):

1. **Quick exit:** when no change in $\Delta$ joins branches and the target has one head, nothing can have missed anything (`clash::can_exist`).
2. **Meetings:** the changes to each section's text are ordered by who had seen what. Latest changes of different actors that had not seen each other, and that the document now holds together, form a meeting; its base is the last state all of them started from.
3. **Comparison:** each side is compared with the base by element id and widened to whole words. Edits of different sides on the same words give one `TextClash` with its kind, the words before and now, and the versions, sorted by text so that every copy lists them alike.
4. **What is left out:** clashes that were there at `last_seen_heads`, words changed again since by someone who had every version, and clashes with a `settled:<id>` field on the section ([[Data-Model]]).

```rust
pub struct TextClash {
    pub id: String,                   // the same on every copy
    pub kind: ClashKind,              // Same, Number, Punctuation, Wording, Removed, Meaning
    pub before: String,
    pub now: String,
    pub versions: Vec<ClashVersion>,  // { text, contributors, is_own }
    pub both: Option<String>,         // the text of "Keep both", where that makes sense
}
```

`settle_clash` finds the clash again at the current heads, writes the chosen version over exactly its words through the ordinary body write, sets the `settled:` field, and commits. If the clash is no longer there it writes nothing and returns an error the review shows. To keep long live sessions quick, meetings whose changes lie in sentences far apart are skipped without reading their text.

---

## 3. Multi-Peer DAG Edge-Case Semantics (`OQ-08`, `ADR-0007` §1)

Asynchronous multi-peer synchronization produces non-linear commit graphs where timestamps and Lamport clocks do **not** reflect causal reachability at a given peer:

```text
Common Ancestor H0
  ├── Peer A commits A1, A2 ──> H_A   (Peer B pulls H_A and sets last_seen_heads = H_A)
  └── Peer C (offline) commits C1, C2 ──> H_C   (Concurrent branch: H_C || H_A)
                                          │
Peer B later syncs with Peer C ───────────┴──> Merged Frontier H_AC
```

When Peer B opens the review digest between `last_seen_heads = H_A` and `target_heads = H_AC`:
- **Exact Set Difference Over the DAG:** `changes_between(&H_A, &H_AC)` computes $\Delta(H_A, H_{AC}) = \text{Ancestors}(H_{AC}) \setminus \text{Ancestors}(H_A) = \{C_1, C_2\}$. Even if Peer C's wall clock was behind Peer A's (`C1.timestamp < A1.timestamp`), `C1` and `C2` are outside `Ancestors(H_A)` and therefore appear 100% faithfully in $\Delta$, whereas `A1` and `A2` (already present at Peer B's join frontier) are completely excluded (`AC-024`).
- **LWW-Overridden Concurrent Scalar Protection:** Suppose `A2` set `N5.title = "Spec v2"` (which Peer B saw at join `H_A`) while concurrent `C2` set `N5.title = "Draft Alt"`, and Automerge's scalar LWW tie-break selects `"Spec v2"` in `T_after`. Comparing `T_before` vs. `T_after` alone would report zero change on `N5`. Because `compute_digest` inspects `delta_changes = {C1, C2}` via per-commit patches/conflicts, it observes Peer C writing `N5.title`, emits `SemanticFacet::Rename` (with Peer C in `contributors`) and sets `is_compound_or_conflict = true` (`FR-025`, `FR-028`), preventing Peer C's concurrent edit from disappearing silently.

---

## 4. Plain-Text Excerpts, Move Paths, Navigation & Study Mode

- **Bounded Plain-Text Diff Excerpts (`Edit`):** Both `B.body` and `A.body` normalize `\r\n` to `\n` before comparison ([[Architecture-Overview]] §4.3). When `Edit` fires, `compute_digest` computes a minimal line/character diff span with bounded context characters around the first changed region for `before_excerpt` and `after_excerpt` (falling back to bounded prefix/change summary when an overridden concurrent edit leaves `B.body == A.body`).
- **Move Path Resolution (`Move`):** `old_path` walks `parent_id` upward in `T_before` collecting ancestor `title`s (from root down to `B.parent_id`); `new_path` walks `parent_id` upward in `T_after` for live nodes, or walks `TombstoneRecord.last_parent_id` upward through `T_after` (falling back to `T_before` if an ancestor was also deleted) when a moved node was concurrently tombstoned (`UC-027`, `AC-027`, [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]).
- **Digest-to-Node & Tombstone Navigation (`FR-029`, `AC-029`):**
  - If `is_tombstoned == false`: `DiffEntry::current_path` contains live ancestor titles in `T_after`; UI expands `current_path` ancestors in `DocumentTree` and selects/focuses `node_id` when the user chooses **Go to section**, and marks `changed_ranges`, a new title and a new parent there (`FR-048`); opening the entry alone shows only its details (`2026-12-22`).
  - If `is_tombstoned == true`: `DiffEntry::current_path` is populated from the node's prior ancestor path via `TombstoneRecord.last_parent_id` (falling back to `T_before` ancestor titles when intermediate parents were also tombstoned), and the UI opens a read-only Tombstone Context Modal displaying `TombstoneRecord` (`title`, `body`, `current_path` / `last_parent_id`) alongside `contributors` and `rationales`.
- **Controlled Study Mode (`StudyMode::Review` vs. `StudyMode::SilentMerge`, `FR-031`, `NFR-012`):** `WeftService` and `WeftDocument` run the exact same CRDT, tree projection, and `sync_with_peer` pipeline in both modes. Only `apps/desktop/src` conditionally mounts `ReviewDigestPanel` and unreviewed status badges when `study_mode === "Review"`, enabling unbiased empirical comparison in [[Usability-Study-Plan]].
- **Evaluation Oracle Alignment (`NFR-006`, `AC-038`):** Multi-label `(NodeId, FacetLabel)` micro-averaged Precision/Recall/F1 and `is_compound_or_conflict` binary accuracy are defined in [[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]] §4 and operationalized in [[Diff-Accuracy-Evaluation]].
