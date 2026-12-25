---
title: Persistence and Transport
status: Proposed
created: 2026-12-09
updated: 2026-12-25
tags:
  - weft
  - stage-3
  - architecture
  - persistence
  - transport
  - crash-recovery
related:
  - "[[00-Home]]"
  - "[[Architecture-Overview]]"
  - "[[System-Context]]"
  - "[[Component-Design]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Data-Model]]"
  - "[[Synchronization-Design]]"
  - "[[Identity-and-Attribution]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Persistence and Transport

> **Status:** `Proposed` (Specifies `FsLocalStore` atomic write safety, Windows NTFS handle discipline, strict multi-file flush ordering, `.weft` v1 archive export/import, `tokio-tungstenite 0.30.0` WebSocket framing, and optional `mdns-sd 0.22.1` peer discovery per [[ADR-0005-Local-Persistence-and-Crash-Recovery]], [[ADR-0008-LAN-Transport-and-Frontend-Stack]], and [[Component-Design]].)

This specification governs the two external I/O adapters implementing `weft-core`'s `LocalStore` and `SyncTransport` ports (`ACT-3` and `ACT-4`): filesystem persistence (`FsLocalStore` in `apps/desktop/src-tauri` or test stores) and direct LAN transport (`crates/weft-sync`). `crates/weft-core` itself remains completely free of OS path, Tokio, WebSocket, and mDNS crate dependencies (`NFR-008`, `AC-040`).

---

## 1. Local Filesystem Store Layout (`FsLocalStore`, `ADR-0005`)

Platform user-data directory discovery (e.g., via Tauri path resolution) occurs strictly inside `apps/desktop/src-tauri`, which injects the resolved `root_dir: PathBuf` into `FsLocalStore::new(root_dir)`:

```text
<workspace_root>/
├── in-use.lock                               # Empty; locked by the operating system while a Weft has the workspace open (§1.2)
├── format                                    # Number of the format everything here has (`WORKSPACE_FORMAT`, now 1); absent before 0.4.0 (§1.4)
├── local_profile.json                        # LocalProfile JSON (local_user_id, actor_id_hex, display_name, updated_at_ms)
├── live/                                     # Stage 6f, written by apps/desktop/src-tauri (LiveHub), created on first Go live or join
│   ├── identity.key                          # iroh endpoint secret key (32 bytes); never leaves this computer
│   ├── port                                  # UDP port last bound, reused so invite addresses stay valid
│   └── rooms.json                            # Live and stopped sessions: doc_id, room secret (hex), title, members' last addresses, live, invited_by, expired
└── docs/
    └── <doc_id_uuid>/                        # Isolated per DocumentId (`FR-004`, `AC-004`)
        ├── actor                             # ActorId (hex) that signs this computer's edits to this copy; absent if saved before 2026-12-22 (ADR-0009 §6)
        ├── doc.automerge                     # Raw automerge::AutoCommit::save() columnar binary bytes
        ├── changes.log                       # Edits made since doc.automerge was written (§2.4); absent or empty most of the time
        ├── last_seen.json                    # JSON map: { "<local_user_id_uuid>": ["<change_hash_hex>", ...] }
        └── sync_states/
            └── <peer_key_hex>.bin            # Raw automerge::sync::State::encode() bytes (live links use peer key `live:<endpoint_id>`, Stage 6f)
    (transient) <doc_id_uuid>.deleting.<pid>.<counter>/   # Renamed away by delete_document; swept (§2.3)
```

### 1.1 Isolation & Cross-OS `peer_key` Filename Sanitization

