---
title: Data Model
status: Proposed
created: 2026-12-09
updated: 2026-12-27
tags:
  - weft
  - stage-3
  - architecture
  - data-model
  - automerge
  - projection
related:
  - "[[00-Home]]"
  - "[[Architecture-Overview]]"
  - "[[Component-Design]]"
  - "[[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[ADR-0004-Rationale-Batch-Metadata-Schema]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Source-Register]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Data Model

> **Status:** `Proposed` (Specifies the `automerge 0.12.0` root schema, jittered fractional `order_key` arithmetic, mutation preconditions, and deterministic 3-phase `project_tree` algorithm governed by [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]], [[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]], [[ADR-0004-Rationale-Batch-Metadata-Schema]], and [[ADR-0006-Identity-Attribution-and-Automerge-Author]]; core move-tree projection and `automerge 0.12.0` APIs empirically validated in `spikes/move-tree-spike/`.)

`WeftDocument` models each collaborative hierarchical document (`DocumentId`) as a flat, identity-preserving Automerge (`0.12.0`, `[SRC-17]`) document paired with a pure, deterministic tree projection (`FR-001`..`FR-011`, `FR-021`..`FR-023`, `NFR-001`, `NFR-002`). Personal review frontiers (`last_seen_heads`) remain strictly outside the shared CRDT document (`FR-012`).

---

## 1. Automerge Root & Record Schema

### 1.1 Schema Structure Diagram

```mermaid
flowchart TD
  DOC["Automerge ROOT (ObjType::Map)"] --> TITLE["title: ScalarValue::Str (Document Title)"]
  DOC --> NODES["nodes: ObjType::Map (Keyed by NodeId UUID)"]
  DOC --> ACTORS["actors: ObjType::Map (Keyed by ActorId Hex)"]
  DOC --> CPS["checkpoints: ObjType::Map (Keyed by CheckpointId UUID)"]

  NODES --> NREC["NodeRecord (ObjType::Map)"]
  NREC --> NP["parent_id: Null or NodeId UUID Str"]
  NREC --> NO["order_key: Base-62 Str (Non-0 Terminal)"]
  NREC --> NT["title: Str"]
  NREC --> NB["body: ObjType::Text (Plain, or Rich: marks + block markers)"]
  NREC --> ND["deleted: Bool (Tombstone Flag)"]
  NREC --> NMS["move_seq: Uint u64 (Lamport Move Counter)"]
  NREC --> NMA["move_actor: ActorId Hex Str"]

  ACTORS --> AREC["ActorProfile (ObjType::Map)"]
  AREC --> ADN["display_name: Str"]
  AREC --> AFS["first_seen_ms: Int i64"]
  AREC --> AUA["updated_at_ms: Int i64"]

  CPS --> CREC["CheckpointRecord (ObjType::Map)"]
  CREC --> CAA["author_actor: ActorId Hex Str"]
  CREC --> CSH["start_heads: ObjType::List of ChangeHash Hex"]
  CREC --> CEH["end_heads: ObjType::List of ChangeHash Hex"]
  CREC --> CNOTE["note: Str (Non-Empty Trimmed)"]
  CREC --> CTS["created_at_ms: Int i64"]

  EXT["External LocalStore (Outside Shared CRDT)"] --> LS["last_seen.json (Per DocumentId and LocalUserId ChangeHashes)"]
```

*Figure 1: Canonical Automerge root schema for `WeftDocument` separating replicated CRDT maps (`nodes`, `actors`, `checkpoints`) and document `title` from external `last_seen_heads` storage (`FR-012`).*

### 1.2 Document Root Fields (`automerge::ROOT`)

Every `WeftDocument` created via `WeftDocument::create_document` ([[Component-Design]] §2.5) initializes all four root keys inside a **single genesis commit**:

