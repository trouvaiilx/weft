---
title: Known Limitations and Implementation Nuances
status: Active
created: 2026-12-10
updated: 2026-12-27
tags:
  - weft
  - stage-6
  - stage-6a
  - stage-6b
  - stage-6c
  - stage-6d
  - stage-6e
  - limitations
  - risk-notes
related:
  - "[[00-Home]]"
  - "[[Development-Log]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Identity-and-Attribution]]"
  - "[[Persistence-and-Transport]]"
  - "[[Synchronization-Design]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Performance-Evaluation]]"
  - "[[Diff-Accuracy-Evaluation]]"
  - "[[Evaluation-Results]]"
  - "[[Risk-Register]]"
  - "[[ADR-0008-LAN-Transport-and-Frontend-Stack]]"
  - "[[ADR-0013-Clashing-Edits]]"
  - "[[2026-12-10-stage-6a-weft-core-and-eval]]"
  - "[[2026-12-10-stage-6b-weft-sync]]"
  - "[[2026-12-10-stage-6c-desktop-app]]"
  - "[[2026-12-17-stage-6d-document-lifecycle]]"
  - "[[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[2026-12-21-stage-6e-prosemirror-editor]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[ADR-0012-Split-View-Panes]]"
---

# Known Limitations and Implementation Nuances

> **Status:** `Active` (**Stage 6a, Stage 6b & Stage 6c Observed Boundaries** — documents factual implementation boundaries, `automerge 0.12.0` API nuances, `weft-sync` LAN transport/discovery constraints, `apps/desktop` Tauri/UI verification scope, and remaining pre-Stage 7 evaluation gaps discovered during `weft-core`, `weft-eval`, `weft-sync`, and `weft-desktop` construction without altering [[Evaluation-Results]] `Pending Stage 7 Execution` status.)

---

## 1. Single-Installation `local_profile.json` & Multi-Profile Scoping

