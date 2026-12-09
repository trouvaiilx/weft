---
title: "ADR-0005: Local Persistence, Crash Recovery, and .weft Archive Schema"
status: Proposed
created: 2026-12-09
updated: 2026-12-09
tags:
  - weft
  - stage-3
  - architecture
  - adr
  - persistence
  - crash-recovery
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Literature-Review]]"
  - "[[Source-Register]]"
  - "[[2026-12-09-weft-design]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Acceptance-Criteria]]"
  - "[[Component-Design]]"
  - "[[System-Context]]"
---

# ADR-0005: Local Persistence, Crash Recovery, and .weft Archive Schema

## Status

`Proposed` — Resolves `OQ-03` (`[[Open-Questions-and-Assumptions]]`); fixes the concrete persistence contract for `LocalStore` (`[[Component-Design]]` §2.4), `FsLocalStore`, and `.weft` archive serialization (`Persistence-and-Transport.md`).

---

## Context & Open Question

Weft's local-first architecture (`ACT-3`) persists four distinct artifacts on the user's workstation (`FR-002`, `FR-004`, `FR-012`, `FR-014`, `FR-020`, `FR-024`, `FR-030`):
1. Per-document Automerge binary state (`AutoCommit::save()`).
2. Per-`(DocumentId, peer_key)` encoded `automerge::sync::State` (`encode()`/`decode()` verified in `[SRC-17]`).
3. Per-`(DocumentId, LocalUserId)` review frontier `last_seen_heads: Vec<ChangeHash>` stored **strictly outside** the shared Automerge CRDT (`FR-012`).
4. Installation-local `LocalProfile` (`local_profile.json`, `[[ADR-0006-Identity-Attribution-and-Automerge-Author]]`).

Additionally, `FR-031` (`UC-033`, `UC-034`, `AC-031`) requires exporting and importing portable `.weft` archive files for offline backup and peer document handoff. **Open Question `OQ-03`** asks:

> *Should local storage use atomic per-document files on disk or an embedded SQLite store for Automerge bytes, encoded `sync::State` (`encode`/`decode` verified in `SRC-17`), and external `last_seen_heads`, and in what order must writes flush to prevent torn checkpoints?*

---

## Decision Drivers

- **Crash-Safe Atomic Durability (`FR-014`, `NFR-004`, `UC-015`, `AC-036`):** Process termination, disk-full conditions, or permission failures must never corrupt prior committed Automerge documents, `sync::State`, or `last_seen_heads` on disk.
- **Interrupted-Sync Incremental Resume (`FR-020`, `UC-014`, `AC-020`):** Mid-stream LAN disconnects must leave persisted partial Automerge changes and updated `sync::State` intact without corrupting `last_seen_heads`.
- **Cross-Platform Build Simplicity (`NFR-009`, `AC-041`):** Persistence across Windows, macOS, and Linux must avoid fragile native C-library build chains and handle Windows NTFS file-locking semantics cleanly.
- **Multi-Document Isolation & Privacy (`FR-004`, `FR-012`, `NFR-010`, `AC-004`, `AC-012`):** Each `DocumentId` must remain strictly isolated, and `.weft` peer exports must not leak personal `last_seen_heads` by default.

---

## Alternatives Considered

### Option A: Single Embedded SQLite Database (`rusqlite`)
- **Description:** Store all documents, `sync_states`, `last_seen_heads`, and `LocalProfile` rows inside one SQLite WAL database file.
- **Trade-offs:** Offers multi-table ACID transactions natively, *but* introduces C-toolchain (`libsqlite3-sys`) cross-compilation friction across Windows/macOS/Linux (`NFR-009`), treats Automerge's compressed columnar bytes (`[SRC-18]`) as opaque BLOBs anyway, and couples independent workspace documents (`FR-004`) into one monolithic file.

### Option B: Direct In-Place File Overwrites (`std::fs::write`)
- **Description:** Write Automerge bytes and JSON state files directly over their target paths using standard buffered file writes.
- **Trade-offs:** Zero external crates and trivial code, *but* truncates the destination file prior to flushing new bytes, leaving 0-byte or half-written torn files on crash or disk-full faults (`FR-014`, `NFR-004`).

### Option C: Atomic Per-Document Files via Temp-File + `sync_all` + Rename (`FsLocalStore`) + Versioned `.weft` Archive v1 (Chosen)
- **Description:** Isolate each `DocumentId` under its own workspace subdirectory containing `doc.automerge`, `last_seen.json`, and `sync_states/<peer>.bin` alongside root `local_profile.json`. Persist every mutation via same-directory temp file -> `write_all` -> `File::sync_all()` -> close handle -> atomic `std::fs::rename`, enforcing a strict flush order (`doc.automerge` -> `sync_state` -> `last_seen_heads`), and define a self-describing `.weft` v1 archive envelope.
- **Trade-offs:** Requires careful cross-platform handling of open file handles before rename on Windows NTFS and cleaning up orphaned `*.tmp.*` files on startup, *but* requires zero native C dependencies, keeps documents physically isolated (`FR-004`), preserves prior committed files on any I/O failure (`WeftError::PersistenceError`), and allows trivial inspection/recovery.

