---
title: Identity and Attribution
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-3
  - architecture
  - identity
  - attribution
  - trust-boundary
related:
  - "[[00-Home]]"
  - "[[Architecture-Overview]]"
  - "[[System-Context]]"
  - "[[Component-Design]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Source-Register]]"
  - "[[Data-Model]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Persistence-and-Transport]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Identity and Attribution

> **Status:** `Proposed` (Defines `LocalUserId` vs. `ActorId` isolation, the shared `actors` CRDT directory, `display_name` normalization and collision disambiguation, solo self-edit exclusion, `automerge 0.12.0` `Author` interop, and unauthenticated LAN trust boundaries per [[ADR-0006-Identity-Attribution-and-Automerge-Author]] and [[Component-Design]].)

Weft purposefully omits user accounts, passwords, centralized directories, and PKI ([[Scope-and-Boundaries]] §1) while delivering human-readable contributor attribution (`FR-015`, `FR-025`, `FR-028`) that remains strictly truthful when metadata is missing, colliding, or unauthenticated (`NFR-007`, `[SRC-05]`).

---

## 1. `LocalUserId` vs. `ActorId` vs. `actors` Directory

```mermaid
flowchart LR
  subgraph LOCAL["Installation LocalStore (Private Disk, Never Replicated)"]
    LP["LocalProfile (local_profile.json)"]
    LUID["LocalUserId (Uuid, Scopes last_seen.json)"]
    AID["Profile ActorId (actor_id_hex, Documents Created Here)"]
    CID["Copy ActorId (docs/doc_id/actor, Documents That Arrived)"]
    LS["last_seen.json (Per DocumentId and LocalUserId)"]
    LP --> LUID
    LP --> AID
    LUID --> LS
  end

  subgraph CRDT["Shared Automerge Document (Replicated Over Sync)"]
    CHG["automerge::Change (Change::actor_id == ActorId)"]
    ACT["root.actors (Map of ActorIdHex to ActorProfile)"]
    CHG -->|"Lookup actor_id_hex"| RES["Attribution Resolver"]
    ACT -->|"display_name + collision check"| RES
  end

  AID -->|"Signs local commits and solo-edit filter"| CHG
  AID -->|"Upserted on create/mutate"| ACT
  CID -->|"Signs local commits and solo-edit filter"| CHG
  CID -->|"Upserted on mutate"| ACT
  RES -->|"ContributorInfo"| DIG["DiffDigest (Review Panel)"]
```

*Figure 1: Strict boundary separating private installation-scoped `LocalUserId` (`last_seen.json`) from shared Automerge `ActorId` provenance and the replicated `actors` directory (`FR-012`, `FR-015`).*

| Identity Concept | Concrete Type & Storage | Lifecycle & Cardinality | Primary Responsibilities |
|---|---|---|---|
| **`LocalUserId`** | `LocalUserId(Uuid)` in `<workspace_root>/local_profile.json` (`LocalStore`, outside CRDT) | Generated once per Weft installation on first profile setup; persistent across `display_name` edits and across all documents | Keys private `(DocumentId, LocalUserId) -> Vec<ChangeHash>` review pointers in `last_seen.json` (`FR-012`, `FR-024`). **Never** serialized into Automerge `actors`, `checkpoints`, or `Change::author()`. |
| **`ActorId`** | `automerge::ActorId` (lowercase hex in `local_profile.json`, in `docs/<doc_id>/actor`, and in commit headers) | The profile's is generated once (`ActorId::random()`), paired **1:1** with `LocalUserId`, and used for documents created here. Since `2026-12-22` a copy that arrives by import, join or sync gets a new one, kept until the document is deleted here (§1.1) | Identifies commit authorship in `automerge::Change::actor_id()`, keys `root.actors`, and drives solo self-edit exclusion (`FR-025`). |
| **`actors` Directory** | `root.actors: ObjType::Map` inside each `WeftDocument` (`ActorIdHex -> ActorProfile`) | Replicated across peers via `sync::State` and `.weft` archives (`ADR-0006` §2) | Maps `actor_id_hex` to mutable `{ display_name, first_seen_ms, updated_at_ms }` without rewriting historical `ChangeHash` commits. |