- **One Profile per Store Root (`Confirmed`):** `FsLocalStore` persists a single `local_profile.json` under its configured `root_dir`, binding one `LocalUserId` and one profile `ActorId` per installation root (`crates/weft-core/src/fs_store.rs`, `service.rs`). Supporting distinct user profiles on the same host requires separate `root_dir` storage directories.
- **Lazy Closed-Document Actor Propagation (`Confirmed`):** Calling `WeftService::set_local_profile` updates `local_profile.json` immediately while preserving `LocalUserId` and `ActorId`, and propagates `display_name` changes into currently open `active_docs` where that actor already participates. Closed documents stored on disk retain their prior `root.actors` entry until opened and mutated again (`ensure_actor_upserted` inside `mutate_doc`).
- **Solo-Edit Filter Knows Two Actors (`Confirmed`, `2026-12-22`):** `WeftService` passes the profile's actor and the current copy's to `WeftDocument::compute_digest` (`crates/weft-core/src/service.rs`, [[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6). It keeps no history of actors, so after a document has been deleted and brought back twice, edits made between the two returns can show up in one's own review.

---

## 2. Automerge `0.12.0` Commit Timestamp Resolution & `AUTOCOMMIT` Behavior

- **Second-Level `Change::timestamp()` Precision (`Confirmed`):** As verified in `crates/weft-core/src/attribution.rs` and `tests/attribution_tests.rs`, `automerge 0.12.0` `CommitOptions::with_time(...)` and `Change::timestamp()` store signed Unix **seconds**, whereas `CheckpointRecord::created_at_ms` and `ActorProfile` (`first_seen_ms`, `updated_at_ms`) store **milliseconds**. `add_rationale_checkpoint` passes `created_at_ms / 1000` to `CommitOptions::with_time(...)`, while preserving millisecond `created_at_ms` inside `root.checkpoints`. Commit-derived `ContributorInfo::latest_timestamp_ms` therefore has 1-second resolution (`change.timestamp().saturating_mul(1000)`), and debounced `AutoCommit::commit()` batches without explicit `with_time(...)` carry `timestamp <= 0` and yield `latest_timestamp_ms: None`.
- **Read-Only Projection Caching (`Confirmed`):** Because `AutoCommit::get_heads(&mut self)` closes open transactions, `WeftDocument::project_tree(&self, None)` relies on cached `last_committed_heads` combined with `ReadDoc::get` / `text` and `Transactable::pending_ops(&self)`. Any internal mutator that calls `AutoCommit::commit()` or `AutoCommit::set_actor(...)` while `pending_ops() > 0` closes an open transaction; `WeftDocument` synchronizes `last_committed_heads` on every commit/flush/sync boundary so `&self` projections stay accurate without prematurely flushing debounced edits.

---

## 3. Unauthenticated LAN Identity & Trust Boundaries (`ASM-02`, `NFR-007`)

- **Self-Asserted Metadata Without Cryptography (`Confirmed`):** Consistent with [[Scope-and-Boundaries]] and `ASM-02`, `display_name` values in `root.actors` and client-supplied timestamps (`created_at_ms`, `updated_at_ms`) are self-asserted over a trusted LAN without signatures, accounts, or access control.
- **Honest Fallback Ignoring `Change::author()` (`Confirmed`):** Commits authored by an `ActorId` absent from `root.actors` at `target_heads` always resolve to `"Unknown actor (<short-id>)"` (`is_unknown_actor: true`), deliberately ignoring opaque `Change::author()` bytes to prevent unattributed external metadata spoofing (`attribution_tests.rs`, `SC-F03`).

---

## 4. Scaling Observations at `2,000` Nodes (`compute_digest` & Per-Edit Projection)

- **Historical Snapshot `*_at` & Checkpoint `fork_at` Cost (`Confirmed`):** During Task 7 verification of the full 3x3 benchmark matrix in `--test` mode (`463.52s` total across all `81` benchmark checks including initial build), `compute_digest_tail` on `W_2000_*` (`2,000` live nodes, `100`–`10,000` changes) accounted for the majority of runtime. Code inspection of `crates/weft-core/src/diff.rs` and `projection.rs` confirms that `compute_digest_impl` performs per-node `ReadDoc::get_at` / `get_all_at` / `text_at` lookups across both `last_seen_heads` and `target_heads` and executes `changes_between_impl` (`AutoCommit::fork_at`) once per checkpoint in `match_checkpoints`.
- **`O(N)` Projection Validation on `WeftDocument` Mutators (`Confirmed`):** `WeftDocument::add_node`, `edit_node_body`, `rename_node`, `move_node`, and `reorder_node` invoke `self.project_tree(None)` per mutation to validate live node state and parent/sibling invariants, while `add_node` / `move_node` also scan `nodes` for `max_move_seq`. This preserves strict CRDT invariant checking during interactive edits, while `crates/weft-eval/src/workload.rs` uses a deterministic shadow-tree builder on `AutoCommit` to construct `W_2000_10000` fixtures briskly without changing `weft-core` semantics.
- **Stage 7 Attribution (`Pending`):** Exact `--release` per-cell CPU timings for all 9 matrix points (`W_50_100`..`W_2000_10000`) remain unmeasured until Stage 7 (`WBS-6.2`, `TEST-037`) and will determine empirically whether `ASM-01` (`< 2,000` nodes responsiveness) requires `fork_at`-based snapshot projection or checkpoint indexing optimizations.
- **The Document List No Longer Repeats Digests (`Confirmed`, `2026-12-25`):** every refresh used to open and compare every document. `WeftService::list_documents` now keeps the result: with `100` documents of `50` sections, `906 ms` the first time and `0.2 ms` after that (release build, developer machine, not a Stage 7 result). The first list after a start, and the digest of the document being edited, still cost what they did: about `1.8 s` for `2,000` sections and `10,000` changes, during which the window does not respond.

---

## 5. `core_benchmarks -- --test` Smoke Filtering vs. Full Stage 7 Sweep

- **Smoke-Mode Cell Subset (`Confirmed`):** Running `cargo bench -p weft-eval --bench core_benchmarks -- --test` without overrides selects a multi-axis smoke subset (`W_50_100`, `W_50_1000`, `W_500_100`) across all four benchmark groups (`project_tree_latest`, `compute_digest_tail`, `sync_state_in_memory`, `persistence_and_archive_cpu`) so smoke verification finishes briskly. Full `cargo bench -p weft-eval` (or setting `WEFT_BENCH_CELLS=all`) executes all 9 `3x3` matrix cells (`50/500/2000` × `100/1000/10000`).

---

## 6. Debug-Profile Verification & Pending Stage 7 Evaluation Scope

- **Pre-Stage 7 Debug-Profile Scope (`Confirmed`):** Stage 6a–6c `cargo test --workspace` suites (`86` Rust tests total across `weft-core`, `weft-desktop`, `weft-eval`, and `weft-sync`, including `256` default `proptest` cases), the `17` `apps/desktop` Vitest unit/integration tests, the Stage 6a `probe --nodes 50 --changes 100` smoke check (~`16.0 MiB` peak RSS), and the Stage 6b `lan_probe --nodes 50 --changes 100` loopback smoke check executed in debug (`dev`) / mocked JS builds; [[Evaluation-Results]] stays `Pending Stage 7 Execution` until full `--release` benchmarks, `>= 1,000`-case `proptest` campaigns, full Track B/C probes, and cross-OS two-host LAN runs execute in Stage 7.
- **Deferred Cross-OS Matrix & Human Usability Study (`Confirmed`):** While the `apps/desktop` Tauri v2 + React/TypeScript/Vite shell is now built and verified on Windows (`x86_64-pc-windows-msvc`), native macOS/Linux Tauri builds and heterogeneous multi-OS LAN interop (`TEST-041`, `NFR-009`), full `--release` performance sweeps (`TEST-037`), and ethics-approved human usability trials (`OQ-05`, `NFR-012`) remain pending Stage 7.

---

## 7. Ground-Truth Diff Corpus Scope (`SC-A01..SC-F04`)

- **Controlled Scenario Corpus (`Confirmed`):** The `1.0000` micro-F1 score reported by `diff_accuracy_eval` covers `24` author-designed ground-truth scenarios (`SC-A01..SC-F04`) modeling specified structural and ambiguity edge cases ([[Diff-Accuracy-Evaluation]]). It validates faithful conformance to `ADR-0007` rules on those scenarios rather than general accuracy on arbitrary unseen real-world multi-user documents, which Stage 7 empirical and usability evaluations will examine further.

---

## 8. Unauthenticated Plaintext LAN WebSocket Transport (`ws://`, `ASM-02`)

- **No TLS, Accounts, or Peer Authentication (`Confirmed`):** Consistent with [[Scope-and-Boundaries]], `ASM-02`, and [[Persistence-and-Transport]] §4, `LanSyncClient` (`crates/weft-sync/src/client.rs`) and `LanSyncServer` (`crates/weft-sync/src/server.rs`) communicate over plaintext `ws://<host>:<port>/weft/v1` without TLS (`wss://`), peer certificates, tokens, or access control lists. Any host able to reach the bound TCP port can send `CatalogRequest` (receiving `SharedDocSummary` UUIDs and titles for session-shared documents) or initiate `SyncStart` on shared documents.
- **Narrower Since `2026-12-25` (`Confirmed`):** the port is open only after the first share or discovery, web pages are refused, and connections are limited ([[Persistence-and-Transport]] §4). None of this authenticates a peer.

---

## 9. Server-Side `inbound:{ip}` `sync_state` Keying (`Confirmed`)

- **IP-Keyed Inbound Persistence Slots (`Confirmed`):** In `crates/weft-sync/src/server.rs`, accepted `SyncStart` sessions derive `peer_key = format!("inbound:{}", remote_addr.ip())`. Two distinct peer processes connecting from the same IP address (for example, co-located processes on `127.0.0.1` or hosts behind shared NAT) share a single server-side `sync_states/<peer_key_hex>.bin` slot, whereas a roaming peer whose LAN IP changes receives a new slot. Because Automerge `sync::State` falls back safely to head negotiation, correctness and convergence are preserved, though extra sync round-trips or bytes may occur when an inbound IP changes or collides.

---

## 10. Optional `MdnsDiscovery` Multicast Fallback & Address Ranking (`ASM-05`)

- **Graceful Degradation Under Multicast Restrictions (`Confirmed`):** `MdnsDiscovery::new_enabled` (`crates/weft-sync/src/mdns.rs`) creates an `mdns-sd 0.22.1` `ServiceDaemon` over `_weft._tcp.local.` advertising only sanitized DNS-SD labels and `TXT version=1`. When OS firewall rules, VM network isolation, or restricted host environments prevent daemon startup, registration, or browsing, `MdnsDiscovery::new_enabled` degrades to `daemon: None` (`is_enabled() == false`) and emits `SyncDiagnosticEvent::MdnsFallbackDisabled { error_code: "MulticastUnavailable" }`; direct manual `IP:port` WebSocket sync remains unaffected (`ASM-05`).
- **Deterministic Multi-Interface Address Selection (`Confirmed`):** `PeerRegistry::upsert_resolved` uses `select_preferred_ip`, ranking routable IPv4 ahead of routable IPv6, loopback, and link-local addresses while discarding unspecified, multicast, and broadcast IPs. On multi-homed hosts where an advertised non-link-local interface is firewalled from the caller, users fall back to entering a reachable `IP:port` manually.

---

## 11. WebSocket `Ping` Keepalive, Frame Bounds & Loopback `lan_probe` Scope

- **Passive `Ping` Flushing & Bounded Frame Limits (`Confirmed`):** `recv_ws_payload_inner` (`crates/weft-sync/src/session.rs`) responds to inbound WebSocket `Message::Ping` frames by flushing `tungstenite`'s queued `Pong` within `io_timeout` and ignoring `Pong` frames, without transmitting unsolicited active heartbeat `Ping` frames from Weft itself. Stalls are bounded by `connect_timeout_ms`, `io_timeout_ms` (`DEFAULT_IO_TIMEOUT_MS = 10_000` ms), `MAX_SYNC_ROUNDS = 128`, and `DEFAULT_MAX_MESSAGE_BYTES = 16 MiB` (`build_ws_config`); sync messages exceeding the configured cap are rejected with `WeftError::ProtocolError`.
- **Debug Loopback `lan_probe` vs. Stage 7 Track B Matrix (`Confirmed` / `Pending`):** The Stage 6b `lan_probe --nodes 50 --changes 100` smoke verification (`dev` profile) exercises only a single-machine `127.0.0.1` loopback `W_50_100` scenario; full `--release` Track B loopback scaling (`W_50_100`..`W_2000_10000`) and physical two-host LAN trials (`NFR-009`) remain pending Stage 7 in [[Evaluation-Results]].

---

## 12. Windows MSVC Desktop Verification vs. Cross-OS Matrix (`TEST-041`, `NFR-009`)

- **Windows MSVC Verified Only (`Confirmed`):** Stage 6c `weft-desktop` compilation (`apps/desktop/src-tauri`), `ipc_smoke_tests`, `pnpm --dir apps/desktop typecheck` / `test` / `build`, and `impeccable` Playwright preview captures ran exclusively on Windows (`x86_64-pc-windows-msvc`). Native macOS (`WKWebView`) and Linux (`WebKitGTK`) Tauri v2 builds, frameless window drag/chrome behavior, native `.weft` file dialog integration, and cross-OS physical LAN sync tests (`TEST-041`) remain pending Stage 7.
- **Since `2026-12-25`** packages are made for all three systems (§24).

---

## 13. Standalone Browser Preview Fixture (`window.__TAURI_INTERNALS__` Absent)

- **Preview Mock Isolated Outside Tauri Runtime (`Confirmed`):** In `apps/desktop/src/api/weftClient.ts`, `callCommand`, `pickExportPath`, `pickImportPath`, and window controls fall back to in-memory `apps/desktop/src/api/previewMock.ts` strictly when `window.__TAURI_INTERNALS__` is absent—used only for headless browser UI inspection (`vite preview` + `.impeccable/review/*.png` captures) and standalone browser preview. Inside Tauri (`__TAURI_INTERNALS__` present), all 25 IPC commands (Stage 6e count) delegate to `weft-desktop` (`weft-core` / `weft-sync`), and `previewMock.ts` is never used for empirical correctness, sync, or Stage 7 results.

---

## 14. Desktop `<workspace_root>` Storage Scoping & Session `StudyMode` (`FR-015`, `FR-031`)

- **Per-Installation `app_data_dir()/workspace` Scoping (`Confirmed`):** As wired in `apps/desktop/src-tauri/src/lib.rs`, `weft-desktop` persists `local_profile.json`, isolated document stores (`doc.automerge`, `sync_states/<peer_key_hex>.bin`), and private `last_seen/<local_user_id_hex>.json` inside a single `<app_data_dir>/workspace` directory (`FsLocalStore` root; see §1 above). Each device installation root therefore holds one local identity and one private `last_seen` frontier unless run against separate app-data roots.
- **Session-Local `StudyMode` Default & Debounce Reconciliation (`Confirmed`):** `AppState::study_mode` (`apps/desktop/src-tauri/src/state.rs`) initializes to `StudyMode::Review` on each desktop startup and toggles in memory via `set_study_mode` without disk persistence; usability-study facilitators (`TEST-044`) switch to `StudyMode::SilentMerge` in the Settings dialog (`Review` section, or search “study”) per counterbalanced block. On `edit_node_body`, `AppState::schedule_debounced_flush` arms a `600` ms per-document auto-commit timer while `apps/desktop/src/App.tsx` schedules a `700` ms (`AUTO_COMMIT_RECONCILE_DELAY_MS`) `get_workspace_snapshot` check to reconcile `"Auto-commit pending"` once `has_uncommitted_ops` clears (and structural mutations, document switches, sharing, export, or window shutdown flush immediately).

---

## 15. Document Rename & Delete (`Stage 6d — Confirmed`)

- **Status (`Confirmed`, user decision `2026-12-17`):** Through Stage 6c the desktop shell could create, open, import, export and share documents but not rename or delete one, because both need `weft-core` APIs that the Stage 6c freeze ruled out. The earlier plan to defer this past Stage 7 was replaced on `2026-12-17`: rename and delete were built as Stage 6d ([[2026-12-17-stage-6d-document-lifecycle]], `FR-033`, `FR-034`), before Stage 7, on `stage-6d-document-lifecycle` (not yet pushed or merged).
- **Decided behaviour ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]]):** a rename is a synced, attributed edit of `root.title` (last-writer-wins on concurrent renames) that peers see as a document-level review digest entry; a delete is local only (unshare, flush pending edits, atomic removal of every file), peers keep their copies, and choosing Sync on a deleted document from a peer's catalog later re-downloads it as a fresh join.
- **Confirmed `weft-core` boundaries (Task 2):**
  - A deleted document cannot be restored from this computer. The ways back are importing a `.weft` exported earlier or choosing Sync on it from a peer that still shares it.
  - A re-download after delete starts a fresh review frontier (`ReviewState::Synced`), so peer changes made before the re-download are not listed as unreviewed.
  - Until `2026-12-22`, a document that came back as an older copy (an earlier `.weft`, or from someone who was behind) stopped syncing once it was edited here (`duplicate seq N found for actor …`). A copy that arrives now gets an actor of its own ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6). A copy that came back under an earlier build keeps the old one, so if it may be missing edits, delete it once more and get it again before editing it. If it already refuses to sync, §18 says how to repair it.
  - Someone who created or edited a document, deleted it, got it back and edits it again is shown with a short id behind their name in that document from then on, for everyone, on their old and new edits. If they change their name later, the old edits keep the earlier one.
  - The same fault can still come from outside Weft: putting back an older backup of Weft's data folder, or using a copy of that folder on a second computer, lets two different edits get the same number. To move documents between computers, use Export and Import, LAN Sync or an invite.
  - Removing the renamed `docs/<id>.deleting.*` directory is best-effort. If Windows briefly holds a file in it, the directory stays on disk, invisible to the app, until the next start or document listing sweeps it.
  - Two people renaming at the same time keep both values in the CRDT; everyone sees the same deterministic winner until someone renames again.