---

## Decision

### 1. Workspace Directory Layout (`FsLocalStore`)

Under the platform user data directory (passed into `FsLocalStore::new(root_dir)` by `apps/desktop/src-tauri`, keeping path-resolution crates outside `weft-core` per `NFR-008`):

```text
<workspace_root>/
├── local_profile.json                     # LocalProfile JSON (local_user_id, actor_id_hex, display_name, updated_at_ms)
└── docs/
    └── <doc_id_uuid>/
        ├── doc.automerge                  # Raw automerge::AutoCommit::save() binary payload
        ├── last_seen.json                 # JSON map: { "<local_user_id_uuid>": ["<head_hex>", ...] }
        └── sync_states/
            └── <peer_key_sanitized>.bin   # Raw automerge::sync::State::encode() bytes
```

- **Isolation (`FR-004`, `AC-004`):** Mutations, sync states, and `last_seen_heads` for `doc_id` touch only `docs/<doc_id_uuid>/...`.
- **Peer Key Sanitization:** `peer_key` values (derived from target endpoint or peer identifier) are sanitized using deterministic hex/lowercase-alphanumeric encoding (or URL-safe base64/hex) so colons/slashes (e.g., `192.168.1.42:9000`) are valid filenames across Windows, macOS, and Linux (`NFR-009`).

### 2. Atomic Write Protocol & Windows Safety (`NFR-004`, `NFR-009`)

Every `LocalStore` write (`save_doc_bytes`, `save_last_seen`, `save_sync_state`, `save_local_profile`) executes the following atomic sequence:

1. Ensure the parent directory exists (`create_dir_all`).
2. Open a unique temporary file **in the same target directory**: `<target_name>.tmp.<pid>.<monotonic_counter>` with `create_new(true)`.
3. Write the full serialized payload via `write_all`.
4. Call `file.sync_all()` to flush file contents and size metadata to physical storage. If any step in (2)–(4) fails (e.g., `ENOSPC` or `EACCES`), close and best-effort remove the temp file without touching the live target file, returning `Err(WeftError::PersistenceError { operation, detail })` (`UC-015`).
5. **Drop/close the file handle explicitly before renaming** (mandatory on Windows NTFS, which rejects renaming an open handle).
6. Atomically replace the target via `std::fs::rename(&tmp_path, &final_path)` (retrying briefly if Windows filesystem indexers hold a transient lock; on failure, delete `&tmp_path` and return `PersistenceError` leaving `<final_path>` intact).
7. On Unix (`#[cfg(unix)]`), open and call `sync_all()` on the parent directory so the directory entry update is durable.
8. On `FsLocalStore::new` / `list_document_ids`, ignore and sweep any stale `*.tmp.*` leftovers from crashed prior runs (`UC-011` `7a`).

### 3. Strict Flush Ordering (`doc.automerge` -> `sync_state` -> `last_seen_heads`)

Whenever multiple artifacts update in the same workflow—specifically inside `WeftService::step_sync_receive`, `WeftService::finish_sync_session`, and `WeftService::import_weft` (`[[Component-Design]]` §2.5)—writes **must** flush strictly in dependency order:

1. **`doc.automerge` first:** Persist the latest Automerge CRDT bytes (`save_doc_bytes`).
2. **`sync_states/<peer>.bin` second:** Persist the updated encoded `automerge::sync::State` (`save_sync_state`).
3. **`last_seen.json` third:** Persist `last_seen_heads` (`save_last_seen`) only when initializing a completed first-join pull (`FR-024`) or when the user invokes `mark_reviewed` (`FR-030`).

**Why this exact order prevents torn or skipped checkpoints:**
- Crash after (1) before (2): `doc.automerge` already contains all applied Automerge changes; on reconnect, the older `sync::State` safely resynchronizes remaining heads idempotently (`NFR-001`, `FR-020`).
- Crash after (2) before (3) on initial pull or `"Mark reviewed"`: `last_seen_heads` remains at its prior value (or unset), conservatively preserving changes as unreviewed rather than advancing `last_seen_heads` to unpersisted hashes (`InvalidHeads`) or silently skipping unreviewed edits (`FR-024`, `FR-030`).
- Corrupted `sync_state` on load (`UC-014` `7b`): If `automerge::sync::State::decode` fails when reading `sync_states/<peer>.bin`, `WeftService` logs a redacted diagnostic (`NFR-010`), discards the corrupted peer sync cache file, and falls back to `sync::State::new()` while keeping `doc.automerge` and `last_seen.json` intact.

