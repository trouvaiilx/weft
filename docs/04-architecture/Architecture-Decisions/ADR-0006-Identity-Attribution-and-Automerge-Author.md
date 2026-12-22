---
title: "ADR-0006: Identity, Actor Attribution, and Automerge Author Interop"
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - identity
  - attribution
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Literature-Review]]"
  - "[[Source-Register]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Component-Design]]"
  - "[[System-Context]]"
---

# ADR-0006: Identity, Actor Attribution, and Automerge Author Interop

## Status

`Proposed` — Resolves `OQ-07` ([[Open-Questions-and-Assumptions]]); defines `LocalUserId`, `LocalProfile`, `actors` directory schema, `automerge 0.12.0` `Author` header interop, and unauthenticated LAN trust boundaries for Stage 3d ([[Identity-and-Attribution]]).

---

## Context & Open Question

Weft intentionally excludes user accounts, passwords, centralized authentication, and PKI ([[Scope-and-Boundaries]] §1, [[Stakeholders-and-Actors]] §3), while requiring human-readable contributor attribution in review digests (`FR-015`, `FR-025`, `FR-028`, `NFR-007`). Stage 1 verification of `automerge 0.12.0` ([[Literature-Review]] §3, `[SRC-17]`) surfaced a new API detail: in addition to `Change::actor_id() -> &ActorId`, `automerge 0.12.0` exposes `Change::author() -> Option<Author<'_>>`.

**Open Question `OQ-07`** asks:

> *Should Weft map `display_name` purely through an in-document `actors: Map<ActorId, ActorProfile>` directory, populate `Author`, or combine both while honoring unauthenticated LAN limits (`SRC-05`)?*

Simultaneously, [[Component-Design]] §2.1 introduces both `LocalUserId(Uuid)` (scoping private `last_seen_heads` outside shared CRDT state) and `ActorId` (embedded in Automerge changes), requiring a precise boundary between local profile identity and shared CRDT actor identity.

---

## Decision Drivers

- **Private Local Checkpoint Isolation (`FR-012`, `FR-024`, `FR-025`):** Personal `last_seen_heads` must be scoped per local user installation (`LocalUserId`) without leaking local user configuration into shared Automerge state, while solo local edit exclusion (`FR-025`) must accurately recognize all commits authored by the local installation.
- **Mutable Human-Readable Names Without Rewriting History (`FR-015`, `UC-016`):** Users must be able to set or rename their local `display_name` cleanly without breaking Automerge `ChangeHash` immutability.
- **Epistemic Honesty Under Missing or Colliding Names (`FR-028`, `NFR-007`, `AC-028`, `AC-039`):** Unmapped `ActorId`s must display `Unknown actor (<short-id>)`, duplicate `display_name`s across peers must never merge silently, and unauthenticated LAN limits (`[SRC-05]`, `ASM-02`) must be framed honestly.

---

## Alternatives Considered

### Option A: Use `automerge 0.12.0` `Change::author()` Exclusively Without an `actors` Map
- **Description:** Embed contributor identity solely in `automerge::Change::author()` (`[SRC-17]`) on each commit without maintaining an in-document `actors` directory.
- **Trade-offs:** Avoids adding an `actors` map to the Automerge root, *but* `Author` in `automerge 0.12.0` is an immutable fixed-byte identifier attached to individual historical changes rather than a mutable human-readable display profile (`first_seen_ms`, `updated_at_ms`), cannot update a user's `display_name` for prior commits in the document, and lacks a structured peer directory.

### Option B: Store `LocalUserId` Directly Inside Shared CRDT History and Key `actors` by `LocalUserId`
- **Description:** Publish `LocalUserId` inside every node edit or commit `Author` header and key the shared directory by `LocalUserId`.
- **Trade-offs:** Couples multiple `ActorId`s under a shared user key inside the CRDT, *but* leaks installation-level UUIDs across peers and risks conflating self-asserted `LocalUserId` strings across untrusted/spoofed LAN replicas (`[SRC-05]`) while still requiring `Change::actor_id()` mapping because `automerge` keys change provenance natively by `ActorId`.