### 1.1 One Actor per Arriving Copy (`2026-12-22`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6)

Automerge numbers each change per actor, and two different changes with the same number stop a document from syncing for good. An actor may therefore only edit a copy that holds everything it has sent before. This computer cannot tell whether that is true of a copy that arrives, since the document may have been here before and been deleted. So `WeftService` gives every arriving copy a new actor (`import_weft`, `prepare_live_doc` and `open_outbound_sync_session`) and uses it for that copy from then on:

- `save_doc` stores it before the document's first save. Documents without a stored actor, saved by earlier builds, go on with the profile's. A stored one that cannot be read is replaced by a new one.
- `compute_digest` and the document list treat edits by the copy's actor and by the profile's as one's own (§4).
- Someone who deletes a document they had created or edited, gets it back and edits it again appears in it as two actors with one name, which §3.2 tells apart by short id.

---

## 2. Local Profile Configuration & `actors` Upsert Timing (`FR-015`, `UC-016`)

### 2.1 Profile Validation & Missing-Profile Guard

1. **Setting / Updating Profile (`WeftService::set_local_profile(display_name)`):**
   - Trim leading and trailing Unicode whitespace (`let trimmed = display_name.trim()`).
   - If `trimmed.is_empty()`, immediately reject with `Err(WeftError::InvalidOperation("display_name cannot be blank".into()))` without overwriting any prior valid `LocalProfile` (`UC-016` `7a`).
   - If no `LocalProfile` exists yet, allocate `LocalUserId(Uuid::new_v4())` and `ActorId::random()`, record `updated_at_ms`, and persist atomically to `local_profile.json`.
   - If a `LocalProfile` already exists, preserve its existing `LocalUserId` and `ActorId`, update `display_name` to `trimmed` and `updated_at_ms`, persist atomically to `local_profile.json`, propagate the updated `ActorProfile` (`upsert_actor`) into any currently open `active_docs` where this installation has already authored or participates under the copy's current actor (`first_seen_ms` preserved; edits from before a delete keep the name they had), and immediately call `flush_commit()` + `store.save_doc_bytes(doc_id, &doc.save())` on each updated active document so the updated `display_name` is durably persisted on disk.
2. **Missing-Profile Guard:**
   - Calling any operation that writes CRDT commits, assigns a local replica actor, or reads/writes `LocalUserId`-scoped `last_seen_heads`—specifically `create_document`, `add_node`, `edit_node_body`, `rename_node`, `delete_node_subtree`, `move_node`, `reorder_node`, `add_rationale_checkpoint`, `compute_digest`, `mark_reviewed`, `import_weft`, `open_outbound_sync_session`, or `sync_with_peer`—before `LocalProfile` exists returns `Err(WeftError::MissingLocalProfile)` ([[Component-Design]] §2.3).
   - Purely read-only workspace queries (`list_documents`, `open_document` when no profile exists) never fabricate or persist profile names or `ActorId` entries into CRDT state: `list_documents` falls back to read-only `DocumentSummary` rows (`last_seen_heads: None`, `review_state: ReviewState::Synced`) without computing personal digests, and `open_document` either returns `Err(WeftError::MissingLocalProfile)` or opens a read-only `ProjectedTree` view with an ephemeral non-mutating actor while keeping all edits, reviews, imports, and peer sync guarded by `MissingLocalProfile`.

### 2.2 `ActorProfile` Upsert Rules (`actors.<actor_id_hex>`)