| Root Key | Automerge Type | Required | Description & Ownership | Traceability |
|---|---|---|---|---|
| `title` | `ScalarValue::Str` | Yes | Document-level display title (returned in `DocumentSummary` and `SharedDocSummary`). Converges as an Automerge LWW scalar string; initialized by `create_document` and rewritten by the attributed `set_title` / `rename_document` (Stage 6d); concurrent renames keep both values as an Automerge conflict with one deterministic visible winner. | `FR-001`, `FR-018`, `FR-033`, `ADR-0002`, `ADR-0009` |
| `nodes` | `ObjType::Map` | Yes | Flat directory of all hierarchical nodes keyed by canonical lowercase hyphenated UUIDv4 string of `NodeId`. | `FR-005`..`FR-010`, `ADR-0002` |
| `actors` | `ObjType::Map` | Yes | Shared contributor profile directory keyed by lowercase hex encoding of `ActorId` (`actor_id_hex`). Detailed in [[Identity-and-Attribution]]. | `FR-015`, `FR-028`, `ADR-0006` |
| `checkpoints` | `ObjType::Map` | Yes | Optional author-supplied rationale batches keyed by canonical lowercase hyphenated UUIDv4 string of `CheckpointId`. | `FR-026`, `ADR-0004` |

### 1.3 `NodeRecord` Schema (`nodes.<node_id_uuid>`)

Each node is represented by a single `ObjType::Map` entry whose UUID key (`NodeId`) remains immutable across renames, body edits, cross-parent moves, sibling reorders, and tombstoning (`FR-005`..`FR-010`):

| Field | Automerge Value Type | Initial Value on `add_node` | Mutated By | Notes & Invariants |
|---|---|---|---|---|
| `parent_id` | `ScalarValue::Null` \| `ScalarValue::Str` | `Null` (`None`) or live parent UUID string | `add_node`, `move_node` | Represents raw CRDT parent link before projection cycle-breaking or child rescue (`raw_parent_id`). |
| `order_key` | `ScalarValue::Str` | Output of `between(prev, next, jitter)` | `add_node`, `move_node`, `reorder_node` | ASCII base-62 fractional string; never empty and final byte is strictly `> b'0'`. |
| `title` | `ScalarValue::Str` | Trimmed or caller-supplied heading | `add_node`, `rename_node` | Plain-text node heading; preserves `NodeId`, `body`, and children on update (`FR-007`). |
| `body` | `ObjType::Text` | Empty `Text` spliced with normalized `initial_body` | `add_node`, `edit_node_body`, `edit_node_body_blocks` (Stage 6e) | Collaborative character sequence CRDT (`[SRC-08]`, `[SRC-17]`). Line endings normalized to `\n` before diffing/updating (`NFR-009`). Since Stage 6e a body is **plain** (no block marker; `\n` separates paragraphs) until someone first formats it, then **rich**: each block starts with an Automerge block marker `{type, parents, attrs}` at a `U+FFFC` placeholder and inline formats are marks (`bold`, `italic`, `strike`, `code`: `true`, expanding after; `link`: the target, not expanding). A block in a table names its cell in `parents`, and the first one of each cell says in `attrs.starts` whether a table, row or cell starts there ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §2, `[SRC-31]`). |
| `deleted` | `ScalarValue::Boolean` | `false` | `add_node`, `delete_node_subtree` | Tombstone flag (`FR-008`). Once set to `true`, preserved `parent_id`, `title`, and `body` stay readable in `TombstoneRecord`. |
| `move_seq` | `ScalarValue::Uint` (`u64`) | `max(nodes[*].move_seq) + 1` (or `1` if empty) | `add_node`, `move_node` | Lamport logical clock governing deterministic cycle breaking (`ADR-0003`). Not updated on sibling-only `reorder_node`. |
| `move_actor` | `ScalarValue::Str` | Local `actor_id_hex` | `add_node`, `move_node` | Lowercase hex `ActorId` tie-breaker when concurrent `move_seq` values match (`ADR-0003`). |
| `settled:<clash id>` | `ScalarValue::Boolean` | Absent | `settle_clash` (`2026-12-23`) | One per clash someone settled in this section (`FR-054`); always `true`. Only the clash check reads it: it changes nothing in the projection, is not reported in the digest, and older builds ignore it ([[ADR-0013-Clashing-Edits]] §5). |

### 1.4 `ActorProfile` & `CheckpointRecord` Schemas

- **`actors.<actor_id_hex>` (`ActorProfile`, `ADR-0006`):**
  - `display_name: ScalarValue::Str` — non-empty trimmed self-asserted display string.
  - `first_seen_ms: ScalarValue::Int` (`i64`) — client Unix epoch milliseconds when first registered in this document.
  - `updated_at_ms: ScalarValue::Int` (`i64`) — latest client Unix epoch milliseconds when `display_name` was written/updated.