- **Confirmed digest and desktop boundaries (Tasks 3–5):**
  - A document rename is reviewed against the reader's own review frontier, so its digest row runs from the title at their last `Mark reviewed` to the current title, and lists every author who wrote the title in that window, the reader included. Two authors in the window, or a title that did not survive (renamed and reverted, or lost to last-writer-wins), set the compound/conflict flag (the digest's `Conflict` pill).
  - A peer sees a rename only after syncing with someone who has it; an open LAN Sync catalog shows each peer's title as of the last fetch.
  - Deleting a document drops any of its body edits still waiting in the editor; nothing is saved for it afterwards, and late saves fail without an alert.
  - There is no Trash or undo. The confirmation offers `Export .weft first…`, and Cancel holds the initial focus.
  - The browser preview (`previewMock`) renames and deletes its seeded documents but does not recompute review digests, so its seeded document-rename row does not change when a title is edited there.
- The frozen Stage 6 code baseline was `86b547b`, Stage 6d's final code commit ([[Development-Log]] §7); `d65bdc2` had neither feature. The UX polish pass re-recorded it as `dc63a67` ([[Development-Log]] §8.2), the truncation tooltip fixes as `e5eb6a0` (§8.3), and the review digest list, checkpoint confirmation and pinned documents as `7a6ef26` (§8.4); all three keep both features and change only the frontend and the window configuration.

