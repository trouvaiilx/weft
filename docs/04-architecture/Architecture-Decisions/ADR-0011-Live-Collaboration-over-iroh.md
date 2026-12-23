---
title: "ADR-0011: Opt-In Live Collaboration over iroh (LAN and Internet), Invites, Presence and Base-Aware Writes"
status: Proposed
created: 2026-12-21
updated: 2026-12-23
tags:
  - weft
  - stage-6
  - stage-6f
  - architecture
  - adr
  - sync
  - live-collaboration
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0005-Local-Persistence-and-Crash-Recovery]]"
  - "[[ADR-0006-Identity-Attribution-and-Automerge-Author]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0013-Clashing-Edits]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Synchronization-Design]]"
  - "[[Persistence-and-Transport]]"
  - "[[Identity-and-Attribution]]"
  - "[[Component-Design]]"
  - "[[Known-Limitations]]"
  - "[[Usability-Study-Plan]]"
  - "[[2026-12-09-weft-design]]"
  - "[[2026-12-21-stage-6f-live-collaboration]]"
---

# ADR-0011: Opt-In Live Collaboration over iroh (LAN and Internet), Invites, Presence and Base-Aware Writes

## Status

`Proposed` — User decisions of `2026-12-21` for Stage 6f ([[2026-12-21-stage-6f-live-collaboration]]); realizes `FR-037`..`FR-046` and `NFR-013`..`NFR-015` ([[Functional-Requirements]], [[Non-Functional-Requirements]]). Amends, by dated amendment, the spec's non-goals on relays, access control and presence and its on-demand sync cadence ([[2026-12-09-weft-design]] §2.2, §5.7a; [[Scope-and-Boundaries]] §3.2). On-demand LAN sync ([[ADR-0008-LAN-Transport-and-Frontend-Stack]]) is unchanged. Amended `2026-12-22` after the user's first test with another person: §7 (leaving, returning and replaced codes), §8 (faults inside a live step) and §9 (edits are on disk before they are sent).

---

## Context & Problem

Through Stage 6e, Weft synchronized only when someone pressed Sync in the LAN Sync dialog: the initiating peer pulled a document over a WebSocket on the local network (`/weft/v1`, [[Synchronization-Design]]). The user asked for real-time collaboration of 3–10+ people across different networks, keeping Weft offline-first and keeping data on each person's computer, with live cursors, presence and notices. They also reported a bug: when two people edited at the same time, each one's changes did not appear in the other's review digest until they fetched the catalog and synced by hand.

Reading the code gave three root causes for that bug:

1. **Sync is pull-only and on demand.** Nothing moves until someone presses Sync, so "simultaneous" work stays apart by design.
2. **The responding peer's window is never told.** When Peer A syncs with Peer B, Peer B's `LanSyncServer` merges and persists A's changes in `weft-core`, but nothing told B's webview. B's outline and digest kept showing the old snapshot until B did something that reloads the workspace, which in practice was fetching the catalog and syncing back.
3. **A stale editor could undo a merged change.** The editor sent the whole section body on each save. If A's change to a section was merged while B had that section open, B's next keystroke sent B's older copy plus the keystroke, and `weft-core` turned the difference into deletions of A's text.

The questions were: which transport reaches peers across NATs without a server Weft would have to run; how a room is joined without accounts; how changes flow among 3–10+ people with low latency and little traffic; how carets survive concurrent edits; how this coexists with the on-demand sync the usability study depends on; and how each root cause is fixed.

---

## Decision Drivers

- **Offline-first and local ownership (`OBJ-3`, `NFR-003`, `NFR-010`):** every document stays a complete local Automerge file; live is an add-on that can disappear at any moment without loss.
- **No server Weft must run:** the spec excludes cloud backends; anything on the internet must be optional and must not see document contents.
- **Latency, bandwidth, CPU and memory (`NFR-014`, `NFR-015`):** the user made performance the top priority. Typing must reach others in well under a second, idle rooms must be quiet, and the UI must not re-render per keystroke per person.
- **Security without accounts (`NFR-013`):** only invited people may connect, without introducing logins.
- **Core/UI separation (`NFR-008`):** `weft-core` stays free of networking; the frontend never holds an Automerge document.
- **Study integrity (`NFR-012`, `OQ-05`):** the Review vs Silent-Merge comparison must still be runnable on on-demand sync.