- **Multi-Document Isolation (`FR-004`, `AC-004`):** Reads and writes for `doc_id` touch solely `docs/<doc_id_uuid>/...`. Creating, editing, syncing, or reviewing `DocA` never touches `DocB` files.
- **Bijective `peer_key` Encoding (`NFR-009`):** Peer keys commonly originate from endpoints like `192.168.1.42:9000` or `[::1]:9000` containing characters forbidden on Windows NTFS (`:`, `/`, `\`, `?`, `*`). `FsLocalStore` encodes every `peer_key` deterministically as lowercase hexadecimal bytes of its UTF-8 representation (`<peer_key_hex>.bin`), guaranteeing collision-free, cross-OS valid filenames across Windows, macOS, and Linux.

### 1.2 One Weft per Workspace (`2026-12-25`)

Each Weft keeps open documents in memory and replaces whole files when it saves, so two on one workspace would each undo the other's edits. `AppState` therefore takes `WorkspaceLock::acquire(root_dir)` before it reads anything, and holds it until it ends. The lock is the operating system's, on an open `in-use.lock`: it goes away with the process, also after a crash, so a leftover file means nothing. A second Weft gets `WeftError::WorkspaceInUse`; the desktop app does not come that far, because a second start only brings the first window to the front.

### 1.3 Damaged Files (`2026-12-25`)

| File | What Weft does |
|---|---|
| `doc.automerge`, `changes.log` | Leaves the document out of the list, says how many are missing, and changes none of its files. The others open as usual. |
| `last_seen.json` | Reads it as absent: the document counts as not reviewed here. A head in it that the document does not have is skipped, so more shows as unreviewed, never less. |
| `local_profile.json` | Renames it to `local_profile.damaged.json` and asks for a name again. |
| `live/rooms.json` | Renames it to `rooms.damaged.json` and starts with no sessions. One that cannot be read just then, or an `identity.key` like that, is an error instead: replacing either would break the invite codes already given out. |

Some malformed bytes make Automerge panic instead of returning an error. Opening a document, importing an archive and receiving a sync message each contain that and return an error (`ArchiveDecodeError`, `ProtocolError`); after a bad sync message the document is rebuilt from what it held before. An archive is read only up to 256 MiB.

### 1.4 A Workspace of a Newer Weft (`2026-12-25`)

`WorkspaceLock::acquire` also reads `format`. A higher number than its own `WORKSPACE_FORMAT` gives `WeftError::WorkspaceTooNew` before anything else is read or written, and the app says that a newer Weft is needed. A folder without the file counts as `1` and gets it. The number goes up only when an older Weft could damage what a newer one wrote.

---

## 2. Atomic Write Protocol, Windows NTFS Safety & Flush Ordering (`NFR-004`, `NFR-009`)

### 2.1 Atomic Temp-File + `sync_all` + Close-Before-Rename Protocol

Every `LocalStore` write except the change log's (§2.4) (`save_doc_bytes`, `save_doc_actor`, `save_last_seen`, `save_sync_state`, `save_local_profile`) and desktop `.weft` export executes a strict 8-step sequence:

1. **Ensure Directory:** `std::fs::create_dir_all(parent_dir)`.
2. **Create Same-Directory Temp File:** Open `<target_name>.tmp.<pid>.<atomic_counter>` inside the exact same directory (ensuring rename stays on one filesystem volume) using `OpenOptions::new().write(true).create_new(true)`.
3. **Write Full Payload:** Call `file.write_all(bytes)`.
4. **Physical Sync:** Call `file.sync_all()` to flush both data bytes and file length metadata to durable storage. On any error in steps (2)–(4) (such as disk full `ENOSPC` or permission denied `EACCES`), close and best-effort delete the temp file, leave the prior committed target file untouched, and return `Err(WeftError::PersistenceError { operation, detail })` (`UC-015`, `AC-014`).
5. **Explicit Handle Closure (Mandatory for Windows NTFS):** Drop/close the `std::fs::File` handle **before** calling `rename` (`drop(file)`). Windows NTFS refuses `rename` (`ERROR_SHARING_VIOLATION` / `AccessDenied`) while an open handle exists on either source temp file or target.
6. **Atomic Replace:** Call `std::fs::rename(&tmp_path, &final_path)`. On Windows, if an antivirus scanner or search indexer briefly holds a transient handle (`PermissionDenied`), perform a short bounded retry loop (e.g., up to 5 attempts with 5–20 ms backoff); if replacement still fails, delete `&tmp_path` best-effort and return `PersistenceError`, leaving `<final_path>` intact.
7. **Unix Directory Sync:** Under `#[cfg(unix)]`, open `parent_dir` and invoke `dir.sync_all()` to make the directory entry update durable across sudden power loss.
8. **Startup Temp Sweep (`UC-011` `7a`):** On `FsLocalStore::new` and `list_document_ids`, ignore and best-effort remove stale `*.tmp.*` files left behind by crashed prior processes, and any `docs/*.deleting.*` directory left by an interrupted delete (§2.3).

### 2.2 Strict Multi-Artifact Flush Ordering (`doc.automerge` -> `sync_state` -> `last_seen.json`)

Whenever a workflow persists multiple dependent artifacts (`step_sync_receive`, `finish_sync_session`, `import_weft`), `WeftService` enforces strict dependency ordering ([[ADR-0005-Local-Persistence-and-Crash-Recovery]] §3) while single-document rationale commits (`add_rationale_checkpoint`) flush Stage 1 (`doc.automerge`) immediately after updating `checkpoint_baselines`:

```mermaid
flowchart TD
  START["Trigger: Sync Round / Session Finish / Import / Mark Reviewed"] --> S1
  S1["Stage 1: atomic_write doc.automerge (AutoCommit::save)"] -->|"Success"| S2
  S1 -->|"I/O Error"| F1["Abort before Stage 2: Prior doc, sync_state, last_seen intact -> PersistenceError"]
  S2["Stage 2: atomic_write sync_states/peer_key_hex.bin (sync::State::encode)"] -->|"Success"| S3
  S2 -->|"Crash or I/O Error"| F2["Safe Recovery: doc.automerge persisted; older sync_state resyncs idempotently"]
  S3["Stage 3: atomic_write last_seen.json (Only on first-join converge, import, or mark_reviewed)"] -->|"Success"| DONE["All artifacts durable and consistent"]
  S3 -->|"Crash or I/O Error"| F3["Conservative Safe State: doc + sync_state intact; unreviewed changes stay visible"]
```

*Figure 1: Strict three-stage persistence flush pipeline (`doc.automerge` -> `sync_state` -> `last_seen.json`) ensuring crashes between stages never produce `InvalidHeads` pointers or silently skipped unreviewed changes (`FR-014`, `FR-020`, `NFR-004`).*

- **Before Stage 1, the first time a document is saved:** its `actor` ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6). A crash in between leaves a folder with only that file, which is not listed, and the next copy to arrive replaces it. The other way round, a copy could be left without its actor and be edited as the profile's.
- **Debounced Auto-Commit Flush (`FR-011`, `UC-010`):** Local mutations update `WeftDocument` in memory immediately; the desktop's `Saver` (`apps/desktop/src-tauri/src/saver.rs`) triggers `WeftDocument::flush_commit()` + Stage 1 (`save_doc_bytes`) after an idle debounce window (600 ms), tries again every 3 s while a document cannot be written, tells the window which ones those are (`weft://save-state`), and **immediately** before `add_rationale_checkpoint`, `open_outbound_sync_session`, `open_inbound_sync_session`, `export_weft`, or clean shutdown (`ADR-0004` §1).
- **Corrupted `sync_states/<peer_key_hex>.bin` Recovery (`UC-014` `7b`):** If `sync::State::decode` returns an error on load, `WeftService` emits a redacted warning (`doc_id`, sanitized `peer_key`), discards the corrupt cache, and initializes `sync::State::new()` without touching `doc.automerge` or `last_seen.json`.