---

## 16. Desktop Display Preferences & Bundled Fonts (`Confirmed`)

- **Per-installation, UI-only preferences:** Theme (`weft.themePreference`) and display preferences (`weft.displayPreferences`: interface font, document font, document text size, zoom, motion, contrast, relaxed spacing, row-action visibility) live in the WebView's `localStorage` for the installation. They are never written to the workspace, documents or sync state, never travel over LAN, and do not affect `Review`/`SilentMerge` behaviour or any Stage 7 measurement. `index.html` applies them before first paint; zoom is applied once the WebView API is available (Tauri `Webview::setZoom`, capability `core:webview:allow-set-webview-zoom`; CSS `zoom` on `#root` in the browser preview only).
- **Bundled fonts are Latin subsets:** Inter, Literata, Atkinson Hyperlegible Next and OpenDyslexic ship as self-hosted Latin-subset WOFF2 files under `apps/desktop/public/fonts/` with their SIL OFL 1.1 licences, which **Settings → About** shows and `THIRD-PARTY-NOTICES.md` repeats. The files are Fontsource's, unchanged (compared by hash on `2026-12-23`). Text in other scripts falls back to the platform system font within the same stack. They are served from the app bundle, never a CDN, so `NFR-003` (offline availability) still holds; the default interface font remains the platform system font.
- **Panel widths and pinned documents are per installation too:** the sidebar and review digest widths (`weft.sidebarWidth`, `weft.drawerWidth`) and pinned documents (`weft.pinnedDocuments`, a list of document ids) follow the same rule: `localStorage` only, never in a `.weft` export or over LAN, so a document opened on another computer is not pinned there. A pin is dropped when the document is deleted in this app; ids of documents that are gone otherwise stay in the list harmlessly and are never shown.
- **The pane layout is per installation too:** open panes, their documents, sections, expanded rows and digests (`weft.panes`), and whether the sidebar is collapsed (`weft.sidebarCollapsed`), follow the same rule.
- **Droplet theme transition depends on View Transitions:** WebView2 (Chromium) supports it; a WebView without `document.startViewTransition` (older WebKitGTK/WKWebView) switches the theme instantly, as does reduced motion.