---

## Alternatives Considered

### Transport

| Option | Verdict |
|---|---|
| **Extend the LAN WebSocket with push** | Fixes the LAN case only; cannot cross NATs, and the user asked for different networks. |
| **A Weft-run WebSocket relay or sync server** (e.g. an Automerge repo sync server) | Works everywhere but makes Weft depend on a server it must operate, which the spec rules out, and the server sees every change unless end-to-end encryption is added on top. |
| **WebRTC data channels** | NAT traversal, but needs a signalling server and STUN/TURN, and Rust WebRTC stacks are heavy. |
| **libp2p** | Capable, but a large stack with more moving parts (multiple transports, DHT) than a 3–10 person room needs. |
| **iroh (selected)** | QUIC connections addressed by public key, with hole punching and an encrypted relay fallback (`[SRC-34]`). Connections are end-to-end encrypted (TLS 1.3 inside QUIC), so relays forward ciphertext only. One crate (`iroh` `1.7.0`, MIT OR Apache-2.0), works on LAN, direct internet and relay paths with the same code. |

### Topology

A **star** through the inviter makes the inviter a single point of failure and doubles latency. **Gossip** (e.g. epidemic broadcast) suits hundreds of peers but adds delay and redundant traffic for 3–10. A **full mesh** of direct links gives one hop for every change; at 10 people that is 45 links, each idle most of the time. Selected: full mesh, with pull-based healing for pairs that cannot connect.

### Access

Accounts are excluded by the spec. An **open room** (anyone who learns the address can join) is unsafe over the internet. Selected: an **invite code** carrying a random 256-bit secret, required on the LAN and the internet alike.

### Cadence

Turning on push sync for every document would change what the usability study measures. Selected: **live is opt-in per document** ("Go live"); on-demand sync stays exactly as it was.

---

## Decision

### 1. Opt-in live documents (`FR-037`, `FR-046`)