### 2.3 Local Document Delete (`FR-034`, Stage 6d)

`WeftService::delete_document(doc_id)` ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §3–§4) removes a document from this computer only. Under the service lock it unshares the document, commits and saves pending edits (so a failed delete loses nothing), calls `LocalStore::delete_document`, and only then drops the in-memory document, checkpoint baseline and `synced` marker. If the store call fails, the document stays and its previous share flag is restored.

`FsLocalStore::delete_document` uses one directory rename as its commit point:

1. Under the store write lock, wait for a running flush and close the change log (Windows does not rename a directory with an open file in it), then rename `docs/<doc_id>/` to `docs/<doc_id>.deleting.<pid>.<counter>/` with the same bounded Windows `PermissionDenied` retry as file renames (§2.1 step 6). `list_document_ids` only accepts bare UUID directory names, and `load_doc_bytes(doc_id)` finds nothing, so the document is gone for every reader from here on.
2. Under `#[cfg(unix)]`, sync `docs/` so the rename is durable.
3. Best-effort `remove_dir_all` of the renamed directory (`doc.automerge`, `changes.log`, `last_seen.json` for every local user, every `sync_states/*.bin`). A leftover is removed by the §2.1 step 8 sweep.

| Interruption point | State after restart |
|---|---|
| Before step 1 | Document fully present and loadable; pending edits already saved. |
| After step 1, before or during step 3 | Document absent; leftover `*.deleting.*` directory swept on next start or listing. |
| After step 3 | Document absent; nothing to sweep. |