- **On `create_document`:** Writes `actors[local_actor_hex] = { display_name, first_seen_ms: now_ms, updated_at_ms: now_ms }` directly inside the single genesis commit ([[Data-Model]] §2).
- **On `open_document`, `import_weft`, or initial sync pull:** `WeftService` does **not** synthesize an unrequested CRDT commit on read/join (`ADR-0006` §2), ensuring first-time joiners do not dirty `current_heads` or trigger false peer catch-up notifications before authoring.
- **On First/Subsequent Local Mutation:** Whenever the local user mutates an open document (`add_node`, `edit_node_body`, `rename_node`, `delete_node_subtree`, `move_node`, `reorder_node`, `add_rationale_checkpoint`), `WeftService` checks `actors[local_actor_hex]` inside the mutation transaction:
  - If absent: inserts `{ display_name, first_seen_ms: now_ms, updated_at_ms: now_ms }`.
  - If present with a stale `display_name`: updates `display_name` and `updated_at_ms` while preserving `first_seen_ms`.

---

## 3. `display_name` Normalization, Duplicate Collisions & Unknown-Actor Fallback

To preserve honest attribution (`FR-028`, `NFR-007`, `AC-028`, `AC-039`), contributor labels are computed deterministically against the `actors` map read at `target_heads`:

### 3.1 `display_name` Normalization Rule

Weft separates **presentation string** from **collision-comparison key**:
- **Stored / Displayed Name (`display_raw`):** `raw_name.trim()` — preserves the user's chosen capitalization and internal word spacing (e.g., `"Sam"`, `"Alice Chen"`).
- **Collision-Comparison Normalization Key (`normalize_collision_key(name)`):**
  1. Trim leading and trailing Unicode whitespace (`name.trim()`).
  2. Collapse any internal run of one or more Unicode whitespace characters into a single ASCII space (`' '`) so `"Sam  Lee"` and `"Sam Lee"` match cleanly.
  3. Apply Unicode case-folding (`collapsed.to_lowercase()`) so `"Sam"`, `"sam"`, and `" Sam "` normalize to the identical collision key `"sam"`.

Using Rust's `std` Unicode whitespace + `to_lowercase()` preserves `weft-core`'s minimal dependency footprint (`NFR-008`) while catching whitespace and case variants consistently across Windows, macOS, and Linux (`NFR-009`).

### 3.2 Deterministic `short_id` & `ContributorInfo` Resolution

Given the set of all distinct `ActorId`s present in `root.actors` at `target_heads` unioned with all `ActorId`s appearing in $\Delta(H_{\text{seen}}, H_{\text{target}})$:

1. **Collision-Free `short_id` Derivation:**
   - Start with the first **6** lowercase hex characters of `actor_id_hex` (e.g., `"a1b2c3"`).
   - If two or more distinct `ActorId`s in that combined document set share the same prefix of length $k$ (starting at $k = 6$), extend the prefix length for those colliding `ActorId`s by +2 hex characters (`8`, `10`, ..., up to full `actor_id_hex.len()`) until every `short_id` is unique within the document.