- **`checkpoints.<checkpoint_id_uuid>` (`CheckpointRecord`, `ADR-0004`):**
  - `author_actor: ScalarValue::Str` — lowercase hex `ActorId` of the author creating the rationale checkpoint.
  - `start_heads: ObjType::List` of `ScalarValue::Str` — hex `ChangeHash` frontier marking the start of the annotated batch.
  - `end_heads: ObjType::List` of `ScalarValue::Str` — hex `ChangeHash` frontier marking the end of the annotated batch (post-flush).
  - `note: ScalarValue::Str` — non-empty trimmed rationale text (`EmptyRationaleNote` returned if blank after trimming).
  - `created_at_ms: ScalarValue::Int` (`i64`) — authoritative client Unix epoch milliseconds (`ASM-02`).

---

## 2. Validated `automerge 0.12.0` API & Schema Nuances

Stage 3c empirical validation in `spikes/move-tree-spike/src/lib.rs` and `tests/convergence_spike.rs` (`rustc 1.98.1`, `automerge 0.12.0`) established six mandatory implementation rules for `crates/weft-core`:

1. **Single-Genesis Root Map Initialization (`create_document` vs. `empty_for_sync`):**
   If two offline peers independently create root containers via `put_object(ROOT, "nodes", ObjType::Map)`, Automerge assigns two distinct `ObjId`s (`Map` conflict on `ROOT`), splitting node insertions across incompatible map instances. `WeftDocument::create_document` therefore writes `title`, `nodes`, `actors`, and `checkpoints` in a single genesis `AutoCommit::commit()` before sharing, while peers joining an existing document via sync (`open_outbound_sync_session` on an uncached `doc_id`) initialize an empty replica (`empty_for_sync` / `AutoCommit::new().with_actor(local_actor)`) and bootstrap the shared genesis root `ObjId`s directly from `automerge::sync::State`.
2. **Explicit `validate_heads` Before Historical `ReadDoc::*_at` Calls:**
   In `automerge 0.12.0`, `ReadDoc::get_at`, `keys_at`, `text_at`, and `list_range_at` delegate to `ChangeGraph::heads_to_nodes`, which silently drops unknown `ChangeHash` values via `filter_map` rather than returning an error. Before reading any historical snapshot (`project_tree`, `get_checkpoints`, `changes_between`, `compute_digest`), `WeftDocument` MUST verify every hash in `heads` with `self.doc.get_change_by_hash(h).is_some()`, returning `Err(WeftError::InvalidHeads { .. })` on the first unknown hash.
3. **Exact `changes_between(start_heads, end_heads)` Intersection:**
   `AutoCommit::get_changes(start_heads)` returns all document changes outside `Ancestors(start_heads)` across the entire document, including commits made *after* `end_heads`. Conversely, calling `get_changes(start_heads)` on `doc.fork_at(end_heads)` would omit `start_heads` exclusion if `start_heads` and `end_heads` sat on concurrent DAG branches. `WeftDocument` MUST intersect `doc.get_changes(start_heads)` with `doc.fork_at(end_heads)` (`filter(|c| end_fork.get_change_by_hash(&c.hash()).is_some())`), yielding exact `Ancestors(end_heads) \ Ancestors(start_heads)` across both linear and multi-peer branched histories.
4. **Commit Timestamps (`CommitOptions::with_time(created_at_ms / 1000)`):**
   `automerge::transaction::CommitOptions::with_time(i64)` follows a Unix-seconds convention on `Change::timestamp()`. While `spikes/move-tree-spike/` passed `created_at_ms` directly in the throwaway prototype, production `weft-core` passes `created_at_ms / 1000` to `CommitOptions::with_time(...)` so `Change::timestamp()` aligns with Automerge's Unix-seconds header convention, while `CheckpointRecord::created_at_ms` retains full millisecond precision for UI display and sorting. Silent debounced auto-commits omit `CommitOptions::with_message`, leaving `Change::message() == None` (`ADR-0004`).