Deleting an absent document at store level succeeds. `InMemoryStore::delete_document` removes the bytes, every `last_seen` entry and every `sync_state` entry for the id. Verified by `crates/weft-core/tests/document_lifecycle_tests.rs` (`TEST-052`).

### 2.4 Change Log (`changes.log`, Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]] §9)

An edit must be on disk before a collaborator receives it, and rewriting `doc.automerge` for every tenth of a second of typing would be too slow. `LocalStore::append_doc_changes(doc_id, changes)` adds encoded Automerge changes to `docs/<doc_id>/changes.log` instead, and `LocalStore::flush_doc_changes(doc_id)` waits until they survive a power loss.

| Bytes | Field |
|---|---|
| 4 | `WFL1` |
| 8 | Id of the `doc.automerge` this log extends: FNV-1a 64 of its first 64 bytes and its length. Automerge begins a saved document with a checksum of the rest, so a different document gets a different id |
| 4 + 8 + n, repeated | One record: length of the changes (unsigned big-endian, not zero), their FNV-1a 64, the changes |

- **Write:** `WeftService::log_unsaved_edits` runs before every sync message is generated and on `commit_live`. If a local edit is not on disk, it appends everything since the last write as one record. The file stays open between appends.
- **Flush:** `LiveNode`'s link writers and `ServiceSyncSession::generate_next_message` call `flush_doc_changes` before a message leaves, without the service lock. On Windows this also flushes a `doc.automerge` that was replaced since the last flush, because a rename there is not durable by itself; on Unix the directory sync of §2.1 does that.
- **Read:** `load_doc_bytes` returns `doc.automerge` followed by the logged changes, which `AutoCommit::load` accepts as one document. Reading stops at the first record that is cut short or fails its checksum, and the next append writes over it. Such a record was never sent, because sending waits for the flush.
- **Reset:** `save_doc_bytes` empties the log after its rename. A crash in between leaves a log with the previous document's id. It is ignored, as the new document holds its changes. So is a log left behind when another build rewrote the document.
- **Failure:** an append or flush that fails returns `PersistenceError`, and nothing is sent.

| Interruption point | State after restart |
|---|---|
| Before the append | The edit is lost here, and no one has it. |
| After the append, before the flush | Kept if only Weft crashed. After a power loss it may be gone, and no one has it. |
| After the flush, sent or not | Kept, and the copies still sync. |
| Between the rename and emptying the log | Kept in `doc.automerge`; the log is ignored. |

Verified by the unit tests in `crates/weft-core/src/change_log.rs`, `crates/weft-core/tests/live_crash_tests.rs` (`TEST-060`) and `crates/weft-sync/tests/live_tests.rs` (`TEST-061`). They simulate crashes by dropping the service and damaging files; no test cuts the power.

---

## 3. Portable `.weft` Archive Schema v1 & `last_seen` Stripping Policy (`FR-031`)

`WeftService::export_weft(&mut self, doc_id, include_local_last_seen)` (delegating to `WeftDocument::export_weft(&mut self, ...)`, which takes `&mut self` for `AutoCommit::save(&mut self)` and `heads(&mut self)` per [[Data-Model]] §2) produces a UTF-8 JSON envelope (`.weft`):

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