### Option C: Local Installation `LocalUserId` (`local_profile.json`) + Shared `actors: Map<ActorId, ActorProfile>` + Optional `Author` Interop (Chosen)
- **Description:** Keep `LocalUserId(Uuid)` strictly local in `local_profile.json` ([[ADR-0005-Local-Persistence-and-Crash-Recovery]]) paired 1:1 with the installation's persistent Automerge `ActorId` (supporting an explicit local list of rotated `ActorId`s mapped back to `LocalUserId` if ever rotated), publish `display_name` through the shared in-document `actors: Map<ActorIdHex, ActorProfile>` directory, and document `automerge 0.12.0` `Change::author()` purely as an optional supplementary metadata hook.
- **Trade-offs:** Requires updating `actors` inside the CRDT when a local user creates or writes to a document after changing their `display_name`, *but* keeps `LocalUserId` private on disk, handles mutable display names cleanly, preserves `ActorId`-level disambiguation for duplicate names, and avoids false cryptographic claims (`[SRC-05]`).

---

## Decision

### 1. Explicit Separation of `LocalUserId` vs. `ActorId`

| Identifier | Type & Storage Location | Scope & Lifecycle | Purpose |
|---|---|---|---|
| **`LocalUserId`** | `LocalUserId(Uuid)` in `local_profile.json` (`LocalStore`, strictly outside CRDT) | Generated once per local Weft installation; persistent across `display_name` edits and across all workspace documents | Keys private `(DocumentId, LocalUserId)` `last_seen_heads` in `last_seen.json` (`FR-012`, `FR-024`) |
| **`ActorId`** | `automerge::ActorId` (`actor_id_hex` in `local_profile.json` + Automerge commit headers) | Generated once (`ActorId::random()`) and paired **1:1** with `LocalUserId` by default; `LocalStore` / `WeftService` can additionally associate any prior/rotated local `ActorId`s on that installation back to `LocalUserId` via `local_actor_ids: &[ActorId]` | Tags every Automerge `Change`, keys the shared `actors` directory, and drives solo-edit exclusion (`FR-025`) |

- **Amended `2026-12-22` ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6):** the 1:1 pairing holds for documents created on this computer. A copy that arrives by import, join or sync is edited under an `ActorId` of its own, kept beside the document, and `local_actor_ids` holds that one and the profile's.
- **Blank Name Rejection (`UC-016` `7a`):** `WeftService::set_local_profile(display_name)` trims whitespace and rejects empty/blank names (`Err(WeftError::InvalidOperation(...))`), retaining any prior valid `LocalProfile`.
- **Missing Profile Guard:** Attempting to create, mutate, review (`compute_digest`/`mark_reviewed`), import (`import_weft`), or initiate outbound peer sync (`open_outbound_sync_session`/`sync_with_peer`) before `LocalProfile` is configured returns `Err(WeftError::MissingLocalProfile)` ([[Component-Design]] §2.3, [[Identity-and-Attribution]] §2.1), ensuring every local commit and `LocalUserId`-scoped checkpoint is bound to a configured installation identity; updating `set_local_profile` propagates and flushes (`flush_commit()` + `save_doc_bytes()`) open participating `active_docs`.

### 2. Shared In-Document `actors` Directory (`actors: Map<ActorIdHex, ActorProfile>`)

Every Automerge document root initializes `actors: ObjType::Map`, keyed by the lowercase hex encoding of `ActorId` (`actor_id_hex`). Each `ActorProfile` (`ObjType::Map`) contains:

| Field | Automerge Value Type | Semantics |
|---|---|---|
| `display_name` | `ScalarValue::Str` | Non-empty user-chosen display string |
| `first_seen_ms` | `ScalarValue::Int` (`i64`) | Earliest client timestamp when this `ActorId` registered in this document |
| `updated_at_ms` | `ScalarValue::Int` (`i64`) | Latest client timestamp when `display_name` was written/updated |

- **Upsert Timing:** `WeftService::create_document` immediately writes the local `ActorProfile` into `actors`. When opening or syncing an existing document (`UC-019`, `UC-020`), `WeftService` does **not** synthesize an unrequested commit merely on read/pull; instead, it upserts the local `ActorProfile` into `actors` cleanly inside the transaction of the user's next local mutation (or when `set_local_profile` updates an already-active writable document the user participates in).

### 3. `automerge 0.12.0` `Author` Header Interop

- By default, Weft commits using the installation's `ActorId` and **omits** setting `LocalUserId` inside `Change::author()` so installation-local `LocalUserId` UUIDs never leak across peers (`FR-012`).
- If an external Automerge tool or optional future integration attaches a `Change::author()` byte sequence (`[SRC-17]`), `WeftDocument::compute_digest` relies primarily on `Change::actor_id()` -> `actors` lookup and treats `Change::author()` purely as supplementary diagnostic/interop metadata—never inventing a `display_name` from raw opaque `Author` bytes when `actors` lacks a mapping.