5. **`&mut self` vs. `&self` `AutoCommit` Borrowing:**
   In `automerge 0.12.0`, `AutoCommit::get_heads(&mut self)`, `save(&mut self)`, `commit(&mut self)`, `fork_at(&mut self)`, `get_changes(&mut self)`, `document(&mut self)`, and `sync(&mut self)` all require `&mut self` (automatically closing any open transaction via `ensure_transaction_closed`—which would prematurely commit debounced edits if called during UI reads!). Conversely, `ReadDoc` methods (`get`, `get_at`, `keys`, `keys_at`, `text`, `text_at`, `list_range`, `list_range_at`, `get_change_by_hash`) and `Transactable::pending_ops(&self)` accept `&self` without closing open transactions (in `AutoCommit`, unscoped `ReadDoc` reads inspect live in-flight operations directly alongside committed state). Therefore, `WeftDocument` caches `last_committed_heads: Vec<ChangeHash>` (updated on `create_document`, `open_document`, `empty_for_sync`, `flush_commit`, `add_rationale_checkpoint`, `heads`, and `receive_sync_message`) so read-only methods (`project_tree(&self, ...)`, `get_checkpoints(&self, ...)`, `title(&self)`, `last_committed_heads(&self)`) strictly take **`&self`** and **never** call `AutoCommit::get_heads(&mut self)`, while `ProjectedTree::has_uncommitted_ops` records `self.doc.pending_ops() > 0` when projecting live state (`at_heads == None`). Only methods that genuinely require finalized `ChangeHash` frontiers, CRDT mutations, or `save`/`fork_at`/`get_changes` (`heads`, `flush_commit`, `compute_digest`, `export_weft`, `changes_between`, `add_rationale_checkpoint`) take **`&mut self`** ([[Component-Design]] §2.5).
6. **Non-Deprecated `Value` & `ValueRef` Accessors:**
   Reading `list_range` / `list_range_at` items (`start_heads`, `end_heads`) returns `op_set2::ValueRef<'a>`, which must be converted with `.into_value()` before calling `.as_str()`. Scalar reads use `Value::as_str`, `as_bool`, `as_u64`, and `as_i64` (avoiding deprecated `to_*` methods for warning-free `-D warnings` builds).

---

## 3. Jittered Base-62 Fractional Indexing (`order_key`)

To preserve single-node `reorder_node` mutations (`FR-010`, `AC-010`) and locale-independent sorting (`NFR-009`), sibling positions use ASCII base-62 fractional strings governed by [[ADR-0002-Flat-Node-Map-and-Fractional-Indexing]] §2:

- **Alphabet:** `0..=9` (`0..9`), `A..=Z` (`10..35`), `a..=z` (`36..61`), ordered strictly by standard ASCII byte value (`0x30 < ... < 0x7A`).
- **Non-Zero-Terminal Invariant:** Every emitted `order_key` is non-empty and its final character satisfies `digit >= 1` (never `'0'`), guaranteeing space below any existing key.
- **Fixed Running-`upper` Bound Algorithm (`between`):**

```text
function fractional_between(prev: Option<str>, next: Option<str>, jitter: JitterSource) -> Result<String, WeftError>:
  // Enforce valid base-62 non-'0'-terminated inputs and strict prev < next order.
  if let Some(p) = prev:
    ensure !p.is_empty() && valid_base62(p) && !p.ends_with('0') else Err(InvalidOperation(...))
  if let Some(n) = next:
    ensure !n.is_empty() && valid_base62(n) && !n.ends_with('0') else Err(InvalidOperation(...))
  if let (Some(p), Some(n)) = (prev, next):
    if p >= n:
      return Err(WeftError::InvalidOperation("fractional_between requires prev < next".into()))

  prev_bytes = prev.unwrap_or("").as_bytes()
  upper: Option<&[u8]> = next.map(str::as_bytes)
  out = []
  i = 0

  loop:
    lo = if i < prev_bytes.len() { digit(prev_bytes[i]) } else { 0 }
    hi = match upper:
      None    -> 62
      Some(u) -> if i < u.len() { digit(u[i]) } else { 62 }

    if lo == hi:
      // Prefix still matches upper (including virtual '0' padding when prev is shorter than next).
      out.push(ALPHABET[lo])
      i += 1
    else if lo + 1 == hi:
      // Adjacent digits: emit lo and clear upper (`upper = None`), because any suffix after lo
      // is strictly less than `next` whose digit at index i is hi > lo.
      out.push(ALPHABET[lo])
      upper = None
      i += 1
    else:
      // Interior gap exists (`lo + 1 < hi`): choose midpoint `mid` in `1..=61` and append 2-digit jitter.
      mid = (lo + hi) / 2
      out.push(ALPHABET[mid])
      break

  // Append 2-digit jitter with non-'0' final digit (deterministic PRNG/UUID salt in weft-eval; RNG in prod).
  (s1, s2) = jitter.two_digits()   // s1 in 0..62, s2 in 1..62
  out.push(ALPHABET[s1])
  out.push(ALPHABET[s2])
  return Ok(String::from_utf8(out))
```

