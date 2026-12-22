---
title: Synchronization Design
status: Proposed
created: 2026-12-09
updated: 2026-12-22
tags:
  - weft
  - stage-3
  - architecture
  - synchronization
  - lan
  - automerge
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
  - "[[Data-Model]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Persistence-and-Transport]]"
---

# Synchronization Design

> **Status:** `Proposed` (Defines Weft's lock-free-over-I/O peer synchronization orchestration, session lifecycle, catalog exchange, interrupted-transfer recovery, and future auto-sync extensibility per [[Component-Design]], [[ADR-0005-Local-Persistence-and-Crash-Recovery]], and [[ADR-0008-LAN-Transport-and-Frontend-Stack]].)

Weft provides **on-demand direct LAN peer-to-peer synchronization** (`FR-016`..`FR-020`) built directly over `automerge::sync::State` (`0.12.0`, `[SRC-17]`) without central servers, relay infrastructure, or pre-merge staging branches ([[Scope-and-Boundaries]] §1). Incoming changes converge immediately into the local CRDT document while personal `last_seen_heads` remains strictly untouched until explicit user review (`FR-024`, `FR-030`).

---

## 1. Lock-Free-Over-I/O Session Architecture (`Component-Design`)

To guarantee responsive offline-first authoring (`FR-013`, `AC-013`) and eliminate mutual-sync deadlocks when two peers synchronize simultaneously, `WeftService` and `weft-sync` enforce strict **lock-free-over-I/O** boundaries ([[Component-Design]] §2.4–§2.5, §3):

- **Short Synchronous Lock Boundary (`WeftService`):** `AppState::service` wraps `WeftService<FsLocalStore>` in `Arc<std::sync::Mutex<WeftService<FsLocalStore>>>`. All CRDT and `LocalStore` steps execute synchronously inside short lock acquisitions and **always drop `MutexGuard` before returning to async Tokio tasks**.
- **Session Handle (`ServiceSyncSession<S>`):** Both outbound (`WeftService::open_outbound_sync_session`) and inbound (`WeftService::open_inbound_sync_session`) sessions return a `ServiceSyncSession<S>` implementing `SyncRoundHandler`:
  - `generate_next_message(&mut self)`: briefly locks `service`, calls `WeftService::step_sync_generate(doc_id, &mut self.sync_state)`, sets `self.local_quiescent = msg.is_none()`, drops the lock, and returns `Option<Vec<u8>>`.
  - `receive_message(&mut self, msg_bytes: &[u8])`: briefly locks `service`, calls `WeftService::step_sync_receive(doc_id, &self.peer_key, &mut self.sync_state, msg_bytes)` (atomically flushing `doc.automerge` then `sync_state` to `LocalStore`), sets `self.received_any_payload = true` and `self.local_quiescent = false`, and drops the lock.
  - `is_converged(&self)`: returns `self.local_quiescent` — **local quiescence** (`true` when the latest `generate_next_message()` returned `None` with no subsequent `receive_message()`). `ServiceSyncSession` tracks local state only; transport drivers (`LanSyncClient` / `LanSyncServer`) combine `handler.is_converged()` with transport-tracked `peer_quiescent: bool` (updated by `Message::Binary` vs. `SyncTurnIdle` wire frames) to detect **mutual quiescence** and issue `SyncEnd { converged: true }`.
  - `finalize(&mut self, converged: bool) -> Result<Vec<String>, WeftError>`: briefly locks `service`, calls `WeftService::finish_sync_session(doc_id, &self.peer_key, &self.sync_state, self.is_initial_pull, self.received_any_payload, converged)`, marks `self.finalized = true`, and returns the document's final hex-encoded `heads` (`Vec<String>`, empty if a pre-payload initial pull was evicted) so `LanSyncClient` populates `SyncSessionOutcome::new_heads`. `ServiceSyncSession::Drop` ensures pre-payload cleanup runs even if a session is dropped before `finalize`.
- **Inbound Authorization Guard (`FR-018`):** `LanSyncServer` serves `CatalogRequest` frames purely via `WeftService::shared_doc_summaries()`, and validates every `SyncStart { doc_id }` via `WeftService::open_inbound_sync_session`, which checks `WeftService::is_doc_shared(doc_id)`. Unshared workspace documents are never advertised or synchronized (`AC-018`).

---

## 2. End-to-End Session Lifecycle (`discover -> catalog -> sync -> persist`)

```mermaid
sequenceDiagram
  autonumber
  actor User as ACT-1 (Local User)
  participant UI as React UI and Tauri IPC
  participant SVC as WeftService (Arc Mutex)
  participant CLI as LanSyncClient (weft-sync)
  participant SRV as LanSyncServer (Peer ACT-2)
  participant PSVC as Peer WeftService
  participant DISK as LocalStore (ACT-3)

  opt Optional mDNS Discovery (FR-017)
    UI->>CLI: list_discovered_peers()
    CLI-->>UI: DiscoveredPeer list (display label, IP:port)
  end

  User->>UI: Select peer or enter IP:port (FR-016)
  UI->>CLI: fetch_peer_catalog(peer)
  CLI->>SRV: WS Connect + CatalogRequest (JSON)
  SRV->>PSVC: Lock briefly -> shared_doc_summaries()
  PSVC-->>SRV: SharedDocSummary list (Shared Docs Only)
  SRV-->>CLI: CatalogResponse (JSON)
  CLI-->>UI: Display peer shared catalog (FR-018)

  User->>UI: Trigger Sync on doc_id (FR-019)
  UI->>SVC: WeftService::sync_with_peer(&service, &client, peer, peer_key, doc_id)
  SVC->>SVC: open_outbound_sync_session (flush local commits, load doc or empty_for_sync, load sync_state)
  Note over SVC: MutexGuard dropped before network I/O

  SVC->>CLI: exchange_sync_messages(peer, doc_id, &mut session)
  CLI->>SRV: WS Connect + SyncStart (doc_id)
  SRV->>PSVC: open_inbound_sync_session (check is_doc_shared)
  PSVC-->>SRV: ServiceSyncSession or Unshared Rejection
  SRV-->>CLI: SyncAck (accepted: true)

  loop Bidirectional sync::State Rounds (Max 128 Rounds, peer_quiescent starts false)
    CLI->>SVC: session.generate_next_message() -> short lock -> step_sync_generate
    alt Outbound sync::Message bytes present (is_converged false)
      CLI->>SRV: Message::Binary (encoded sync::Message)
      SRV->>PSVC: session.receive_message() -> step_sync_receive (peer_quiescent false)
      PSVC->>DISK: Flush doc.automerge then sync_state
    else Local quiescent and not peer_quiescent
      CLI->>SRV: SyncTurnIdle (Text JSON)
    else Mutual quiescence (peer_quiescent and handler.is_converged)
      CLI->>SRV: SyncEnd (converged true)
    end

    opt Session not terminated by SyncEnd
      SRV->>PSVC: session.generate_next_message()
      alt Peer sync::Message bytes present
        SRV-->>CLI: Message::Binary (encoded sync::Message)
        CLI->>SVC: session.receive_message() -> step_sync_receive (peer_quiescent false)
        SVC->>DISK: Flush doc.automerge then sync_state
      else Server quiescent and client sent Binary
        SRV-->>CLI: SyncTurnIdle (Text JSON)
      else Mutual quiescence (client SyncTurnIdle and server is_converged)
        SRV-->>CLI: SyncEnd (converged true)
      end
    end
  end

  Note over CLI,SRV: Upon SyncEnd (converged true), both sides finalize
  CLI->>SVC: session.finalize(true) -> finish_sync_session
  SRV->>PSVC: session.finalize(true) -> finish_sync_session
  SVC->>DISK: Save final sync_state (+ init last_seen_heads if initial pull)
  CLI-->>UI: SyncSessionOutcome -> refresh WorkspaceSnapshot
```

*Figure 1: Complete lock-free-over-I/O synchronization sequence showing optional mDNS discovery, shared-only catalog filtering (`FR-018`), explicit `SyncTurnIdle` / `Message::Binary` alternating turns, mutual-quiescence `SyncEnd` termination, atomic per-round persistence, and initial-pull `last_seen_heads` initialization (`FR-024`).*

### 2.1 Session State Machine

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> DiscoveringOrConnecting : fetch_peer_catalog / sync_with_peer
  DiscoveringOrConnecting --> PeerUnreachableOrRejected : TCP/WS timeout or refused (FR-013)
  DiscoveringOrConnecting --> CatalogExchanging : CatalogRequest
  CatalogExchanging --> Idle : CatalogResponse delivered
  DiscoveringOrConnecting --> NegotiatingSyncSession : SyncStart (doc_id)
  NegotiatingSyncSession --> PeerUnreachableOrRejected : SyncAck (accepted false) or ProtocolError
  NegotiatingSyncSession --> ExchangingRounds : SyncAck (accepted true, peer_quiescent = false)
  ExchangingRounds --> PersistingProgress : Receive Message::Binary
  PersistingProgress --> ExchangingRounds : Flush doc.automerge then sync_state OK (peer_quiescent = false)
  ExchangingRounds --> ExchangingRounds : Receive or send SyncTurnIdle (peer_quiescent = true)
  PersistingProgress --> InterruptedPartialSaved : LocalStore PersistenceError
  ExchangingRounds --> InterruptedPartialSaved : Socket drop / timeout / max rounds exceeded (FR-020)
  ExchangingRounds --> Converged : Mutual quiescence (peer_quiescent and handler.is_converged) emits SyncEnd (converged true)
  Converged --> Idle : finalize(true) persists sync_state (+ init last_seen on first pull)
  InterruptedPartialSaved --> Idle : finalize(false) keeps partial doc + sync_state (or evicts pre-payload empty_for_sync), returns TransportInterrupted
  PeerUnreachableOrRejected --> Idle : Non-blocking error banner, pre-payload cleanup, local edits untouched
```

*Figure 2: Sync session lifecycle state machine highlighting non-blocking unreachable-peer termination (`FR-013`), explicit `SyncTurnIdle` turn handoffs, and incremental partial-progress preservation across mid-stream disconnects (`FR-020`).*

### 2.2 Alternating-Turn Wire Protocol & Mutual Quiescence Invariant

To guarantee that neither peer stalls awaiting a suppressed frame when one side finishes before the other, `LanSyncClient` and `LanSyncServer` enforce a **strict one-frame-per-turn half-duplex protocol** ([[Persistence-and-Transport]] §4.1):

1. **Transport State (`peer_quiescent: bool`):** Both client and server start the round loop with `peer_quiescent = false`.
2. **Sender Turn Decision:**
   - Call `handler.generate_next_message()?`.
   - If `Some(bytes)`: reset `peer_quiescent = false` and send `Message::Binary(bytes)`.
   - If `None` (so `handler.is_converged() == true`):
     - If `!peer_quiescent`: send `SyncTurnIdle` (`Text` JSON) so the peer immediately receives its turn rather than blocking on socket read.
     - If `peer_quiescent`: **both peers produced `None` back-to-back with zero intervening `Binary` frames** — send `SyncEnd { converged: true }`, call `handler.finalize(true)?`, and exit cleanly.
3. **Receiver Frame Dispatch:**
   - `Message::Binary(bytes)`: invoke `handler.receive_message(&bytes)?` (clearing `local_quiescent = false`), set `peer_quiescent = false`, and execute own turn.
   - `SyncTurnIdle`: set `peer_quiescent = true` and execute own turn.
   - `SyncEnd { converged }`: invoke `handler.finalize(converged)?` and exit cleanly.
   - `SyncError` / socket drop / read timeout: invoke `handler.finalize(false)?` and surface `WeftError::TransportInterrupted` (or `ProtocolError`).

This guarantees deadlock-free convergence in all cases: (a) already-synced peers (`Client SyncTurnIdle` -> `Server SyncEnd { converged: true }`), (b) server-only edits (`Client SyncTurnIdle` -> `Server Binary` -> ... -> `SyncEnd`), (c) client-only edits where the server finishes immediately (`Client Binary` -> `Server SyncTurnIdle` -> `Client SyncEnd { converged: true }`), and (d) multi-round bidirectional divergence.

---

## 3. Initial Document Pull vs. Incremental Merge Semantics (`FR-018`, `FR-024`)

`open_outbound_sync_session` handles two distinct starting conditions cleanly:

1. **First-Time Pull (`doc_id` absent from `LocalStore`):**
   - `WeftService` initializes an in-memory `WeftDocument::empty_for_sync(doc_id, ActorId::random())` (a new actor for every copy that arrives since `2026-12-22`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6; with empty `AutoCommit` so it creates zero conflicting genesis root `ObjId`s per [[Data-Model]] §2) and starts with a fresh `automerge::sync::State::new()`.
   - Because `store.load_last_seen(&doc_id, &local_user_id)` is `None`, `is_initial_pull` is set to `true`.
   - `ServiceSyncSession` tracks `received_any_payload: bool` (`false` initially; flipped to `true` once `step_sync_receive` applies at least one `Message::Binary` payload). If the connection fails or is rejected *before* any `Message::Binary` payload is received (`is_initial_pull && !received_any_payload`), `finish_sync_session` removes `doc_id` from `WeftService::active_docs` without touching disk; if `exchange_sync_messages` returns `Err(...)` before `finalize` runs (for example, TCP connect timeout or `SyncAck { accepted: false }`), `WeftService::sync_with_peer` explicitly invokes cleanup (`finish_sync_session(..., converged = false)` if `!session.finalized`) and `ServiceSyncSession::Drop` acts as a backup guard so no phantom `empty_for_sync` document remains in `active_docs`.
   - Once the initial pull receives frames and reaches convergence (`converged == true`), `finish_sync_session` writes `last_seen_heads = current_heads` as Stage 3 of the atomic flush sequence (`doc.automerge` -> `sync_state` -> `last_seen.json`) per [[ADR-0005-Local-Persistence-and-Crash-Recovery]] §3 and initializes `checkpoint_baselines[doc_id] = current_heads`. Thus the joining user opens the document in `ReviewState::Synced` with zero false historical backlog (`AC-024`), while full document history remains inspectable on demand (`FR-024`).
   - If an initial pull drops mid-transfer (`converged == false`) after partial changes were saved, `last_seen_heads` stays uninitialized (`None`); on subsequent reconnection and convergence, `store.load_last_seen` is still `None`, so `finish_sync_session` sets `last_seen_heads = current_heads` cleanly upon full initial convergence.
2. **Subsequent Incremental Sync (`doc_id` already exists locally):**
   - `WeftService` ensures `doc_id` is loaded in `active_docs`, flushes any pending uncommitted local mutations (`flush_commit()` + `save_doc_bytes`), and loads `sync_states/<peer_key>.bin` if present (decoding with `automerge::sync::State::decode`).
   - `is_initial_pull` is `false` whenever `load_last_seen` is already `Some(_)`.
   - Upon completion (whether `converged == true` or interrupted), `last_seen_heads` is **never** modified (`FR-024`, `FR-030`). Remote changes merged into `doc.automerge` immediately transition `ReviewState` to `Unreviewed` when any remote or multi-author change exists between `last_seen_heads` and `current_heads` (`FR-025`).

### 3.1 Renamed and Deleted Documents (Stage 6d, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]])

- **Rename travels like any edit:** `rename_document` commits a `root.title` write under the local `ActorId`; it syncs through the same `sync::State` rounds, and concurrent renames converge to one Automerge last-writer-wins title on every replica (`FR-033`, `NFR-001`). Catalogs (`SharedDocSummary.title`) show the renamed title.
- **Delete is local and needs no protocol change:** `delete_document` first removes the document from `session_shared`, so a later inbound `SyncStart` is refused with `"document not shared"`. An in-flight session for the document fails with `DocumentNotFound` on its next step once the document leaves `active_docs`, and `finish_sync_session` returns early without writing, so a delete is never undone by a late round (`FR-034`).
- **Re-sync after delete is a fresh join:** choosing Sync on that document in a peer's catalog later finds no local bytes and no `last_seen`, so it runs as a first-time pull (item 1 above) and opens in `ReviewState::Synced` with full history. No deletion list is kept and `crates/weft-sync` is unchanged. The copy may be older than the one deleted here, so it is edited under a new actor and never reuses a change number others already have (`2026-12-22`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6). Joining live and importing work the same way.

---

## 4. Interrupted-Transfer Recovery, Convergence Termination & Fault Cases

### 4.1 Per-Round Atomic Checkpoint (`FR-020`, `NFR-004`)

Every inbound `sync::Message` applied inside `step_sync_receive` flushes in strict dependency order (detailed in [[Persistence-and-Transport]] §2):

1. Decode binary frame via `automerge::sync::Message::decode(msg_bytes)` (invalid payloads return `Err(WeftError::ProtocolError(...))` without mutating document state).
2. Apply to `WeftDocument` via `doc.receive_sync_message(&mut sync_state, decoded)`.
3. Persist `doc.automerge` via `store.save_doc_bytes(&doc_id, &doc.save())`.
4. Persist `sync_state` via `store.save_sync_state(&doc_id, peer_key, &sync_state.encode())`.

Edits typed while a session runs are appended to the document's change log before the message that carries them is generated, and flushed before it is sent ([[Persistence-and-Transport]] §2.4, `2026-12-22`).

If a socket drops on round $k > 0$:
- Rounds $1 \dots k-1$ are already durably committed in `doc.automerge` and `sync_states/<peer_key>.bin`.
- `LanSyncClient` invokes `handler.finalize(false)` and returns `Err(WeftError::TransportInterrupted { endpoint, partial_state_saved: k > 1, detail })`.
- On the next sync session with the same `peer_key`, both peers exchange bloom filters / shared heads starting from the persisted `sync::State`, sending only the delta heads still missing (`AC-020`, `AC-036`).

### 4.2 Corrupted `sync::State` Cache Recovery (`UC-014` `7b`)

If `automerge::sync::State::decode(&bytes)` fails when loading `sync_states/<peer_key>.bin` during `open_outbound_sync_session` or `open_inbound_sync_session`:
- `WeftService` logs a redacted diagnostic (`doc_id`, sanitized `peer_key`, error code — zero document text per `NFR-010`), discards the corrupted cache in memory, and falls back to `automerge::sync::State::new()`.
- `doc.automerge` and `last_seen.json` remain untouched, and Automerge's content-addressed `sync::State::new()` handshake converges cleanly without duplicating changes.

### 4.3 Convergence Termination & Non-Blocking Timeouts (`FR-013`)

- **Connect Timeout (`LanSyncClient::new(connect_timeout_ms)`):** TCP connect and WebSocket upgrade are wrapped in explicit `tokio::time::timeout`. Refused or unreachable addresses return `Err(WeftError::PeerUnreachable { endpoint, detail })` promptly while local editing continues uninterrupted (`AC-013`).
- **Round & Frame Bounds:** Each exchange loop enforces an idle frame timeout and a hard round ceiling (`MAX_SYNC_ROUNDS = 128`, matching the bounded round loop validated in `spikes/move-tree-spike/` without fabricating general multi-round message counts). Exceeding the bound invokes `finalize(false)` and surfaces `WeftError::TransportInterrupted` rather than spinning indefinitely.
- **Unshared / Missing Document Rejection:** If the remote server rejects `SyncStart` via `SyncAck { accepted: false, reason }`, `LanSyncClient` returns `Err(WeftError::ProtocolError(reason))` cleanly without modifying local files.

---

## 5. On-Demand Sync Cadence & Future Auto-Sync Extensibility (`FR-019`)

Weft deliberately triggers synchronization **on demand** upon explicit `ACT-1` action (`UC-020`):
- Eliminates mid-typing merge churn while collaborating locally (`[SRC-15]`, [[2026-12-09-weft-design]] §5.3).
- Ensures identical experimental conditions between `StudyMode::Review` and `StudyMode::SilentMerge` (`FR-031`, `NFR-012`).

**Extensibility Path for Future Automatic Sync:** Because all sync coordination passes through `WeftService::sync_with_peer(&Arc<Mutex<Self>>, &dyn SyncTransport, peer, peer_key, doc_id)` without holding locks across network I/O, a future background scheduler (e.g., periodic timer or mDNS peer-arrival listener in `apps/desktop/src-tauri`) can invoke `sync_with_peer` for session-shared documents **with zero changes to `WeftDocument`, `SyncRoundHandler`, `LocalStore`, or the `last_seen_heads` review state machine**. Because `sync_with_peer` never advances `last_seen_heads` on already-joined documents, even automatic background sync preserves every incoming peer edit inside the user's `Unreviewed` catch-up digest.

*Amendment (`2026-12-21`, Stage 6f):* the on-demand cadence above is unchanged and remains the study condition. Automatic sync arrived as an opt-in **live** mode per document (§6), built on the same `sync::State` exchange through new `weft-core` steps rather than repeated `sync_with_peer` sessions, because a session per keystroke would re-handshake on every change. As predicted, live sync never advances `last_seen_heads`, so every collaborator's change still lands in the `Unreviewed` digest.

  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

## 6. Live Sync over iroh (Stage 6f, [[ADR-0011-Live-Collaboration-over-iroh]])

### 6.1 Why the digest did not update (the reported bug)

The user reported that when two people changed a shared document at the same time, neither saw the other's changes in the review digest until they fetched the catalog and synced by hand. Three causes, found in the code:

1. **On demand only:** nothing moves until someone presses Sync (§5), so "simultaneous" work stays apart by design.
2. **The responder's window was never told:** when Peer A synced with Peer B, B's `LanSyncServer` merged and persisted A's changes, but no event reached B's webview, so B kept showing its old snapshot until B reloaded by syncing back.
3. **A stale editor could undo a merged change:** the editor saved whole bodies, so B's next keystroke in a section A had changed sent B's old copy plus the keystroke, and `weft-core` turned the difference into deletions of A's text.

Fixes: live documents push changes (§6.2–§6.4); the desktop `EventBridge` now turns the LAN server's "inbound session merged changes" diagnostic into a `weft://sync-applied` event, and the app reloads that document (`FR-045`); body saves carry the editor's base and are merged three ways in `weft-core` (`FR-044`, [[ADR-0011-Live-Collaboration-over-iroh]] §4).

### 6.2 Rooms and links

```mermaid
flowchart LR
  subgraph A["Peer A (inviter)"]
    AE["iroh Endpoint (one per installation)"]
    AR["Room: doc D, secret S"]
  end
  subgraph B["Peer B"]
    BE["iroh Endpoint"]
    BR["Room: doc D"]
  end
  subgraph C["Peer C"]
    CE["iroh Endpoint"]
    CR["Room: doc D"]
  end
  AR <-->|"link: QUIC bi stream, sync::State per link"| BR
  AR <-->|"link"| CR
  BR <-->|"link (dialled after Members frame)"| CR
  AE -.->|"LAN, direct internet, or encrypted relay"| BE
```

*Figure 3: A three-member room. Each pair of members keeps one link; iroh chooses the path for each connection.*

- A **room** exists per live document on each member. A **link** is one bidirectional QUIC stream to one other member for that document (ALPN `weft/live/1`), with its own Automerge `sync::State`.
- Joining: the joiner dials the inviter from the invite's address, both prove the secret, the inviter's `Welcome` lists the other members, and the joiner dials them (the lower endpoint id dials when both know each other). A duplicate link between one pair keeps the one whose initiator id is smaller.
- A lost link is redialled every 5 s from the members' last known addresses, which are also saved so a restart can reconnect.
- **Standing of a member without a link** (`2026-12-22`, [[ADR-0011-Live-Collaboration-over-iroh]] §7):

| Standing | How it comes about | Shown | Dialled |
|---|---|---|---|
| Expected back | The link ended without `Bye` | "Reconnecting…", for up to 2 min | Every 5–10 s |
| Away | `Bye`, `Reject` "not live here", more than 2 min without a link, or known only from a saved session | No | When the room opens, after 5 and 15 s, then every 30 s; and at once when another member reports them |
| On another code | `Bye` with the code-changed reason, or `Reject` "the invite is not valid" | No | No |

- **Going live again** reopens the saved session (same secret, same members, same inviter) and dials everyone in it, so the side that returns last connects both. If the inviter turns out to be on another code and no one is left on this one for 2 s, the room closes as expired and the user is told the code no longer works.

### 6.3 Edit propagation and catch-up

```mermaid
sequenceDiagram
  autonumber
  participant UI as A: editor
  participant H as A: LiveHub
  participant CORE as A: weft-core
  participant R as A: room
  participant B as B: room
  participant BU as B: webview
  UI->>H: edit (debounced IPC write)
  H->>CORE: commit_live (every 100 ms, appended to the change log)
  H->>R: local_change(doc)
  R->>R: live_generate per link, then flush the change log
  R->>B: Sync frame
  B->>B: live_receive, answer on the same link
  B-->>BU: doc_changed (coalesced, 33 ms)
  BU->>BU: get_projected_tree; digest after 600 ms quiet (Review only)
  Note over B: 1.2 s after a remote change, and every 5 s, announce heads to every link
```

*Figure 4: The path of one edit. Members never forward changes; a member missing something learns of it from a heads announcement and pulls it.*

- **No forwarding:** a change goes from its author to each link once. Each member answers only on the link a message arrived on. This keeps traffic proportional to links, not to links × members.
- **Heads announcements** heal everything else: after a remote merge (1.2 s) and every 5 s, a member sends its heads on every link; a receiver that lacks them clears the link's in-flight marker and generates a sync message, pulling what it misses. This covers members that cannot reach each other directly, and messages lost to a dropped link.
- **Persistence:** commits made while live are appended to the document's change log before they are sent, and a link's writer flushes it before a `Sync` frame leaves, so a crash cannot take back what a collaborator has ([[ADR-0011-Live-Collaboration-over-iroh]] §9); once a second, and only if the document changed, the room writes it together with its links' `sync::State`s (`persist_live`), through the same atomic writes as §4.1.
- **Review state:** live sync never touches `last_seen_heads`. Opening a joined document for the first time starts with nothing to review, as for a first pull (§3).

### 6.4 Presence and activity

Presence frames carry each member's section, field, selection and typing flag; body positions are Automerge cursors, so they survive concurrent inserts. A member sends at most every 40 ms and only the latest position. Activity frames announce checkpoints (with their note); joins and leaves come from link state. None of this is written to the document. The frontend coalesces engine events and re-renders only what changed ([[Component-Design]] §5.3).

### 6.5 Coexistence with on-demand sync

A live document can still be shared and synced on demand; both paths run the Automerge sync protocol on the same document, with separate `sync::State`s (per LAN peer key and per live link), so neither can confuse the other. Study tasks use on-demand sync with documents not live ([[Usability-Study-Plan]]).