| Field / Mode | Behavior & Validation | Rationale & Traceability |
|---|---|---|
| **Peer Export (`include_local_last_seen = false`, Default)** | Sets `optional_local_last_seen_heads: null`, stripping the exporter's personal review frontier completely. | Prevents private review state from leaking to peers (`FR-012`, `UC-033`). |
| **Personal Backup (`include_local_last_seen = true`)** | Populates `optional_local_last_seen_heads: Some(["<hex>", ...])` from local `last_seen.json`. | Restores exact unreviewed frontier on personal backup recovery (`UC-034`). |
| **Format & Version Validation (`import_weft`)** | Requires `"format" == "weft-archive"` (else `ArchiveDecodeError`) and `"schema_version" == 1` (else `UnsupportedArchiveVersion { found, supported: 1 }`). | Rejects malformed or future-version archives cleanly before touching disk (`AC-031`). |
| **In-Memory Decode & Duplicate Guard** | Decodes `doc_id`, base64 bytes, `AutoCommit::load(&bytes)`, and validates any embedded `optional_local_last_seen_heads` hashes via `validate_heads` **before** calling `LocalStore`. If `load_doc_bytes(&doc_id)` returns `Some(_)`, aborts with `Err(WeftError::DocumentAlreadyExists(doc_id))`. | Prevents silent overwrite of existing workspace edits (`UC-034` `7b`). |
| **Import Flush & Initial Frontier** | Gives the copy a new `ActorId` (`2026-12-22`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6), flushes `actor` and `doc.automerge` first, then writes `last_seen.json`: restores embedded `optional_local_last_seen_heads` if `Some`, or initializes `last_seen_heads = loaded_doc.heads()` if `None` (`FR-024` first-join policy). | Ensures clean peer onboarding without 100s of false unread adds (`AC-024`, `AC-031`). |

---

## 4. Direct LAN WebSocket Protocol Framing (`crates/weft-sync`, `ADR-0008`)

`LanSyncClient` and `LanSyncServer<S>` communicate over TCP/WebSocket at `ws://<host>:<port>/weft/v1` using `tokio-tungstenite 0.30.0` (`[SRC-22]`):

Since `2026-12-25` the desktop app listens only once a document is shared or discovery is turned on (`AppState::listen`), and then until it closes. The server answers a request that carries an `Origin` header with `403`: browsers always send one and Weft never does, so a web page cannot reach a shared document through the browser of someone on the network. It serves 32 connections at a time and drops more; a failed accept is tried again after 100 ms instead of ending the listener.

### 4.1 Message Envelope (`Message::Text` Control JSON + `Message::Binary` Sync Payloads)

Control messages serialize as UTF-8 `Message::Text` frames tagged by `"type"`; Automerge sync rounds travel as raw `Message::Binary` frames (`automerge::sync::Message::encode()`):

| Frame Type | WebSocket Kind | JSON / Binary Payload | Direction & Semantics |
|---|---|---|---|
| `CatalogRequest` | `Text` (JSON) | `{ "type": "CatalogRequest" }` | Client -> Server: requests list of documents shared in this LAN session (`FR-018`). |
| `CatalogResponse` | `Text` (JSON) | `{ "type": "CatalogResponse", "shared_docs": [SharedDocSummary...] }` | Server -> Client: returns strictly `WeftService::shared_doc_summaries()` (`FR-018`, `AC-018`). |
| `SyncStart` | `Text` (JSON) | `{ "type": "SyncStart", "doc_id": "<uuid>" }` | Client -> Server: initiates `sync::State` session for `doc_id`. |
| `SyncAck` | `Text` (JSON) | `{ "type": "SyncAck", "accepted": bool, "reason": string\|null }` | Server -> Client: `accepted: true` if `is_doc_shared(doc_id)` passes `open_inbound_sync_session`; else `false` (`"document not shared"`). |
| Automerge Sync Frame | `Binary` | Raw `automerge::sync::Message::encode()` bytes | Sent whenever `generate_next_message()` returns `Some(bytes)` (`is_converged() == false`, `FR-019`). |
| `SyncTurnIdle` | `Text` (JSON) | `{ "type": "SyncTurnIdle" }` | Explicit turn-end signal emitted when `generate_next_message()` returns `None` (`is_converged() == true`) while `!peer_quiescent`, preventing socket stalls when one side finishes sending before the other. |
| `SyncEnd` | `Text` (JSON) | `{ "type": "SyncEnd", "converged": bool }` | Emitted with `converged: true` once **mutual quiescence** holds (`peer_quiescent && handler.is_converged()`), or `converged: false` on graceful abort. |
| `SyncError` | `Text` (JSON) | `{ "type": "SyncError", "code": string, "message": string }` | Reports protocol/storage fault cleanly before closing stream (`WeftError::ProtocolError`). |

### 4.2 Turn-Taking Quiescence, Timeouts & Error Mapping