- **Equal-Key Sibling Slot Recovery (`add_node`, `move_node`, `reorder_node`; `UC-009` `7a`):**
  - Under normal conditions (`prev.order_key < next.order_key`), `reorder_node(node_id, prev_sibling, next_sibling)` computes `fractional_between` and writes **only** `nodes[node_id].order_key` (`AC-010`).
  - If two concurrent offline peers generated identical `order_key = k` values for adjacent siblings `A` and `B`, `ProjectedTree` orders `(A, B)` deterministically by `(order_key, NodeId)`. Whenever a subsequent operation inserts or moves into that equal-key boundary:
    - In **`add_node(..., after_sibling = Some(A))`** or **`move_node(..., after_sibling = Some(A))`**: if `A` sits at index `pos` in the target sibling vector (excluding `node_id` on `move_node`) and `pos + 1 < siblings.len()` with `siblings[pos + 1].order_key == A.order_key`, perform **minimal tied-run normalization**: identify the maximal contiguous slice of adjacent siblings sharing `order_key == A.order_key`, assign strictly increasing keys across that slice (bounded by the preceding sibling's key or `None` and the following strictly greater key or `None`) together with the newly inserted/moved node's intermediate key in one atomic transaction.
    - In **`reorder_node(X, Some(A), Some(B))`**: if `A.order_key == B.order_key` (`prev_key == next_key`), minimally re-assign strictly increasing keys across the contiguous tied run plus `X` in one atomic transaction so `A.order_key < X.order_key < B.order_key` holds without failing the user's reorder.

---

## 4. Core Mutation Semantics & Preconditions (`FR-005`..`FR-011`)

Before modifying Automerge state, `WeftDocument` evaluates the current live `ProjectedTree`:

| Operation | Preconditions & Error Guards | CRDT Mutations Executed in Transaction |
|---|---|---|
| `create_document(doc_id, actor, title)` | Non-empty/valid `actor` | Initializes root `title`, `nodes`, `actors`, `checkpoints` and commits genesis state (`AutoCommit::commit()`). |
| `add_node(parent_id, title, body, after_sibling)` | If `Some(pid)`: `pid` must be live (`NodeNotFound` / `NodeTombstoned`); if `Some(sib)`: `sib` must exist, be live, and share `parent_id` (`NodeNotFound` / `NodeTombstoned` / `InvalidParent`) | Allocates `NodeId = Uuid::new_v4()`, normalizes contiguous tied run in the same transaction if `siblings[pos + 1].order_key == sib.order_key`, computes `order_key` via `fractional_between`, `next_seq = max_move_seq() + 1`, writes all 7 `NodeRecord` fields, splices `\n`-normalized `initial_body`. |
| `edit_node_body(node_id, new_body)` | `node_id` must be live (`NodeNotFound` / `NodeTombstoned`); since Stage 6e the body must be plain (`InvalidOperation` on a rich body, so a plain write never drops formatting) | Normalizes CRLF `\r\n` -> `\n` (`Architecture-Overview` §4.3) and applies `AutoCommit::update_text(&body_obj, normalized)`. |
| `edit_node_body_blocks(node_id, blocks)` (Stage 6e) | `node_id` must be live; blocks pass `rich_text::normalize_blocks` (types, heading level `1..=3`, at most `6` parents, tables only at the top level, `http`/`https`/`mailto` links of at most `2,048` characters; `InvalidOperation` otherwise, writing nothing) | Normalizes (`\r\n` -> `\n`, `U+FFFC` removed, empty runs dropped, equal adjacent runs merged). A plain body given plain content (top-level paragraphs, no marks, no hard breaks) is written with `update_text`, so it stays plain; anything else is written with `update_spans` (default expand `After`, `link` `None`), which on a plain body turns its `\n` characters into block markers. Content equal to the current body writes nothing (`FR-035`, [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §3). |
| `set_title(new_title)` (Stage 6d) | Trimmed `new_title` must be non-blank (`InvalidOperation("document title cannot be blank")`) | Writes `root.title` only when the trimmed value differs from the current title; returns whether an operation was written. `WeftService::rename_document` commits it as its own change after flushing pending edits and upserting the local actor (`FR-033`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §1). |
| `rename_node(node_id, new_title)` | `node_id` must be live | Updates `nodes[node_id].title`; leaves `NodeId`, `body`, `parent_id`, `order_key`, and `move_seq` untouched (`AC-007`). |
| `delete_node_subtree(node_id)` | `node_id` must be live (`NodeNotFound` / `NodeTombstoned`) | BFS over `ProjectedTree` starting at `node_id` collects `node_id` and all currently live descendants (`C_old`, `G_old`); sets `deleted = true` on each inside one transaction while preserving `parent_id`, `title`, `body`, `order_key` (`FR-008`, `AC-008`). |
| `move_node(node_id, new_parent, after_sibling)` | `node_id` must be live; guard `after_sibling != Some(node_id)` (`InvalidOperation`); if `Some(sib)`: live sibling under `new_parent` (`InvalidParent`); if `Some(target)`: live and walking `ProjectedTree` ancestors from `target` upward must never reach `node_id`, else `Err(InvalidMoveCycle { node_id, target_parent })` (`FR-009`, `AC-009`) | Excludes `node_id` from target sibling vector; if `after_sibling = Some(sib)` has `siblings[pos + 1].order_key == sib.order_key`, minimally normalizes the tied run atomically; computes `order_key` via `fractional_between`, `next_seq = max_move_seq() + 1`, writes `parent_id`, `order_key`, `move_seq`, and `move_actor = local_actor_hex`. |
| `reorder_node(node_id, prev_sib, next_sib)` | `node_id` live; guard `prev_sib != Some(node_id)` and `next_sib != Some(node_id)` (`InvalidOperation`); any `Some(prev)`/`Some(next)` must be live siblings sharing `node_id`'s projected parent (`InvalidParent`); if both provided, guard `pos(prev_sib) < pos(next_sib)` in current sibling order (`InvalidOperation`) | Computes `fractional_between` (enforcing `prev < next`) or minimally normalizes contiguous tied run if `prev_key == next_key`, and updates `order_key` only in normal non-tied reorders (`AC-010`). |
| `flush_commit()` | None | Calls `AutoCommit::commit()`, updates cached `last_committed_heads`, and returns `Vec<ChangeHash>` (`current_heads`) for atomic `LocalStore` persistence (`FR-011`). |

> [!NOTE]
> **Empirically Validated Delete vs. Pre-Existing Child Move Boundary (`ADR-0003`):** Because `delete_node_subtree(P)` cascades `deleted = true` to descendants known live at deletion time (`C_old`, `G_old`), a concurrent offline move of *pre-existing* `C_old` under a surviving node `Q` converges with `C_old.deleted = true` and `last_parent_id = Some(Q)` (delete wins over pre-existing subtree, preserving `AC-008`). Conversely, any *new* child `C_new` added under `P` or *external* live node `M` moved under `P` on a disconnected replica retains `deleted = false` and is rescued during projection (`AC-023`). Both scenarios were verified in `spikes/move-tree-spike/tests/convergence_spike.rs`.

---

## 5. Deterministic 3-Phase `project_tree` Specification (`ADR-0003`)

`WeftDocument::project_tree(&self, at_heads: Option<&[ChangeHash]>) -> Result<ProjectedTree, WeftError>` is a pure, strictly **`&self`** read-only projection over Automerge snapshot state (`ReadDoc` `keys`/`get`/`text` when `at_heads == None` or `*_at` when `Some(heads)`, plus `Transactable::pending_ops(&self)` and cached `last_committed_heads`—never calling `AutoCommit::get_heads(&mut self)` so UI tree reads never silently flush debounced transactions per `FR-011`). Every replica holding the same Automerge heads materializes an identical `ProjectedTree` regardless of network message arrival order (`NFR-001`, `NFR-002`).

### 5.1 Three-Phase Algorithm Pseudocode

```text
function project_tree(doc: &AutoCommit, last_committed_heads: &[ChangeHash], at_heads: Option<&[ChangeHash]>) -> Result<ProjectedTree, WeftError>:
  if let Some(heads) = at_heads:
    validate_heads(doc, heads)?   // Reject unknown ChangeHashes via ReadDoc::get_change_by_hash(doc, ...)

  heads_hex = match at_heads:
    Some(h) -> hex_of(h)
    None    -> hex_of(last_committed_heads)   // Reads cached frontier; NEVER calls get_heads(&mut self)
  has_uncommitted_ops = at_heads.is_none() && doc.pending_ops() > 0
  let Some(nodes_obj) = root_map_id(doc, "nodes", at_heads)? else:
    return Ok(ProjectedTree::empty(heads_hex, has_uncommitted_ops))

  // Snapshot Materialization: partition raw nodes into live_raw vs. tombstones
  raw_parents: BTreeMap<NodeId, Option<NodeId>> = {}
  live_raw: BTreeMap<NodeId, RawNode> = {}
  tombstones: BTreeMap<NodeId, TombstoneRecord> = {}

  for key in map_keys(doc, nodes_obj, at_heads):
    raw = read_raw_node(doc, key, node_obj, at_heads)?
    raw_parents[raw.id] = raw.raw_parent_id
    if raw.deleted:
      tombstones[raw.id] = TombstoneRecord {
        id: raw.id, last_parent_id: raw.raw_parent_id, title: raw.title, body: raw.body  // plain projection
      }
    else:
      live_raw[raw.id] = raw

  // PHASE A — Ancestor Rescue for Deleted / Missing / Self-Loop Parents (`FR-023`)
  candidate_parent: BTreeMap<NodeId, Option<NodeId>> = {}
  rescued_flag: BTreeMap<NodeId, bool> = {}
  anomalies: Vec<ProjectionAnomaly> = []

  for (u, raw) in live_raw (iterated in sorted NodeId order):
    match raw.raw_parent_id:
      None ->
        candidate_parent[u] = None
        rescued_flag[u] = false
      Some(p) if p != u && live_raw.contains_key(p) ->
        candidate_parent[u] = Some(p)
        rescued_flag[u] = false
      Some(p) ->
        // Walk upward through raw_parents until hitting a live ancestor or root/cycle/missing.
        rescued_parent = rescue_ancestor(u, p, raw_parents, live_raw)
        candidate_parent[u] = rescued_parent
        rescued_flag[u] = true
        anomalies.push(ProjectionAnomaly::ChildRescued {
          child_id: u, deleted_parent_id: p, rescued_parent_id: rescued_parent
        })

  // PHASE B — Total-Order Cycle Breaking (`FR-022`)
  priority_order = live_raw.keys() sorted DESCENDING by (node.move_seq, node.move_actor, node.id)
  effective_parent: BTreeMap<NodeId, Option<NodeId>> = { id -> None for id in live_raw.keys() }
  cycle_broken_flag: BTreeMap<NodeId, bool> = { id -> false for id in live_raw.keys() }

  for u in priority_order:
    if let Some(p) = candidate_parent[u]:
      if forms_cycle(u, p, effective_parent):
        // Break lower-priority cycle-closing edge to virtual root `None`
        cycle_broken_flag[u] = true
        anomalies.push(ProjectionAnomaly::CycleBroken {
          node_id: u, broken_parent_id: p, reassigned_parent_id: None
        })
      else:
        effective_parent[u] = Some(p)

  // PHASE C — Materialize Roots & Deterministic `(order_key, NodeId)` Sibling Lists (`ADR-0002`)
  roots = []
  children_map: BTreeMap<NodeId, Vec<NodeId>> = {}
  for (id, parent) in effective_parent:
    match parent:
      None -> roots.push(id)
      Some(pid) -> children_map[pid].push(id)

  sort roots and every children_map[pid] ASCENDING by (live_raw[id].order_key.as_str(), id)

  assemble ProjectedTree { heads: heads_hex, has_uncommitted_ops, roots, nodes, tombstones, anomalies }
```

Helper logic for `rescue_ancestor` and `forms_cycle`:

- `rescue_ancestor(u, deleted_parent, raw_parents, live_raw)`: initializes `visited = {u, deleted_parent}`, walks `cur = raw_parents.get(deleted_parent).copied().flatten()`. While `cur = Some(anc)`: if `!visited.insert(anc)`, return `None` (breaks any deleted-node cycle cleanly); if `live_raw.contains_key(anc)`, return `Some(anc)`; else advance `cur = raw_parents.get(anc).copied().flatten()`. Returns `None` at virtual root or missing parent.
- `forms_cycle(u, p, effective_parent)`: walks `cur = Some(p)` upward through `effective_parent`; if `id == u` is encountered, returns `true`; if `None` is reached, returns `false`.

### 5.2 Guaranteed Structural Invariants (`NFR-001`, `NFR-002`, `AC-034`)

1. **Disjointness:** `ProjectedTree.nodes` and `ProjectedTree.tombstones` are strictly disjoint (`deleted == false` vs. `deleted == true`).
2. **Acyclicity:** `effective_parent` begins as a forest of isolated roots (`None`) and accepts an edge `u -> p` only when `u` is unreachable above `p`; therefore `ProjectedTree` is provably acyclic across arbitrary concurrent `move` sequences.
3. **Full Reachability & Valid Parent Links:** Every live node `u` has either `parent_id = None` (and appears in `roots`) or `parent_id = Some(pid)` where `pid` is live (and `u` appears in `nodes[pid].children`). Zero live nodes remain hidden beneath tombstones.
4. **Canonical Total Sibling Order:** Every sibling vector (`roots` and every `children`) is strictly sorted by `(order_key, NodeId)`. Because `NodeId` is unique, the sibling order is a strict total order.
5. **Replica & Sync-Order Independence:** All snapshot reads use `ReadDoc::*_at` over converged Automerge state, and Phases A–C iterate deterministic `BTreeMap` / sorted keys; thus all replicas at identical `heads` produce byte-identical `ProjectedTree` structures.

---

## Amendment (2026-12-21, Stage 6e): Reading Rich Bodies

`read_raw_node` reads each body through `rich_text::read_body`. A body is rich only when its text holds `U+FFFC` **and** `spans()` reports a block marker, so a plain body with a literal `U+FFFC` stays plain. For a rich body, text before the first marker reads as a paragraph, an unknown block `type` reads as a paragraph, unknown `parents` entries are dropped, a heading's level is kept within `1..=3`, and `settle_cells` completes a table whose first cell or block is gone. `ProjectedNode.body` (and `TombstoneRecord.body`) hold the **plain projection**, block texts joined with `\n` (hard breaks stay `\n`); `ProjectedNode.body_blocks` holds the blocks for a rich body and is `None` for a plain one. Historical reads (`at_heads`) use `spans_at`, so a body reads as plain before its first formatting and rich after ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §4).

## Amendment (2026-12-21, Stage 6f): Live Collaboration Adds No Schema

Live collaboration ([[ADR-0011-Live-Collaboration-over-iroh]]) adds no field to the document root, `NodeRecord`, `ActorProfile` or `CheckpointRecord`. Presence (carets, selections, typing), room membership and invite secrets live only in memory and in the local `live/` folder ([[Persistence-and-Transport]] §7). Body carets are carried as Automerge cursors into the existing body `Text` and resolved locally; they are never written. The base-aware body write (`merge_body_blocks`) produces an ordinary `edit_node_body_blocks` write, so the stored marks and block markers are unchanged.

## Amendment (2026-12-23): Settled Clashes

Clashes themselves are derived from the history with the digest and never stored. What is stored is that someone settled one: `nodes.<id>["settled:<clash id>"] = true`, beside the ordinary body write that holds the chosen words. The id is a 64-bit FNV-1a hash, as 16 hex digits, of the clash's kind, the element ids of its characters and the texts of its versions, so every copy computes the same one, and two people who settle one clash write the same field. The fields are never removed; each takes about 40 bytes before compression.