### 4. Portable `.weft` Archive Schema v1 & `last_seen_heads` Policy (`UC-033`, `UC-034`)

`WeftService::export_weft(doc_id, include_local_last_seen: bool)` (`[[Component-Design]]` §2.5) produces a self-contained UTF-8 JSON envelope (`.weft`):

```json
{
  "format": "weft-archive",
  "schema_version": 1,
  "doc_id": "550e8400-e29b-41d4-a716-446655440000",
  "title": "Architecture Notes",
  "exported_at_ms": 1796817334000,
  "automerge_bytes_b64": "<base64-encoded AutoCommit::save() bytes>",
  "optional_local_last_seen_heads": null
}
```

- **Default Peer Export (`include_local_last_seen = false`, `UC-033`):** Strips `last_seen_heads` (`optional_local_last_seen_heads: null`) so the exporter's personal review progress never leaves their device or overrides a recipient's review state.
- **Optional Local Backup Export (`include_local_last_seen = true`):** Embeds the local user's hex `ChangeHash` vector inside `optional_local_last_seen_heads: ["<hex>", ...]` so restoring a personal backup (`UC-034`) preserves exact pre-backup unreviewed frontiers.
- **Import Validation (`WeftService::import_weft`, `UC-034`):**
  1. Parse JSON and verify `"format" == "weft-archive"`; failures return `Err(WeftError::ArchiveDecodeError(...))`.
  2. Check `schema_version == 1`; any other version returns `Err(WeftError::UnsupportedArchiveVersion { found, supported: 1 })` (`[[Component-Design]]` §2.3).
  3. Decode `doc_id` (`Uuid`), base64 payload, and `AutoCommit::load(&bytes)` completely in memory **before** touching `LocalStore` (`UC-034` `7a`).
  4. Check `LocalStore::load_doc_bytes(&doc_id)`: if the document already exists locally, abort and return `Err(WeftError::DocumentAlreadyExists(doc_id))` so the UI prompts the user to merge or cancel rather than silently overwriting local edits (`UC-034` `7b`).
  5. Persist `doc.automerge` first, then initialize `last_seen.json`: if `optional_local_last_seen_heads` is `Some(heads)` (and all hashes exist in the loaded document), restore those `last_seen_heads`; otherwise (`None`, the peer-export default), set `last_seen_heads = loaded_doc.heads()` (`FR-024` first-join semantics so collaborators do not see pre-export history as false unread adds while full history stays inspectable).

---

## Consequences

- **Positive:**
  - Zero torn checkpoints on write faults (`FR-014`, `NFR-004`), zero cross-document interference (`FR-004`), and zero C-library cross-compile dependencies (`NFR-009`).
  - Clean separation of private local `last_seen_heads` from shared Automerge history (`FR-012`) across both on-disk persistence and `.weft` peer exports (`UC-033`, `UC-034`).
- **Negative / Costs:**
  - Storing one Automerge snapshot file per document rewrites the compressed `AutoCommit::save()` blob on each flush rather than appending incremental WAL frames (`automerge 2.0+` columnar compression keeps documents compact; `[SRC-18]`).
  - Windows NTFS rename semantics require closing file handles prior to rename and handling transient antivirus lock retries.
- **Risks & Mitigations:**
  - *Storage growth under 10,000 changes:* Measured empirically via `criterion` scale sweeps in `weft-eval` (`NFR-005`, `AC-037`).
  - *Partial `export_weft` destination write:* Desktop save command writes `.weft` files using the same temp-file + `sync_all` + rename pattern (`UC-033` `7a`).

---

## Verification Plan

- **Fault-Injection Tests (`weft-core` / Stage 6):** Simulate write-permission failures, injected mid-write errors, truncated `.tmp.*` leftovers, and corrupted `sync_states/*.bin` payloads, verifying prior valid state survives intact (`AC-014`, `AC-036`).
- **Offline & Isolation Checks (`weft-core`):** Execute full create/edit/save/reload cycles offline (`AC-002`, `AC-012`, `AC-035`) and assert `DocA` edits/sync/reviews leave `DocB` files untouched (`AC-004`).
- **`.weft` Archive Round-Trip Tests (`weft-core`):** Verify `include_local_last_seen = false` strips `last_seen_heads` and initializes `current_heads` on clean import, `include_local_last_seen = true` restores prior unreviewed frontier, malformed/future-version archives emit `ArchiveDecodeError`/`UnsupportedArchiveVersion`, and duplicate `DocumentId` returns `DocumentAlreadyExists` (`AC-031`).