2. **Per-Actor Resolution (`resolve_actor(actor_id_hex)`):**
   - Look up `entry = actors.get(actor_id_hex)` at `target_heads`.
   - **Unknown / Empty Profile (`UC-028` `7b`):** If `entry` is absent OR `entry.display_name.trim().is_empty()`:
     - `is_unknown_actor = true`
     - `display_label = format!("Unknown actor ({short_id})")` (for example, `"Unknown actor (7f9a02)"`).
   - **Duplicate `display_name` Collision (`UC-028` `7c`):** Else let `key = normalize_collision_key(&entry.display_name)`. If `collision_counts[key] > 1` (two or more distinct `ActorId`s in `actors` at `target_heads` map to the same `key`):
     - `is_unknown_actor = false`
     - `display_label = format!("{} ({})", entry.display_name.trim(), short_id)` (preserving each peer's trimmed original casing while disambiguating, e.g. `"Sam (11aa22)"` and `"Sam (99bb44)"`).
   - **Unique Mapped Profile:** Else:
     - `is_unknown_actor = false`
     - `display_label = entry.display_name.trim().to_string()`.

### 3.3 Resolution Pseudocode

```text
function resolve_contributors(
  doc: &AutoCommit,
  target_heads: &[ChangeHash],
  observed_actors: BTreeMap<ActorIdHex, Option<i64>>
) -> Result<Vec<ContributorInfo>, WeftError>:
  profiles = read_actors_map(doc, Some(target_heads))?   // Map<ActorIdHex, ActorProfile>

  // Build collision counts across all valid entries in `actors`
  collision_counts: BTreeMap<String, usize> = {}
  for (_actor_hex, prof) in &profiles:
    let trimmed = prof.display_name.trim()
    if !trimmed.is_empty():
      let key = normalize_collision_key(trimmed)
      collision_counts[key] += 1

  // Derive unique short_id across all known + observed actors
  all_actor_hexes = union(profiles.keys(), observed_actors.keys())
  short_ids = derive_unique_prefixes(all_actor_hexes, min_len = 6)

  result = []
  for (actor_hex, latest_ts) in observed_actors (sorted deterministically):
    short_id = short_ids[actor_hex]
    match profiles.get(actor_hex):
      Some(prof) if !prof.display_name.trim().is_empty() ->
        trimmed = prof.display_name.trim()
        key = normalize_collision_key(trimmed)
        display_label = if collision_counts[key] > 1 {
          format!("{} ({})", trimmed, short_id)
        } else {
          trimmed.to_string()
        }
        result.push(ContributorInfo {
          actor_id_hex: actor_hex, short_id, display_label,
          is_unknown_actor: false, latest_timestamp_ms: latest_ts
        })
      _ ->
        result.push(ContributorInfo {
          actor_id_hex: actor_hex, short_id,
          display_label: format!("Unknown actor ({})", short_id),
          is_unknown_actor: true, latest_timestamp_ms: latest_ts
        })

  sort result by (display_label, actor_id_hex)
  return Ok(result)
```

---

## 4. Self-Authored Edit Exclusion (`FR-025`, `AC-025`)

`WeftService` supplies `local_actor_ids: &[ActorId]` (the `ActorId` from `local_profile.json` and that of this copy of the document, §1.1) into `WeftDocument::compute_digest`. For each candidate `NodeId` in $\Delta(H_{\text{seen}}, H_{\text{target}})$:

- **Excluded (`solo_local_nodes_excluded += 1`):** All touching `Change::actor_id()` values for `node_id` belong to `local_actor_ids`, zero remote commits touched `node_id`, and zero remote-caused structural anomalies (`Rescued` from remote delete, `CycleResolved` from remote cycle edge) impact `node_id`.
- **Retained as Multi-Author Conflict:** If a local actor AND at least one remote `ActorId` (`!local_actor_ids.contains(&actor)`) modified `node_id` within $\Delta$ (or a remote delete/move triggered `Rescued` / `CycleResolved` on a locally authored node), `node_id` remains in `DiffDigest.entries` with **all** touching contributors (both local and remote) and `is_compound_or_conflict = true` (`AC-025`).

---

## 5. `automerge 0.12.0` `Author` Header Interop (`ADR-0006` §3)

Stage 1 API verification (`[SRC-17]`) confirmed `automerge 0.12.0` exposes `Change::author() -> Option<Author<'_>>` alongside `Change::actor_id() -> &ActorId`:

- **Outbound Weft Commits:** Weft intentionally **omits** populating `CommitOptions` / `Author` with `LocalUserId` or `display_name` bytes. Omitting `Author` keeps `LocalUserId` strictly private (`FR-012`) and keeps `display_name` mutable via `root.actors` without locking names into immutable `ChangeHash` payloads.
- **Inbound External Automerge Commits:** If an external Automerge tool or synthetic test fixture supplies a `Change` carrying `Change::author() -> Some(author_bytes)`:
  - Weft resolves contributor identity strictly via `Change::actor_id()` -> `root.actors`.
  - If `root.actors` contains no mapping for `actor_id`, Weft **never** parses opaque `Author` bytes into a fabricated `display_name`; it deterministically emits `Unknown actor (<short-id>)` (`NFR-007`, `ADR-0006` §5).
  - `Change::author()` bytes may be surfaced solely as a redacted hex diagnostic field in debug/evaluation contexts without altering `ContributorInfo::display_label`.

---

## 6. Explicit Unauthenticated LAN Trust Boundaries (`[SRC-05]`, `ASM-02`, `NFR-007`)

Consistent with [[System-Context]] §3 (`TB-1`) and Kleppmann & Howard (`[SRC-05]`), Weft explicitly frames the security limits of unauthenticated LAN collaboration:

| Threat / Edge Case | Architectural Reality & Control | Honest Epistemic Limitation |
|---|---|---|
| **Self-asserted `display_name` spoofing** | Peers write their own `actors[actor_id].display_name`; duplicate names trigger `format!("{display_name} ({short_id})")` disambiguation so distinct `ActorId`s never collapse into one identity. | Without PKI or signed identities (`Out of scope`), a peer on the LAN can set any `display_name` string; `display_label` indicates **claimed collaborator name**, not verified real-world identity. |
| **Forged or reused `ActorId` bytes** | Automerge `ActorId`s are random 16-byte identifiers without cryptographic signatures (`[SRC-05]`). | A hostile peer sharing the same LAN endpoint (`ASM-02`) could craft commits reusing another replica's `ActorId` bytes; Weft assumes trusted LAN collaborators (`TB-1`). |
| **Client-local clock skew (`created_at_ms`, `Change::timestamp`)** | Ordering and causal inclusion in `compute_digest` rely exclusively on Automerge DAG ancestry (`changes_between`) and Lamport `(move_seq, move_actor, NodeId)`—never wall-clock comparison (`ADR-0003`, `ADR-0007`). | `first_seen_ms`, `updated_at_ms`, and `created_at_ms` come from unverified client system clocks (`ASM-02`) and are informational only. |
| **Local private state leakage (`LocalUserId`, `last_seen_heads`)** | `LocalUserId` and `last_seen_heads` reside strictly in `local_profile.json` and `last_seen.json` (`LocalStore`), excluded from `actors`, `Change::author()`, `sync::State`, and default `.weft` exports. | At-rest confidentiality on disk relies on OS user-account permissions (`TB-2`). |
| **Diagnostic log leakage (`NFR-010`)** | Default structured logs emit `short_id` / truncated `actor_id_hex` and omit `display_name`, node `title`, `body`, and rationale `note` strings (`AC-042`). | Only explicit UI surfaces (`WorkspaceSidebar`, `ReviewDigestPanel`) render contributor labels and rationale notes to `ACT-1`. |

---

## 7. Live Endpoint Identity vs. `ActorId` (Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]])

| Identifier | Where it lives | What it is for | What it is not |
|---|---|---|---|
| iroh `EndpointId` (public key of `live/identity.key`) | Local `live/` folder; inside invites and `Welcome`/`Members` frames | Addressing and encrypting live connections; the link tie-break; the `live:<endpoint_id>` sync-state key | Not shown to users, not written to any document, not used for attribution |
| Room secret | Local `live/rooms.json`; inside invite codes | Proving a peer was given the invite (`FR-038`) | Not an identity: every holder of the code has the same secret |
| Automerge `ActorId` + `display_name` | Document (`actors`), local profile | Attribution in the digest (unchanged), and the colour of a collaborator's caret, avatar and outline dot (a hash of the profile's actor, so the same in every document and for everyone) | Unchanged by Stage 6f |

- **Names on carets and avatars** are the first word of the `display_name` each peer announces in its card, which is self-asserted like every name in Weft (`ASM-02`). The people panel shows the full name.
- **Trust:** on the internet, only invite holders can connect, which is stronger than the LAN-only model of §6 but still not authentication: an invite proves possession of a code, not who someone is, and a leaked code admits anyone until it is replaced (`RISK-16`). Attribution remains workspace awareness, not proof of authorship.