---

## 17. Rich Section Text (`Stage 6e — Planned`)

- **Status (`Proposed`, user decision `2026-12-21`):** the rich-text non-goal is amended ([[Scope-and-Boundaries]] §3.1) and Stage 6e is in progress ([[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]). These limits are expected from the design; each is to be confirmed or corrected when its task lands. Task 3 (the `weft-core` model) confirmed the concurrent-split limit and found the edge-typing one below.
- **Same version on every computer:** a build from before Stage 6e reads a formatted body as plain text with object-replacement characters, and editing it there removes the block markers. Everyone sharing a document should run a Stage 6e build before anyone formats a section. The `.weft` format version and the `/weft/v1` sync protocol are unchanged, so nothing refuses the older build.
- **Adjacent lists and quotes merge:** two lists of the same kind, or two quotes, with nothing between them are stored as one, because blocks carry only their own type and parents. A paragraph between them keeps them apart.
- **Type change of an empty block (confirmed in Task 4):** turning an empty paragraph into a heading or list item has no character to compare, so it is not reported as `formatting changed` in the review digest. The section still appears as an `edit` when its body was touched, flagged as churn if nothing else changed.
- **Concurrent splits (confirmed in Task 3):** two people pressing Enter at the same place at the same time can leave an extra empty paragraph after the merge. It is a normal paragraph that either can delete. The same happens when two people format the same plain section for the first time at the same time: each turns its line breaks into block markers, so the merge can hold an empty paragraph where both did (`rich_text_tests::concurrent_first_formatting_on_two_peers_converges`).
- **Typing at the edge of a run while someone formats it (found in Task 3):** text one person types right after a word at the same time as another person makes that word bold or a link may stay unformatted after the merge. Every replica shows the same result (`rich_text_tests::concurrent_typing_beside_formatted_runs_converges`). Typing after formatted text in your own editor continues the format as usual.
- **Formatting stays in the body:** the title stays plain text and the rationale note stays plain text, by user decision.
- **Tables need Weft `0.5.0` on every computer:** Weft `0.4.0` and older shows each cell as a paragraph, and an edit of that section there takes the table away for everyone. The words stay. The `.weft` format and the sync protocols are unchanged, so nothing warns about it.
- **A row and a column added at the same moment** leave one row a cell short. It shows as an empty cell. If both people were already typing in their new cells, all the words are kept, but some can end up in the cell beside the one meant.
- **Tables are plain:** no merged cells, column widths, alignment or formulas, and no table inside a list, a quote or another table. Merged cells are split when a table is pasted.
- **The review names the cell's text, not its place:** a change in a table reads "Table cell" or "Table header" with the words, without the row or the column.

## 18. Live Collaboration (`Stage 6f — Built, Two-Computer Check Not Complete`)

- **Status (`Proposed`, user decisions `2026-12-21`):** built and verified by the automated suites on loopback ([[ADR-0011-Live-Collaboration-over-iroh]], `TEST-060`..`TEST-066`); the user's first test with another person found two faults, fixed on `2026-12-22` ([[Development-Log]] §8.8) but not yet tried again between two computers, and the manual two-computer check is still to be run in full ([[Test-Strategy]] §5). The limits below follow from the design or were seen in development.
- **Relays see metadata:** when no direct path exists, traffic goes through iroh's public relays (run by n0). They forward end-to-end encrypted packets and cannot read documents, but they see endpoint ids, IP addresses, timing and volume. A connection may start on a relay before switching to a direct path. There is no setting yet for a self-hosted relay (`RISK-15`).
- **Some networks cannot go live:** networks that block UDP fall back to the relay; networks that block both cannot connect. On-demand LAN sync still works there.
- **An invite is a bearer secret:** anyone holding a code can join and edit until the owner chooses New invite, and they appear under whatever name they set. Joins raise a notice for everyone, and attribution by `ActorId` still shows what each person changed (`RISK-16`, `ASM-02`).
- **Secrets at rest:** `live/rooms.json` stores room secrets and `live/identity.key` the endpoint key without encryption, protected by the OS account like the rest of the workspace.
- **Room size:** every pair of members keeps a link (45 links at 10 people). Rooms well above 10 members have not been measured (`RISK-17`, `NFR-015`).
- **Last moment of typing:** a crash of Weft while live can lose about the last tenth of a second of typing, and a power loss perhaps the last few seconds when no one was linked. Neither can lose an edit that a collaborator received: since `2026-12-22` edits are on disk before they are sent ([[ADR-0011-Live-Collaboration-over-iroh]] §9). Tests simulate the crash and damaged files; pulling the plug on a real computer has not been tried.
- **Documents that split before that fix stay split:** in earlier Stage 6f builds, a crash within about a second of a live edit, followed by another edit before reconnecting, could leave a document that no longer synced (`duplicate seq N found for actor …`). Collaborators' copies are not harmed. To repair it, the person whose Weft crashed copies out what they wrote since the crash, deletes the document from this computer, gets it again from any collaborator (join, or LAN Sync), and adds that text back. The collaborator need not have everything, as the rest arrives from the others ([[ADR-0009-Document-Lifecycle-Rename-and-Local-Delete]] §6). If others already received edits made after the crash, choose one copy to keep, and everyone on the other one does the same. These steps were tried on the core service with two copies, not in the app.
- **Going back to an older build after a crash:** builds from before `2026-12-22` ignore a document's change log, so one opened there right after a crash of this build misses the last moment of typing and can split as before. Closing Weft normally writes everything into the document first.
- **Two rewordings of the same words:** when two people replace the same words at the same moment, the three-way merge keeps both replacements side by side (the collaborator's first, then this user's), because it never deletes text the editor did not see. Nothing is lost, but the result can read as duplicated text someone has to tidy. Since `2026-12-23` a word or number is kept whole when both replaced it, instead of being mixed letter by letter ([[ADR-0013-Clashing-Edits]] §6). Edits to different parts of a body, or a deletion next to a collaborator's rewording, merge cleanly (`body_merge` unit tests).
- **Title carets use offsets:** a collaborator's caret in a title is an offset, so it can shift by the length of a concurrent edit before it until their next move; body carets use Automerge cursors and do not.
- **Peers must run a Stage 6f build:** an older build has no live endpoint; it can still sync the same document on demand.
- **A dropped connection looks like reconnecting for up to 2 minutes:** Weft can tell others that it is leaving only when it stops live or closes normally. After a crash, sleep or a lost network the person stays listed as reconnecting until they return or 2 minutes pass.
- **A replaced code is only noticed when the inviter can be reached:** a guest who goes live again while the person who gave the code is off live waits, live with no one else, and is told once that person is back (they are tried every 30 s).
- **Coming back relies on last known addresses:** going live again dials the addresses people had last. If both computers changed networks meanwhile and no relay can be reached, a current code from anyone in the session (**Invite…**) connects them again.
- **Automerge's internal self-check is off in development builds:** Automerge `0.12.0` checks its cursor lookup against a slower one when debug assertions are on, and the check itself fails for carets on deleted trailing text. `Cargo.toml` turns debug assertions off for that crate only; release builds never had them ([[ADR-0011-Live-Collaboration-over-iroh]] §8).

## 19. Split View (`2026-12-22 — Built, Not Tried on macOS`)

- **Four panes at most, none under `280×200px`:** in the smallest window (`960×620`) four fit two by two, but not in a row. A refused split says why ([[ADR-0012-Split-View-Panes]]).
- **Panes share one window:** a pane cannot be moved to a second window or monitor.
- **Two panes on one section both write:** an edit made in one reaches the other as an outside change, with its caret kept in place, as a collaborator's would. Undo belongs to the pane where the text was typed.
- **Reopening is per session:** `Ctrl+Shift+T` brings back panes closed since Weft started, not from an earlier run.
- **Dragging needs a mouse or pen:** touch scrolls the outline instead; the menus and shortcuts do everything dragging does.
- **The last session's panes are offered once:** opening a document from the home page first replaces them (`2026-12-22`).
- **Not seen on macOS or Linux:** the window configuration for native macOS controls (`tauri.macos.conf.json`) and the native window on both systems are written but untested (`TEST-041`).

## 20. Home Page, Change Marks and Keys (`2026-12-22 — Built, Not Tried in the Desktop Window`)

- **Full screen and blocked shortcuts were tried in the browser preview only:** the preview has its own window, so `F11` and the webview settings `browserAcceleratorKeys` and `devtools` still need a look in the real one.
- **On macOS and Linux some browser shortcuts may remain:** `browserAcceleratorKeys` exists on Windows only. Elsewhere the page itself keeps the known ones from acting, which cannot stop a key the webview handles before the page sees it.
- **No developer tools in the app window,** debug builds included. The browser preview has them, or set `devtools` to `true` locally (`CONTRIBUTING.md`).
- **Shortcuts cannot be changed.** The Keyboard shortcuts page looks them up only.
- **Marks belong to the digest they came from:** if the section changes after the digest was computed, its text is shown without marks until the digest is refreshed.
- **An empty block that changes kind is not listed or marked:** it has no character to compare (§17).
- **Recent documents are per computer:** they start empty with this version, are kept as ids and times in this app's own storage, and list documents never opened here last, without a time.
- **Fading needs scroll timelines:** WebView2 has them. A webview without them, such as an older WebKit on macOS or Linux, shows an ellipsis instead.

## 21. Licence and Repository (`2026-12-23`)

- **Libraries under the MPL 2.0** ask that their source stays available, which crates.io provides. Every library in Weft and its licence are in `THIRD-PARTY-LIBRARIES.txt` ([[Packaging]] §6).
- **Noncommercial means source-available, not open source:** some places that only take open-source projects will not take Weft.
- **The licence speaks for all authors:** the notice names "The Weft Authors", the three members of the team ([[Project-Charter]]). All of them, and the institution if its rules ask for it, need to agree to it.
- **The checks on GitHub cover Windows, macOS and Linux** since `2026-12-25`. They compile, test, install and start the app; how it looks and feels on macOS and Linux is for people to try (`TEST-041`).

## 22. Clashing Edits (`2026-12-23`)

- **Only the same words in the same place:** two statements that contradict each other in different sentences or sections ("the talk is on Monday", "see you at the talk on Tuesday") are not noticed. That needs understanding of the text, which the rules do not have ([[ADR-0013-Clashing-Edits]]).
- **"Not" is recognized in English only,** and only as a word (`not`, `never`, `no`, `cannot`, `-n't` and a few more). Other ways of turning a sentence around ("hardly", "failed to") are not.
- **Thai, Chinese and Japanese** are compared character by character, because telling their words apart needs a dictionary. Clashes there are found, but can show part of a word.
- **Titles are not covered:** a section or document title is one value, and the later write wins. The digest still shows both people and `Conflict`.
- **Words that clash while both are live:** when two people replace a word in the same moment, both words stay side by side in the text, in front of both of them. They are not listed as a clash afterwards.
- **Two people choosing at once:** if two people keep the same version before their computers have synced, both type it, and the text holds it twice (`15` as `1515`) until someone answers one more question, "The same change, twice". Weft does not remove the double by itself, because only a person's choice changes the text. A version that only takes letters out, such as `Monday` from `TuesMonday`, is not doubled. If they keep different versions, that is a new clash.
- **A section that only you changed since your last review** is left out of the digest as before, so a clash with an older change of someone else shows on their side only.
- **Formatting is not part of a version's text:** a kept version brings its own bold or links with it, but two people who format the same word differently are not asked about it.
- **Marking reviewed without choosing** leaves the text as the merge made it, and the question does not come back.
- **Checked by script and in the preview, not with people:** whether the wording of the questions is clear to others has not been tried.

## 23. Data Safety and Startup (`2026-12-25`)

- **A damaged document cannot be repaired in the app.** Weft leaves it out of the list and its files alone ([[Persistence-and-Transport]] §1.3). A `.weft` export or a collaborator's copy brings it back, after the damaged folder under `docs/` has been moved away by hand.
- **Weft before `0.4.0` does not notice data from a newer version of itself.** Since then the workspace has a format number, and a Weft that finds a higher one than its own leaves everything alone ([[Persistence-and-Transport]] §1.4).
- **No crash reports or log file.** An installed Weft on Windows has no console, so what it prints about a problem is lost. The windows and messages it shows are all there is to go by.
- **One window for each computer account.** The lock works on local disks. On a network drive that does not support locks, Weft starts without one.
- **The dialogs before the window exists** ("Weft is already open", "Weft could not open your documents") and the question before closing with unsaved changes were tried on Windows only. On Linux they need GTK, which has not been tried.
- **A malformed sync message was tried at random, not proven harmless.** `60,000` damaged documents, archives and messages were all refused without a crash (`hostile_data_tests.rs`).

## 24. Packages and Updates (`2026-12-25`)

- **No certificate:** Windows and macOS warn at the first start, and a Windows with Smart App Control on refuses Weft. [[Installing-Weft]] says what to do; a certificate costs money each year ([[Releasing]] §6).
- **macOS, and ARM64 on Windows and Linux,** can only be built and tried on GitHub. Both install and open a document there. ARMv7 and RISC-V were installed on an imitated processor and not started. [[Development-Log]] §8.17 says for each system what was tried.
- **Nobody has used Weft on a real Mac or Linux desktop.** Tests see that it starts and opens a document. They do not see how scrolling, the title bar, input methods or the file dialogs feel.
- **An AppImage** adds no menu entry and no `.weft` type. Weft replaces the file it was started from, so that file must be in a folder the user can write to.
- **`.deb` and `.rpm` do not update themselves,** since the system's package manager owns them. There is no package repository.
- **An update found earlier** is the one that gets installed, even if a still newer one has come out since. Weft finds that one afterwards. When a release is changed after it was published, a Weft that found it before refuses it until it is started again.
- **Updating depends on one key.** If it is lost, every Weft has to be replaced by hand ([[Releasing]] §1). If it is stolen together with the GitHub account, someone else can publish updates.
- **A bad release is not taken back** from those who have it; only a higher version replaces it.