### 4. Attribution Resolution & Honest Fallback Rules (`FR-028`, `NFR-007`, `AC-028`, `AC-039`)

For every `ActorId` observed across commits in `[last_seen_heads..target_heads]` (evaluated against `actors` at `target_heads`):

1. **Short ID Derivation:** `short_id` is the first 6 lowercase hex characters of `actor_id_hex` (extended deterministically to 8+ characters only if two `ActorId`s in the same document ever collide on their first 6 hex chars).
2. **Normal Unique Mapping:** If `actors[actor_id_hex]` exists and its trimmed `display_name` is unique among all mapped `ActorId`s in `actors` at `target_heads`, set `is_unknown_actor = false` and `display_label = display_name`.
3. **Duplicate `display_name` Disambiguation (`UC-028` `7c`):** If two or more distinct `ActorId`s in `actors` share the same normalized `display_name` (for example, two peers both named `"Sam"`), set `display_label = format!("{display_name} ({short_id})")` for every colliding actor so reviewers never conflate distinct peers.
4. **Unknown Actor Fallback (`UC-028` `7b`):** If `actor_id_hex` has no entry in `actors` (or has an empty `display_name`), set `is_unknown_actor = true` and `display_label = format!("Unknown actor ({short_id})")`.
5. **Solo Self-Edit Exclusion (`FR-025`):** `compute_digest` compares each change's `Change::actor_id()` against `local_actor_ids: &[ActorId]` (containing the installation's paired `ActorId` plus any locally rotated `ActorId`s mapped to `LocalUserId`). A node touched exclusively by `local_actor_ids` with zero remote changes and zero remote-induced structural anomalies is excluded from `DiffDigest.entries` ([[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]).

### 5. Explicit Unauthenticated LAN Trust Caveat (`[SRC-05]`, `ASM-02`, [[System-Context]] TB-1)

Grounded in Kleppmann & Howard (`[SRC-05]`):
- Because Weft explicitly excludes user accounts, cryptographic keys, and digital signatures ([[Scope-and-Boundaries]] §1), Automerge `ActorId`s and `actors[actor_id].display_name` strings are **self-asserted**, and `timestamp` / `created_at_ms` values come from **unverified device-local clocks**.
- A misconfigured or untrusted LAN peer could assert any `display_name`, reuse an `ActorId`, or supply skewed timestamps.
- Accordingly, Weft documents both in the architecture ([[System-Context]] §3) and in Stage 7 limitations that contributor labels provide **collaborative workspace awareness**, never cryptographic proof of authorship or non-repudiation (`NFR-007`).

---

## Consequences

- **Positive:**
  - Cleanly isolates local checkpoint scoping (`LocalUserId`) from shared Automerge actor provenance (`ActorId`) without leaking private state (`FR-012`, `FR-024`).
  - Handles mutable display names, unmapped `ActorId`s, and duplicate `"Sam"` collisions deterministically and honestly (`FR-028`, `NFR-007`).
  - Documents `automerge 0.12.0` `Author` behavior explicitly rather than duplicating identity metadata.
- **Negative / Costs:**
  - Read-only first-join peers do not appear in `actors` until they make an edit or explicitly publish their profile.
  - Because `ActorId` is unauthenticated, `display_name` spoofing on a hostile LAN is explicitly out of threat scope (`ASM-02`, `[SRC-05]`).
- **Risks & Mitigations:**
  - *6-char `short_id` prefix collision:* Deterministic prefix extension on collision guarantees distinct `display_label` strings even across large actor sets.

---

## Verification Plan

- **Unit & Edge-Case Tests (`weft-core` / Stage 6):**
  1. Missing `LocalProfile` returns `WeftError::MissingLocalProfile`; blank `display_name` rejected (`UC-016` `7a`).
  2. Unmapped `ActorId` renders `"Unknown actor (<short-id>)"` (`AC-028`, `AC-039`).
  3. Two distinct `ActorId`s named `"Sam"` both render `"Sam (<short-id>)"` (`AC-028`).
  4. Multiple `local_actor_ids` mapped to one `LocalUserId` cleanly exclude solo edits (`FR-025`, `AC-025`).
  5. External Automerge changes carrying `Author` without `actors` entry still render `"Unknown actor (<short-id>)"` without panic or fabricated names.
- **Documentation & UI Audit (Stage 7):** Confirm UI attribution tooltips and final report explicitly state unauthenticated LAN trust boundaries (`[SRC-05]`, `NFR-007`).