- A document is live only after its owner chooses **Go live** (title bar or document menu) or someone **joins** it from an invite. Nothing touches the network before that: the `LiveNode` (one iroh endpoint per installation) is created lazily on the first Go live or join.
- Live works in both study modes; editing, carets and presence are identical in Review and SilentMerge, and only Review shows the digest.
- **Stop live** closes the room; the document stays local and can still be synced on demand. Going live again continues the same session (§7). Deleting a document stops it first and drops its session.
- Live state survives restarts: `<workspace>/live/identity.key` (the iroh secret key, 32 bytes), `live/port` (the UDP port last bound, so invite addresses stay valid), and `live/rooms.json` (for each live or stopped session: document id, room secret, title, the members' last addresses, who gave the code, whether it was live, and whether its code was replaced). Rooms that were live resume at startup.

### 2. Invites and the room proof (`FR-038`, `NFR-013`)

- An invite is `weft:` followed by base64 of a versioned JSON object: document id, room secret (hex), title, inviter name and the inviter's iroh address (endpoint id plus any relay URL and direct addresses). It is at most 8 KiB.
- Reading an invite (`preview_invite`) is local; nothing is contacted until Join.
- Before any document byte flows, both ends of a link prove they hold the secret: each sends `BLAKE3-keyed(secret, role || EKM)`, where EKM is TLS keying material exported from that QUIC connection (`[SRC-36]` §7.5; keyed BLAKE3, `[SRC-35]`) (label `weft-live/1 room proof`, context the document id) and the role byte differs for opener and acceptor. The proof is bound to the encrypted session, so it cannot be replayed on another connection or reflected back. A wrong proof gets `Reject` and the joiner's staged copy is removed.
- **New invite** replaces the secret: earlier codes stop working and existing links are closed until people rejoin with the new code.
- An invite made on this computer is refused when joined here.
- **Addressing:** endpoints use iroh's minimal preset. Addresses travel only inside invites and `Members` frames, so nothing is published to iroh's address-lookup DNS; the identity key and preferred port are kept so an invite stays valid across restarts.

### 3. Engine (`FR-037`, `FR-039`, `NFR-014`, `NFR-015`)

- **Wire:** ALPN `weft/live/1`. One QUIC bidirectional stream per (peer, document). A frame is a 4-byte big-endian length, a 1-byte kind and a body (raw Automerge sync bytes for `Sync`, JSON otherwise): `Hello` `0x01`, `Welcome` `0x02`, `Reject` `0x03`, `Sync` `0x10`, `Heads` `0x11`, `Presence` `0x20`, `Activity` `0x21`, `Members` `0x22`, `Bye` `0x30`. Frames are capped at the LAN protocol's maximum message size.
- **Mesh:** `Welcome` and `Members` frames tell each peer who else is in the room; the peer with the lower endpoint id dials. A duplicate link between the same pair keeps the one whose initiator id is smaller. Lost links are redialled every 5 s; people who left are tried again every 30 s (§7).
- **Sync:** each link keeps an Automerge `sync::State`. A local change is sent to every link at once. A peer answers only on the link a message came from; it does not forward. Instead, 1.2 s after a remote change it announces its heads (`Heads`), and every 5 s it announces them again; a peer that lacks those heads clears its in-flight marker and pulls. This heals pairs that cannot connect directly, without multiplying traffic by room size.
- **Joining:** the joiner stages an empty document, syncs from the inviter until in sync, then `complete_live_join` makes it a normal local document (failure or timeout after 30 s removes the staged copy).
- **Costs:** the desktop commits typing to Automerge every 100 ms and appends it to a small change log (§9); once a second, and only if the document changed, the room writes the whole document with its links' sync states. Events to the UI are coalesced per room every 33 ms. The `weft-core` service mutex is held only for single synchronous Automerge steps, never across network I/O.
- **Paths:** iroh picks the path. The UI reports **Local network** (private or loopback address), **Direct** (public address) or **Relay**, and the round-trip time. With the default relay mode, iroh's public relays are used only to start connections and when no direct path works; `LiveRelay::Disabled` (tests) uses direct paths only.

### 4. Base-aware body writes (`FR-044`)

- `edit_node_body_blocks` takes an optional `base`: the body the editor's content came from. `weft-core` merges three ways (`merge_body_blocks(base, current, new)`). A body is compared as a sequence of units (a header per block, then each character with its marks); each side's edit is the one range left after trimming the common prefix and suffix, which is what a keystroke, paste or format command produces. The merge keeps everything collaborators added, applies the user's deletions only to units still there, and places the user's insertion where it was made (after the collaborator's when both landed on one spot). It is deterministic. *Amended `2026-12-23` ([[ADR-0013-Clashing-Edits]] §6):* a word that both replaced, or a number, is not mixed letter by letter; both words stay side by side, and a word changed inside text the other person removed stays whole. The merged body is returned when it differs from what was sent, and the editor shows it.
- The app sends the editor's base with the first save of a burst and the last body sent with each later save, because that is what `weft-core` holds plus collaborators' changes. A body arriving from outside is applied to the editor whenever no save is in flight; during a save it waits for the save to settle.

### 5. Presence (`FR-040`..`FR-042`)

- Presence is where each person is: section, field (title or body), selection anchor and head, and whether they are typing. The desktop sends it at most every 50 ms and only when it changed; the engine sends at most every 40 ms. Typing lasts 1.5 s after the last keystroke.
- **Body carets** travel as Automerge cursors, so a caret stays on the same character when others insert text before it; **title carets** travel as UTF-16 offsets. Each receiver resolves them against its own copy.
- Carets are ProseMirror decorations (body) or an overlay (title): never document content, never in undo history. A caret shows the person's first name in a colour derived from their Automerge actor, the same on every computer, and fades to 40% opacity (its label further) 4 s after the person's last move or keystroke.
- The outline shows a dot per person on their section (rolled up to the nearest visible ancestor when collapsed) that pulses while they type. **Follow** keeps the editor on the followed person's section and their caret in view, until the user picks a section or types.
- The title bar shows the people here (avatars and a count, including you). Its panel lists each person's path, round-trip time and typing/idle state, the number of this computer's edits no one has confirmed yet, Invite and Stop live.
- Activity notices: joined, left, lost connection, changed the invite code, and saved a checkpoint (with its note). They pause on hover, and the checkpoint note itself arrives in each collaborator's digest because the checkpoint is a document change (`FR-043`).

### 6. Refreshing the open document (`FR-039`, `FR-045`)

- On a live change (`doc_changed`), the app fetches only the outline (`get_projected_tree`, one request at a time); the review digest is recomputed once changes settle for 600 ms, and only in Review mode; the document list (review badges) 1.5 s after. A tree fetched across a full refresh or a save is fetched again rather than applied.
- On-demand sync: the desktop's `EventBridge` now listens to the LAN server's diagnostics and emits `weft://sync-applied` when an **inbound** session changed a document; the app reloads the workspace if that document is open, else the document list. This fixes root cause 2 for people who never go live.

### 7. Leaving, returning and replaced codes (`FR-038`, `FR-042`, `FR-046`; `2026-12-22`)

The first version treated every ended link alike: whoever stopped live showed as "Reconnecting…" to the others for good, and stopping dropped the room's secret, so going live again made a new code that no one had, and a guest who went live again was handed a code of their own. The user's report asked for the opposite: stopping concerns only the person who stops, the same code keeps working, and a code that no longer works says so.

- **Leaving is said, not guessed.** Stopping live or closing Weft sends `Bye`, and the member disappears from everyone's list at once. Closing the app waits up to 500 ms for goodbyes to leave. A link that ends without `Bye` is a lost connection: the member shows as reconnecting for up to 2 minutes, then is treated as gone. Members who are gone are not passed on in `Welcome` and `Members` frames.
- **A stopped session is remembered** with its secret, members and who gave the code. Going live again reopens it and dials everyone met in it; whichever side returns last makes the connection. A session started here keeps this installation's code; one joined from an invite keeps the inviter's. The invite dialog opens only for a new session, or one no one has joined yet.
- **A replaced code is detected, then said.** `Bye` carries a reason when the sender moved to another code (New invite, or joining with a different code), and a peer on another code answers a hello with `Reject` "the invite is not valid", distinct from "this document is not live here". When it is the inviter's code that was replaced, the user gets a notice; once no one is left on the old code for 2 s, the room closes, is remembered as expired, and the UI says the code no longer works, with **Enter new code** and **Use my own code**. People still on the old code are not cut off from each other.
- **Joining asks first.** Someone must accept the code before a room opens, so a code that does not work leaves nothing behind and does not disturb a session on another code. If the inviter does not answer within a second, others met with the same code are asked too.
- **Compatibility:** `Bye` with no body still means "stopped" and older builds ignore the reason byte; a `rooms.json` from an earlier build loads with every room live. The wire version is unchanged.

### 8. Faults inside a live step (`2026-12-22`)

The live pump resolves collaborators' carets through Automerge cursors. Automerge `0.12.0` compares a fast and a slow lookup in builds with debug assertions, and that self-check fails for a cursor on a deleted character at the end of a text: pressing Enter in a list above another person's caret was enough. The panic happened while the pump held the `weft-core` service mutex, so the mutex was poisoned and every later save failed with "Internal workspace lock failed" until a restart.

- **Cause removed:** the workspace builds Automerge without debug assertions in the `dev` and `test` profiles too (release builds never had the check), and `resolve_body_cursor` treats a panic inside the lookup as "no caret", because a cursor pointing into another section's body panics in every build.
- **No lasting damage from any panic:** all users of the shared service take it through `WeftService::lock_shared`. After a panic it rebuilds each open document from its own bytes, or reloads it from disk if that fails, marks it to be written, and clears the poison, so later saves work.

### 9. Edits are on disk before they are sent (`2026-12-22`)

As first built, an edit went out to collaborators at once and reached this computer's disk with the next once-a-second write. Automerge numbers each change per actor, and a computer's copy of a document keeps its actor across restarts ([[Identity-and-Attribution]] §1). If Weft or the computer went down in between, collaborators held change N and this computer did not; the next edit made here became another change N, and from then on every exchange between the two copies failed with `duplicate seq N found for actor …`. Nothing repaired it. On-demand LAN sync had the same gap for typing done while a sync ran, and so did the reload from disk after a panic (§8).

| Option | Verdict |
|---|---|
| **Write the whole document before every send** | Correct, but rewrites and flushes the whole file up to ten times a second while someone types, and the cost grows with the document. |
| **Send only what the once-a-second write has saved** | Correct and simple, but everyone would see typing up to a second late, and latency is the user's first priority (`NFR-014`). |
| **A new actor id for every run** | A lost edit could no longer clash, but attribution would have to join many actors per person, and every document would gather one per start. |
| **Append each edit to a change log, and send it after that (selected)** | Writes about as many bytes as were typed. Typing never waits for the disk; only the send does. |

- **The log** is `docs/<doc_id>/changes.log` ([[Persistence-and-Transport]] §2.4). Before a message for a collaborator is generated, live or on demand, `WeftService` appends every change that is not on disk yet. Collaborators' unsaved changes are included when a local edit follows them: Automerge sets a change aside, without an error, while one it was made on is missing. Changes that were only received are not logged, since whoever sent them can send them again.
- **Then the disk is flushed, then the message leaves.** The append happens under the service lock and is enough for a crash of Weft. The flush, which makes it safe from a power loss, takes longer, so the link's writer does it, outside the lock and once for all links.
- **If the log cannot be written, nothing is sent.** Typing goes on in memory, and sending resumes by itself after a write succeeds.
- **Every reader sees the log:** `load_doc_bytes` returns the document followed by its logged changes, so opening, listing and the reload after a panic all include them.
- **Not covered:** documents that had split before this change stay split; [[Known-Limitations]] §18 says how to repair one. Deleting a document and bringing back an older copy had the same effect by another route, fixed in [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6.

---

## Consequences

**Positive**

- The reported bug is gone on both paths: live documents push changes within the room, and on-demand sync now refreshes the receiving peer.
- No Weft-operated server; documents never leave the participants' computers except as end-to-end encrypted sync traffic.
- Latency is one QUIC hop on the best path; idle rooms send a heads announcement every 5 s per link; UI work per keystroke is one coalesced event and one outline fetch.
- Concurrent edits in the same section merge instead of overwriting.
- A crash or power loss at any moment leaves a document that still syncs, and loses less typing than before (§9).

**Negative / Risks** (see [[Known-Limitations]], `RISK-15`..`RISK-18`)

- iroh's public relays (run by n0) see endpoint ids, IP addresses and traffic volume, though not content. Networks that block UDP fall back to the relay; networks that block both cannot go live.
- Possession of an invite is the only access check: anyone who obtains a code can join until it is reset. Names stay self-asserted.
- Full mesh grows as n·(n−1)/2 links; above about 10 people the link count and presence fan-out grow quickly.
- `rooms.json` holds room secrets in plain form on the local disk, protected only by the user's account; since `2026-12-22` that includes stopped sessions, until the document is deleted.
- Each edit now waits for a disk flush before it leaves, which adds a few milliseconds on an SSD and more on a slow disk. An older build ignores a change log it finds, so going back to one after a crash brings the fault of §9 back.
- A replaced code can only be recognized by reaching the person who gave it. While they are off live, a guest waits on the old code without being told.
- Cross-network behaviour (NAT traversal, relay fallback) is verified by design and by iroh, not by Weft's automated tests, which run on loopback with relays disabled.

---

## Verification Plan

- `weft-core`: live sync API, `merge_body_blocks`, carets on deleted and foreign text, and saves after a panic; crashes simulated right after an edit was sent, on the real file store, live and during an on-demand sync; a change log that is torn, left over, from another version or not writable (`TEST-060`).
- `weft-sync`: two- and three-peer rooms on loopback: join, edits both ways, mesh from one invite, wrong secret, presence through concurrent edits, checkpoint notes, reset invite; stop and go live again as host and as guest, across a restart, with a replaced code, and with others still on it; an edit that waits for a slow disk while typing goes on, and a crash before the document was written (`TEST-061`).
- Desktop commands: go live, preview, join, typing reaching the peer in under 600 ms, stale-base merge, presence, checkpoint activity, restart resuming the same id, secret and address; stop, restart and go live again; replaced code; closing the app; a panic that leaves the workspace usable; inbound LAN sync event (`TEST-062`).
- Frontend: store, presence throttling, identity, caret mapping, remote carets and idle fade, title bar and panel, outline dots, follow, live refresh, notices, Go live and invite, merged save (`TEST-063`..`TEST-066`).
- Manual: two computers on one LAN and on different networks; recorded in [[Development-Log]] when done. Latency and traffic targets of `NFR-014`/`NFR-015` are measured in Stage 7 ([[Performance-Evaluation]]).
