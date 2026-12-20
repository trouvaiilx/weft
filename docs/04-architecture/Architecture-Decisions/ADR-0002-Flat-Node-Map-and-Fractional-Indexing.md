---
title: "ADR-0002: Flat Node Map and Jittered Fractional Indexing"
status: Proposed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - data-model
  - fractional-indexing
related:
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0001-Template]]"
  - "[[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Source-Register]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Component-Design]]"
---

# ADR-0002: Flat Node Map and Jittered Fractional Indexing

## Status

`Proposed` — Resolves `OQ-04` ([[Open-Questions-and-Assumptions]]); directly governs `weft-core` ([[Component-Design]] §2.5), detailed in Stage 3d ([[Data-Model]]), and verified by Stage 3c/6 unit and `proptest` suites.

---

## Context & Open Question

Weft models hierarchical collaborative plain-text documents (`ASM-03`) supporting five core mutations: `add`, `delete`, `rename`, `edit`, and `move` (`FR-005`..`FR-010`). As established in [[Literature-Review]] §4 (`[SRC-17]`, `[SRC-24]`), neither Automerge `0.12.0` nor Yjs provides a native cross-container `move` operation over nested maps/lists. Furthermore, **Open Question `OQ-04`** asks:

> *Which `order_key` generation scheme (informed by Wallace's P2P fractional indexing with random jitter `[SRC-16]` and LSEQ adaptive dense IDs `[SRC-07]`) and deterministic tie-breaker (`NodeId` / `ActorId`) guarantees collision-free sibling ordering without unbounded key growth?*

This decision must satisfy `FR-005`..`FR-010`, `NFR-001` (arbitrary-order CRDT convergence), `NFR-002` (deterministic sibling ordering without rewriting sibling records), and `NFR-009` (identical lexicographical sorting across Windows, macOS, and Linux).

---

## Decision Drivers

- **Identity-Preserving Cross-Parent Moves (`FR-009`, `FR-027`):** Reparenting a node must mutate only that node's parent pointer and position key rather than deleting and recreating a nested subtree, preserving its `NodeId` and Automerge `Text` `body` across concurrent `move + edit` (`UC-008`, `UC-026`).
- **Single-Record Sibling Reordering (`FR-010`, `UC-009`, `AC-010`):** Reordering node `S3` between `S1` and `S2` must update only `S3.order_key` under normal conditions without writing sibling records.
- **Concurrent Offline Sibling Inserts (`NFR-001`, `NFR-002`, `[SRC-16]`):** When two offline peers insert or move different nodes into the exact same sibling gap concurrently, all converged replicas must produce an identical, deterministic total order.
- **Bounded Key Growth & Cross-OS Consistency (`[SRC-07]`, `NFR-009`):** `order_key` strings must sort consistently using pure ASCII byte order independent of OS locale and avoid pathological unbounded growth across typical editing traces.

---

## Alternatives Considered

### Option A: Nested Automerge `Map` and `List` Hierarchy
- **Description:** Represent the document tree directly as nested Automerge `ObjType::List` and `ObjType::Map` containers (`root.children[i].children[j]`).
- **Trade-offs:** Leverages Automerge's native list CRDT for sibling ordering without custom `order_key` generation. **Rejected** because Automerge (`[SRC-17]`) lacks cross-parent list-element moves: moving a node between parents decomposes into delete + re-insert, splitting `NodeId` continuity, losing concurrent `Text` `body` edits on the moved node, and undermining semantic diff move accuracy ([[2026-12-09-weft-design]] §4).

### Option B: Flat Node Map with Unjittered Midpoint Fractional Indexing
- **Description:** Store nodes in a flat `nodes` map and compute deterministic exact midpoints between adjacent `order_key` strings without random jitter or explicit tie-breaking.
- **Trade-offs:** Simple arithmetic for sequential single-user inserts. **Rejected** because concurrent offline peers inserting at the exact same position (for example, both appending after `S2`) compute the exact same `order_key`, causing unstable sort order unless tie-broken and clustering future insertions into repeated equal-key collisions (`[SRC-16]`).

### Option C: Per-Parent Replicated Sequence CRDT (`LSEQ` List per Parent)
- **Description:** Maintain a flat `nodes` map for node properties while storing an auxiliary Automerge `List` (or LSEQ `[SRC-07]` index table) of child `NodeId`s inside each parent record.
- **Trade-offs:** Avoids fractional-string collision in sibling ordering. **Rejected** because moving a node between parents requires modifying *two* separate parent containers in addition to `node.parent_id`, allowing concurrent moves of the same node by two peers to leave duplicate `NodeId` references in two parents' child lists unless reconciled by additional deduplication rules.

### Option D: Flat `nodes: Map<NodeId, NodeRecord>` + Base-62 Jittered Fractional `order_key` + `(order_key, NodeId)` Tie-Breaker (Chosen)
- **Description:** Store all node attributes—including `parent_id` and base-62 jittered `order_key`—directly on the node record inside a single flat Automerge root `nodes` map, sorting projected siblings deterministically by `(order_key, NodeId)`.
- **Trade-offs:** Requires implementing a self-contained fractional midpoint + jitter generator in `weft-core` and handling the rare case where two adjacent siblings happen to hold identical `order_key` values, *but* makes every `move` and `reorder` an atomic single-node mutation, eliminates dual-parent list inconsistencies, preserves `Text` identity, and guarantees deterministic cross-platform convergence.

---

## Decision

### 1. Canonical Flat Automerge Root Schema (`nodes`)

Every `WeftDocument` initializes an Automerge root `ObjType::Map` containing `title` (scalar document title string), `nodes`, `actors` ([[ADR-0006-Identity-Attribution-and-Automerge-Author]]), and `checkpoints` ([[ADR-0004-Rationale-Batch-Metadata-Schema]]).

Inside `nodes: ObjType::Map`, each key is the canonical lowercase hyphenated UUIDv4 string of `NodeId` ([[Component-Design]] §2.1), and each value is a nested `ObjType::Map` (`NodeRecord`) with the following fields:

| Field | Automerge Value Type | Semantics & Mutation Ownership |
|---|---|---|
| `parent_id` | `ScalarValue::Null` or `ScalarValue::Str` (`NodeId` UUID) | `Null` represents virtual document root (`None` in Rust); updated by `add_node` / `move_node` |
| `order_key` | `ScalarValue::Str` (ASCII base-62 fractional key) | Sibling sort key; updated by `add_node`, `move_node`, `reorder_node` |
| `title` | `ScalarValue::Str` | Plain-text node heading; updated by `rename_node` |
| `body` | `ObjType::Text` | Character-level collaborative text (`[SRC-08]`, `[SRC-17]`); updated by `edit_node_body`. Since Stage 6e it may also hold native Automerge marks and block markers, written by `edit_node_body_blocks` ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]] §2) |
| `deleted` | `ScalarValue::Boolean` | Tombstone marker (`false` live, `true` deleted); updated by `delete_node_subtree` |
| `move_seq` | `ScalarValue::Uint` (`u64`) | Lamport logical counter updated on `add_node` / `move_node` for deterministic cycle resolution ([[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]) |
| `move_actor` | `ScalarValue::Str` (lowercase hex `ActorId`) | Tie-breaking actor ID for `move_seq` total ordering ([[ADR-0003-Move-Tree-Cycle-Resolution-and-Child-Rescue]]) |

### 2. Base-62 Jittered Fractional `order_key` Specification

- **Alphabet & Canonical Order:** Keys use the 62-character ASCII set `'0'..'9'` (`0..9`), `'A'..'Z'` (`10..35`), `'a'..'z'` (`36..61`), compared strictly by standard ASCII byte order (`str::cmp` in Rust). Because ASCII `'0' < '9' < 'A' < 'Z' < 'a' < 'z'` (`0x30..0x7A`), byte comparison is locale-independent across Windows, macOS, and Linux (`NFR-009`).
- **Non-Zero-Terminal Invariant:** Every valid `order_key` is a non-empty base-62 string whose **final character is strictly greater than `'0'` (`digit >= 1`)**. Prohibiting trailing `'0'` ensures there is always a valid non-empty key strictly smaller than any given key (for example, between conceptual bottom `""` and `"01"`, `"00V"` satisfies `"" < "00V" < "01"`).
- **Midpoint Calculation (`between(prev: Option<&str>, next: Option<&str>)`):**
  For valid inputs with `prev < next` (or `None` bounds) where neither key ends in `'0'`, track a running bound state starting with `upper: Option<&str> = next` and walk index `i = 0, 1, ...`:
  1. Read `lo = prev.digit_at(i).unwrap_or(0)` and `hi = match upper { None => 62, Some(u) => u.digit_at(i).expect("upper cannot terminate while matching prev prefix under prev < next") }`.
  2. If `lo == hi` (only possible while the emitted prefix still matches `upper`, including `lo = 0, hi = 0` when `prev` ends earlier than `upper`, as in `between(None, Some("01"))` at `i = 0`): emit digit `lo` and advance to `i + 1` keeping `upper` active.
  3. If `lo + 1 == hi` (adjacent digits with no integer gap, e.g., `between(Some("15"), Some("2"))` or `between(Some("15"), Some("21"))` at `i = 0`, or `between(Some("1z"), Some("2"))` at `i = 1`): emit digit `lo` and **set `upper = None`** (`hi = 62` for all subsequent `j > i`), because emitting `lo < hi` already makes the prefix strictly smaller than `next`, then advance to `i + 1`.
  4. Once `lo + 1 < hi` (guaranteed to occur once `upper = None` and `prev` terminates or has a digit `< 61`): pick the interior digit `mid = (lo + hi) / 2` (always in `1..=61`, never `'0'`), append a **2-digit random jitter suffix** whose final digit is in `[1..=61]` (non-`'0'`, providing ~3,782 randomized slots per gap per `[SRC-16]`), and return. (Examples: `between(Some("15"), Some("2")) -> "1X..."`, `between(None, Some("01")) -> "00V..."`, `between(Some("z"), None) -> "zV..."`.)
  5. In deterministic evaluation mode (`weft-eval`, `NFR-011`), the jitter source accepts an injected deterministic PRNG so seeded tests replay identically.

### 3. Deterministic Tie-Breaker & Equal-Bound Reorder Edge Case

- **Sibling Sort Key (`NFR-002`):** Within `ProjectedTree` ([[Component-Design]] §2.2), both `roots: Vec<NodeId>` and every `ProjectedNode::children: Vec<NodeId>` are sorted strictly by `(node.order_key.as_str(), node.id)` (`Ord` on `NodeId(Uuid)`). Because `NodeId` values are globally unique UUIDs, no two distinct nodes can ever tie on `(order_key, NodeId)`.
- **Equal-Key Sibling Slot Recovery (`UC-009` Alternate Flow `7a`):** If two concurrent offline peers ever happen to generate an identical `order_key` for siblings `A` and `B`, their projected order `(A, B)` remains deterministic via `NodeId`. If a user subsequently calls `reorder_node(X, Some(A), Some(B))` where `A.order_key == B.order_key`—or inserts/moves a node with `after_sibling = Some(A)` where `siblings[pos + 1].order_key == A.order_key` ([[Data-Model]] §3)—no string exists strictly between equal strings. In that rare collision case only, the mutation minimally normalizes keys across the contiguous tied run in a single atomic transaction so strictly increasing keys hold; in all normal cases (`A.order_key < B.order_key`), `reorder_node` writes **only `X.order_key` (`FR-010`, `AC-010`)**.

---

## Consequences

- **Positive:**
  - `move_node` and `reorder_node` preserve `NodeId` and Automerge `Text` `body` across arbitrary concurrent edits (`FR-009`, `FR-010`, `FR-027`).
  - Reordering a node between distinct siblings mutates exactly one field on one node in Automerge (`AC-010`).
  - Sibling ordering is total, locale-independent, and deterministic across all converged replicas (`NFR-001`, `NFR-002`, `NFR-009`).
- **Negative / Costs:**
  - Repeated sequential prepends or insertions into the same un-jittered adjacency eventually lengthen `order_key` by ~1 base-62 digit per ~5–6 bits of subdivision (`[SRC-07]`).
  - Rare equal-key collisions from concurrent identical-slot inserts require local key-run normalization if a user later drags a node strictly between the two tied siblings.
- **Risks & Mitigations:**
  - *Key-length growth over long sessions:* Base-62 encoding (~5.95 bits/char) plus 2-digit jitter keeps keys compact across typical collaborative documents (<2,000 nodes, `ASM-01`); `criterion` scale sweeps in `weft-eval` (`NFR-005`) will empirically measure serialized size across 10,000-change traces.

---

## Verification Plan

- **Unit & Invariant Tests (`weft-core` / Stage 6):** Verify `between(prev, next)` strict lexicographical invariant (`prev < key < next`), non-`'0'` termination, single-record mutation on `reorder_node` (`AC-010`), equal-key tie recovery (`UC-009` `7a`), and `(order_key, NodeId)` sort stability (`AC-005`).
- **Property-Based Convergence (`weft-eval` / `proptest`):** Assert identical sorted `roots` and `ProjectedNode::children` across randomized concurrent sibling insertions, moves, and reorders under arbitrary sync permutations (`NFR-001`, `NFR-002`, `AC-033`, `AC-034`).
- **Scale Profiling (`weft-eval` / `criterion`):** Track `order_key` length distribution and storage growth across the 10,000-change workload tier (`NFR-005`, `AC-037`).

---

## Amendment (`2026-12-21`, Stage 6e)

The `body` field keeps its type (`ObjType::Text`) and its character-level merge behaviour. A body nobody has formatted is plain text exactly as specified above; once someone formats it, the same `Text` holds Automerge block markers (`type`, `parents`, `attrs`) and marks (`bold`, `italic`, `strike`, `code`, `link`). No field is added to `NodeRecord`, and the flat node map, `order_key` and move fields are unaffected. Details, the plain-until-formatted rule and the plain projection are in [[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]].