- **Deterministic Alternating-Turn Loop (Zero Deadlock):** Both `LanSyncClient` and `LanSyncServer` maintain a transport-level `peer_quiescent: bool` (initialized `false`; reset to `false` on incoming `Message::Binary` or outbound `Message::Binary`, and set to `true` on incoming `SyncTurnIdle`). Every half-turn emits exactly one frame: `Message::Binary` when `generate_next_message()` yields `Some(bytes)`, `SyncTurnIdle` when `None` and `!peer_quiescent`, or `SyncEnd { converged: true }` when `None` and `peer_quiescent && handler.is_converged()`. Upon `SyncEnd`, `handler.finalize(converged)?` returns `Vec<String>` final `heads`, which `LanSyncClient` writes into `SyncSessionOutcome::new_heads`. Thus neither peer ever stalls awaiting a suppressed response ([[Synchronization-Design]] §2.2).
- **Connection Timeout (`LanSyncClient::new(connect_timeout_ms)`):** Wraps TCP connect + WebSocket handshake in `tokio::time::timeout`. Refused or timed-out hosts map to `Err(WeftError::PeerUnreachable { endpoint, detail })` (`FR-013`, `AC-013`), and `sync_with_peer` / `ServiceSyncSession::Drop` evicts any pre-payload `empty_for_sync` document from `active_docs`.
- **Mid-Stream Disconnect & Frame Limits:** Unexpected stream closure, read timeout, or `SyncError` mid-exchange triggers `handler.finalize(false)` (retaining persisted partial `doc.automerge` and `sync::State`, or evicting pre-payload `empty_for_sync` entries) and returns `Err(WeftError::TransportInterrupted { endpoint, partial_state_saved, detail })` (`FR-020`). Defensive maximum WebSocket frame/message sizing prevents malformed peers from exhausting RAM (`ProtocolError`).
- **Zero Lock Across `.await`:** Both `LanSyncClient` (`exchange_sync_messages`) and `LanSyncServer` (`run_accept_loop`) interact with `WeftService` exclusively through synchronous `SyncRoundHandler` / `shared_doc_summaries(&mut self)` / `open_inbound_sync_session` methods ([[Synchronization-Design]] §1).

---

## 5. Optional `mdns-sd 0.22.1` Service Advertisement (`FR-017`, `ASM-05`)

`MdnsDiscovery` (`crates/weft-sync`, `[SRC-23]`) provides zero-configuration subnet peer listing as an **optional convenience layer** on top of mandatory manual `IP:port` connectivity (`FR-016`):

- **Service Type & TXT Metadata:** Advertises `_weft._tcp.local.` with instance name derived from sanitized `display_name` (or fallback host label), bound port (`listen_port`), and lightweight TXT record (`version=1`). Never advertises unshared document lists or private content over UDP multicast (`FR-018`, `NFR-010`).
- **Lifecycle (`new_enabled` / `new_disabled` / `snapshot_peers` / `shutdown`):**
  - `MdnsDiscovery::new_enabled(instance_name, listen_port)`: starts `mdns_sd::ServiceDaemon`, registers `_weft._tcp.local.`, and spawns a browse listener maintaining an in-memory map of `DiscoveredPeer { instance_name, address: PeerAddress }` (ignoring self-advertisements and pruned/expired entries).
  - `MdnsDiscovery::new_disabled()` (or fallback when multicast socket creation fails on restricted VMs/OSes per `ASM-05`): stores `daemon: None`; `snapshot_peers()` returns `vec![]` cleanly without errors or UI lockups.
  - `MdnsDiscovery::shutdown(&mut self)`: takes `self.daemon.take()`, unregisters the local service advertisement cleanly, and invokes `ServiceDaemon::shutdown()` when `daemon` is `Some` (no-op when `None`), allowing `AppState::mdns: Mutex<MdnsDiscovery>` to shut down cleanly in place on `toggle_mdns(false)` or Tauri app exit (`ADR-0008` §2).

---

## 6. Privacy-Safe Diagnostics & Cross-Platform Verification Matrix (`NFR-009`, `NFR-010`)

To enforce `NFR-010` (`AC-042`) across both adapters:

| Component | Allowed in Default Logs | Prohibited in Default Logs |
|---|---|---|
| `FsLocalStore` | Operation name (`save_doc_bytes`, `save_sync_state`, `save_last_seen`), `DocumentId`, byte length, sanitized `peer_key_hex` prefix, `WeftError` variant | Raw Automerge binary dump, node `title`/`body`, rationale `note`, `display_name`, raw `LocalUserId` |
| `LiveNode` / `LiveHub` (Stage 6f) | `DocumentId`, short endpoint id, path kind, link counts, frame kinds and byte lengths, `WeftError` code | Invite codes, room secrets, the identity key, titles, bodies, notes and display names |
| `LanSyncClient` / `LanSyncServer` / `MdnsDiscovery` | Target `IP:port`, `DocumentId`, round count, bytes sent/received, `converged` boolean, `WeftError` code | Document `title` strings (`SharedDocSummary.title`), `Message::Binary` payload bytes, actor `display_name` |

Cross-platform verification targets (`Windows`, `macOS`, `Linux` per `NFR-009`, `AC-041`) cover: (a) Windows NTFS open-handle closure and transient lock retries on `atomic_write`, (b) `peer_key_hex` filename validity across all three filesystems, and (c) manual `IP:port` WebSocket sync when host firewalls block UDP port `5353` multicast (`ASM-05`).

---

## 7. Live Collaboration Files and Wire Framing (Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]])

### 7.1 Local files

- `live/identity.key`, `live/port` and `live/rooms.json` (§1) are written like every other file (§2.1); §1.3 says what happens when one cannot be read. `rooms.json` holds the room secret of each live or stopped session in plain form: confidentiality at rest relies on the OS account, as for every other workspace file (`NFR-013`, [[Known-Limitations]]).
- `rooms.json` records carry `live` (resumed at the next start), `invited_by` (endpoint id and name of who gave the code) and `expired` (that code was replaced) since `2026-12-22`; a record without them loads as a live session started here. A record is removed when its document is deleted.
- A live document's bytes and its links' `sync::State`s use the ordinary `docs/<doc_id>/` files. Live commits go to the change log every 100 ms, before they are sent (§2.4), and the whole document is written once a second when it changed. A crash of Weft loses about the last tenth of a second of typing; a power loss may take the last few seconds when no one was linked. Neither can lose an edit that a collaborator received.
- A join stages the document in memory and writes nothing until `complete_live_join`; a failed or refused join leaves no `docs/<doc_id>/` directory.
- `.weft` export is unchanged and never includes live secrets or `live/` files.

### 7.2 Wire framing (`weft/live/1`)

Each link is one QUIC bidirectional stream on an iroh connection negotiated with ALPN `weft/live/1`. A frame is:

| Bytes | Field |
|---|---|
| 4 | Length of kind + body, unsigned big-endian; non-zero and at most the LAN protocol's maximum message size |
| 1 | Kind: `0x01` Hello, `0x02` Welcome, `0x03` Reject, `0x10` Sync, `0x11` Heads, `0x20` Presence, `0x21` Activity, `0x22` Members, `0x30` Bye |
| n | Body: raw Automerge sync message bytes for `Sync`; nothing or one reason byte for `Bye`; JSON for every other kind |

`Hello` carries the wire version, document id, the sender's card (name, Automerge actor) and its room proof; `Welcome` answers with the acceptor's proof and card and the other members' addresses. The proof is `BLAKE3-keyed(secret, role || EKM)` over keying material exported from the connection's TLS session (label `weft-live/1 room proof`, context the document id). `Reject` carries a reason; two are part of the protocol, "this document is not live here" and "the invite is not valid", and the desktop words them for the user. `Bye` has no body when the sender stopped live or closed Weft, and the single byte `0x01` when it uses another invite code now; builds from before `2026-12-22` send no body and ignore one. A frame of the wrong size, an unknown kind or malformed JSON is a `ProtocolError` and closes the link.

### 7.3 Addressing and relays

Endpoints are addressed by their public key. iroh's minimal preset is used, so no address is published to a lookup service; addresses travel inside invites, `Welcome` and `Members` frames. With the default relay mode, a connection can start through n0's public relays and moves to a direct path when hole punching succeeds; the people panel reports the path in use (`FR-042`). Tests disable relays.
