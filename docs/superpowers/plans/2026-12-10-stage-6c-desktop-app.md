# Weft Stage 6c (`apps/desktop`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver Weft's cross-platform Tauri v2 (`2.13.0`) + React + TypeScript + Vite desktop shell (`apps/desktop`) over `weft-core` and `weft-sync`, featuring a custom integrated frameless title bar (`decorations: false`), Light-first UI with Dark Mode toggle, Settings popover housing Study Mode (`Review` vs. `SilentMerge`), 3-pane workspace (*Architectural Slate-Teal & Weft Provenance Thread*, `seed:21027340773bf123`), 22 typed `#[tauri::command]` IPC handlers, Impeccable visual audit/polish + `DESIGN.md`, and complete Stage 6c vault documentation (`OQ-06` resolved).

**Architecture:** Thin desktop boundary (`apps/desktop/src-tauri` + `apps/desktop/src`). `src-tauri` owns `AppState` (`Arc<Mutex<WeftService<FsLocalStore>>>`, `LanSyncClient`, `Mutex<Option<LanSyncServerHandle>>`, `Mutex<MdnsDiscovery>`, `Mutex<Option<DocumentId>>`, `Mutex<StudyMode>`, debounced auto-commit flush coordinator, and bound listen endpoint) while keeping zero CRDT/diff logic in TypeScript (`NFR-008`). `crates/weft-core` adds only one read-only `WeftService::checkpoint_baseline_heads(&self, doc_id)` accessor to populate `WorkspaceSnapshot::checkpoint_baseline_heads` (`Component-Design.md` §5.1).

**Tech Stack:** Rust `1.98.1`, `tauri = "2.13.0"`, `tauri-build = "2.8.0"`, `tauri-plugin-dialog = "2.9.0"`, `weft-core`, `weft-sync`, React `19` / Vite `6` / TypeScript `5`, `lucide-react`, `@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `vitest`, `@testing-library/react`, `pnpm 12.11.2`, Windows PowerShell 5.1.

**Spec & Direction Authority:** `PRODUCT.md`, `.impeccable/surfaces/*`, `docs/superpowers/specs/2026-12-09-weft-design.md`, `docs/04-architecture/Component-Design.md` §5, `ADR-0008-LAN-Transport-and-Frontend-Stack.md`, `Persistence-and-Transport.md`, and `Synchronization-Design.md`.

---

## Global Constraints

- **Core dependency isolation (`NFR-008`, `AC-040`):** `cargo tree -p weft-core --locked` must contain zero `tauri`, `wry`, `tao`, `webview`, `tokio`, `tokio-tungstenite`, `mdns-sd`, `proptest`, or `criterion`. Zero CRDT/projection/diff algorithms in TypeScript (`apps/desktop/src`).
- **Experimental comparability (`FR-031`, `NFR-012`):** `StudyMode::Review` vs. `StudyMode::SilentMerge` share identical editor, tree, title bar, and on-demand LAN sync flows; `SilentMerge` cleanly unmounts `ReviewDigestPanel` and hides `Unreviewed` badges and Weft Provenance Thread markers.
- **No fabricated data or Stage 7 claims (`NFR-010`, Evaluation rules):** Never touch `spikes/move-tree-spike/` or `docs/05-quality-and-evaluation/Evaluation-Results.md` (`Pending Stage 7 Execution`). Never leak node bodies/titles/rationale notes in `IpcError` or default Rust diagnostics.
- **Offline independence (`NFR-003`):** Zero CDN fonts or external telemetry/network fetches in `apps/desktop/index.html` or CSS (`@import` / `<link>`).
- **Impeccable discipline:** Inspect `.impeccable/surfaces/*`, `.agent/skills/impeccable/reference/craft-floor.md`, and `operate.md` before editing UI CSS/TSX; never leak direction contract blocks or development comments into shipped HTML/JSX/CSS/DOM.
- **Git & shell discipline:** Commit per task on `stage-6c-desktop-app` (never push without user consent); use Windows PowerShell 5.1 syntax (`;` instead of `&&`/`||`).

---

### Task 1: Workspace Hygiene, Impeccable Surface Brief, `WeftService::checkpoint_baseline_heads` & Frontend Scaffold (`apps/desktop`)

**Files:**
- Modify: `.gitignore`
- Create (via Impeccable CLI): `.impeccable/surfaces/*`
- Modify: `crates/weft-core/src/service.rs`
- Modify: `crates/weft-core/tests/service_and_sync_tests.rs`
- Create: `apps/desktop/package.json`, `apps/desktop/pnpm-lock.yaml`, `apps/desktop/tsconfig.json`, `apps/desktop/vite.config.ts`, `apps/desktop/vitest.config.ts`, `apps/desktop/index.html`, `apps/desktop/src/main.tsx`, `apps/desktop/src/App.tsx`, `apps/desktop/src/types/ipc.ts`
- Stage: `PRODUCT.md`, `docs/superpowers/plans/2026-12-10-stage-6c-desktop-app.md`

**Interfaces:**
- Produces: `WeftService::checkpoint_baseline_heads(&self, doc_id: DocumentId) -> Option<Vec<String>>`, `.impeccable/surfaces/` direction contract (`seed:21027340773bf123`), exact TypeScript IPC DTO definitions in `apps/desktop/src/types/ipc.ts`, working Vite + Vitest toolchain (`pnpm-lock.yaml` frozen).

- [ ] **Step 1: Write failing test for `WeftService::checkpoint_baseline_heads`, record surface brief, and update `.gitignore`**

- Update `.gitignore` ignoring `.impeccable/questions/`, `.impeccable/mocks/`, `.impeccable/review/`, `.impeccable/build/`, `.impeccable/config.local.json` while keeping `PRODUCT.md`, `DESIGN.md`, `.impeccable/surfaces/`, and `.impeccable/design.json` trackable.
- Write the 6-block Direction contract (`THESIS`, `OWN-WORLD`, `STORY`, `FIRST VIEWPORT`, `FORM` with `seed:21027340773bf123`, verbatim `FINISH`) via `.agent/skills/impeccable/scripts/impeccable.cmd surface-brief write apps/desktop/src/App.tsx <temp-body>` (and verify with `surface-brief read`, removing any temp body file afterward).
- Add unit/integration test `checkpoint_baseline_heads_reflects_initial_and_checkpoint_frontiers` in `crates/weft-core/tests/service_and_sync_tests.rs`, verify RED on `cargo test -p weft-core`, then implement `pub fn checkpoint_baseline_heads(&self, doc_id: DocumentId) -> Option<Vec<String>>` in `crates/weft-core/src/service.rs`.

- [ ] **Step 2: Scaffold `apps/desktop` frontend package, lockfile, and `src/types/ipc.ts`**

- Create `apps/desktop/package.json` (`react`, `react-dom`, `lucide-react`, `@tauri-apps/api`, `@tauri-apps/plugin-dialog`; devDeps: `vite`, `typescript`, `@vitejs/plugin-react`, `vitest`, `@testing-library/react`, `@testing-library/jest-dom`, `@types/react`, `@types/react-dom`, `jsdom`) with scripts `dev`, `build`, `preview`, `typecheck`, `test`.
- Write `tsconfig.json` (`strict: true`), `vite.config.ts` (`port: 1420`, `strictPort: true`), `vitest.config.ts` (`environment: "jsdom"`), offline `index.html`, minimal placeholder `App.tsx`/`main.tsx`, and exact `src/types/ipc.ts` matching `Component-Design.md` §2 & §5 (`serde` JSON shapes verified against `weft-core`).
- Run `pnpm --dir apps/desktop install`.

- [ ] **Step 3: Verify Rust & pnpm gates, then commit**

Run:
```powershell
cargo test -p weft-core; if ($LASTEXITCODE -ne 0) { throw "weft-core test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
$coreTree = cargo tree -p weft-core --locked | Out-String
if ($coreTree -match 'tauri|tokio|tungstenite|mdns-sd|proptest|criterion') { throw "Forbidden dep in weft-core" }
pnpm --dir apps/desktop typecheck; if ($LASTEXITCODE -ne 0) { throw "typecheck failed" }
pnpm --dir apps/desktop build; if ($LASTEXITCODE -ne 0) { throw "vite build failed" }
```

Commit:
```powershell
git add .gitignore PRODUCT.md .impeccable/surfaces/ crates/weft-core/ apps/desktop/ docs/superpowers/plans/2026-12-10-stage-6c-desktop-app.md
git commit -m "feat(desktop): scaffold apps/desktop frontend, surface brief, and checkpoint baseline getter"
```

---

### Task 2: Tauri v2 Backend (`apps/desktop/src-tauri`) — `AppState`, Debounced Flush & 22 Typed `#[tauri::command]` Handlers

**Files:**
- Modify: `Cargo.toml` (add `"apps/desktop/src-tauri"` to `[workspace] members`)
- Modify: `Cargo.lock`
- Create: `apps/desktop/src-tauri/Cargo.toml`
- Create: `apps/desktop/src-tauri/build.rs`
- Create: `apps/desktop/src-tauri/tauri.conf.json`
- Create: `apps/desktop/src-tauri/capabilities/default.json`
- Create: `apps/desktop/src-tauri/icons/{32x32.png, 128x128.png, 128x128@2x.png, icon.ico}`
- Create: `apps/desktop/src-tauri/src/{main.rs, lib.rs, error.rs, state.rs, commands.rs}`
- Test: `apps/desktop/src-tauri/tests/ipc_smoke_tests.rs`

**Interfaces:**
- Consumes: `weft_core::{WeftService, FsLocalStore, DocumentId, NodeId, DiffDigest, DocumentSummary, LocalProfile, PeerAddress, ProjectedTree, SharedDocSummary, SyncSessionOutcome, WeftError}`, `weft_sync::{LanSyncClient, LanSyncServer, LanSyncServerHandle, MdnsDiscovery, DiscoveredPeer}`
- Produces: Complete `weft-desktop` Tauri v2 backend with `StudyMode`, `WorkspaceSnapshot`, `IpcError`, `AppState`, debounced commit flusher, startup LAN listener, window-close cleanup, and all 22 `#[tauri::command]` handlers matching `Component-Design.md` §5.1–§5.2.

- [ ] **Step 1: Scaffold `weft-desktop` Cargo/Tauri files, icons, and failing `tests/ipc_smoke_tests.rs`**

Cover in `ipc_smoke_tests.rs`:
- `AppState` bootstrap with isolated temp workspace + `FsLocalStore` + `LanSyncServer::bind("127.0.0.1:0", ...)`, verifying `get_workspace_snapshot`, `set_local_profile`, `create_document`, `add_node`, `edit_node_body` + debounced auto-commit flush (`FR-011`), `rename_node`, `move_node`, `reorder_node`, `delete_node_subtree`, `open_document`, `list_documents`.
- Loopback two-instance peer flow (`state_a` <-> `state_b`): `set_doc_shared`, `fetch_peer_catalog`, `sync_with_peer`, `compute_digest`, `add_rationale_checkpoint(None, None, note)` using `checkpoint_baselines`, snapshot-locked `mark_reviewed(doc_id, h1)` (`FR-030`), `.weft` archive export/import, `set_study_mode` (`Review` <-> `SilentMerge`), `toggle_mdns` / `list_discovered_peers`, `parse_heads_hex` error -> `IpcError { code: "InvalidHeads", .. }`, and `IpcError` redaction (canary title/body/note never leaked in error text!).

- [ ] **Step 2: Run test to verify RED**

Run: `cargo test -p weft-desktop --test ipc_smoke_tests`
Expected: FAIL.

- [ ] **Step 3: Implement `error.rs`, `state.rs`, `commands.rs`, `lib.rs`, `main.rs`, `build.rs`, `tauri.conf.json`, and `capabilities/default.json`**

Key invariants:
- `tauri.conf.json`: `"decorations": false`, `"width": 1280`, `"height": 820`, `"minWidth": 960`, `"minHeight": 620`, `"frontendDist": "../dist"`, `"devUrl": "http://localhost:1420"`.
- Clean shutdown hook in Tauri `on_window_event` / `RunEvent::ExitRequested` flushing any open active document, calling `mdns.shutdown()`, and shutting down `sync_server`.
- All 22 IPC handlers call shared `*_impl(&AppState, ...)` functions without holding `Mutex<WeftService<_>>` across `.await` (`sync_with_peer` and `fetch_peer_catalog` drop locks cleanly before I/O).

- [ ] **Step 4: Run workspace Rust gates and verify `weft-core`/`weft-eval` boundaries, then commit**

Run:
```powershell
pnpm --dir apps/desktop build; if ($LASTEXITCODE -ne 0) { throw "dist build failed" }
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "workspace test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
$coreTree = cargo tree -p weft-core --locked | Out-String
if ($coreTree -match 'tauri|tokio|tungstenite|mdns-sd|proptest|criterion') { throw "Forbidden dep in weft-core" }
$evalTree = cargo tree -p weft-eval --locked | Out-String
if ($evalTree -match 'tauri|tokio|tungstenite|mdns-sd|weft-sync') { throw "Forbidden dep in weft-eval" }
Write-Output "TASK2_DESKTOP_BACKEND_OK"
```

Commit:
```powershell
git add Cargo.toml Cargo.lock apps/desktop/src-tauri/
git commit -m "feat(desktop): implement Tauri v2 backend AppState and 22 typed IPC commands"
```

---

### Task 3: Frontend Design System, Custom Frameless Title Bar, IPC Client & 3-Pane Authoring Shell

**Files:**
- Pre-read: `.agent/skills/impeccable/reference/craft-floor.md`, `operate.md`, `.impeccable/surfaces/*`
- Create: `apps/desktop/src/styles/tokens.css`, `apps/desktop/src/styles/app.css`
- Create: `apps/desktop/src/api/weftClient.ts`, `apps/desktop/src/api/previewMock.ts`
- Create: `apps/desktop/src/components/TitleBar.tsx`, `apps/desktop/src/components/SettingsPopover.tsx`, `apps/desktop/src/components/FirstRunProfileModal.tsx`, `apps/desktop/src/components/WorkspaceSidebar.tsx`, `apps/desktop/src/components/DocumentTree.tsx`, `apps/desktop/src/components/NodeEditor.tsx`
- Modify: `apps/desktop/src/App.tsx`, `apps/desktop/src/main.tsx`
- Test: `apps/desktop/src/__tests__/workspace.test.tsx`

- [ ] **Step 1: Read Impeccable craft-floor/surface brief, write failing Vitest suite `workspace.test.tsx`**

Cover:
- First-run `LocalProfile` setup modal when `local_profile === null` (blocks blank submission, saves profile).
- Custom `TitleBar` controls (drag region, LAN Sync trigger, StudyMode indicator only when appropriate — keeping chrome consistent across modes, Settings popover toggling Light/Dark theme + Study Mode `Review` <-> `SilentMerge` + updating `display_name` + showing listen endpoint).
- `WorkspaceSidebar` document creation, document switching, `.weft` import/export triggers, `DocumentTree` ARIA tree navigation/expand/collapse, and Weft Provenance Thread tree markers visible in `Review` mode and hidden in `SilentMerge` mode.
- `NodeEditor` plain-text editing, add root/child, rename, delete subtree confirmation, move parent selector, sibling reorder up/down, and optional `"Checkpoint / Add rationale note"` submission.

- [ ] **Step 2: Run Vitest to confirm RED**

Run: `pnpm --dir apps/desktop test`
Expected: FAIL.

- [ ] **Step 3: Implement `tokens.css`, `app.css`, `weftClient.ts`, `previewMock.ts`, and components**

- Strictly honor *Architectural Slate-Teal & Weft Provenance Thread* Light + `[data-theme="dark"]` palette, offline system sans/mono typography (`zero` external fonts), `34px` frameless title bar wired to `getCurrentWindow()` when running inside Tauri, accessible focus states, ARIA semantics, and `NFR-003`/`NFR-008` discipline (zero CRDT/diff computation in TS, zero dev contract comments in DOM/JSX).

- [ ] **Step 4: Run frontend gates & commit**

Run:
```powershell
pnpm --dir apps/desktop typecheck; if ($LASTEXITCODE -ne 0) { throw "typecheck failed" }
pnpm --dir apps/desktop test; if ($LASTEXITCODE -ne 0) { throw "test failed" }
pnpm --dir apps/desktop build; if ($LASTEXITCODE -ne 0) { throw "build failed" }
```

Commit:
```powershell
git add apps/desktop/
git commit -m "feat(desktop): implement Slate-Teal design tokens, custom title bar, and 3-pane authoring shell"
```

---

### Task 4: `ReviewDigestPanel`, `TombstoneModal` & `LanSyncModal`

**Files:**
- Pre-read: `.agent/skills/impeccable/reference/craft-floor.md`, `.impeccable/surfaces/*`
- Create: `apps/desktop/src/components/ReviewDigestPanel.tsx`
- Create: `apps/desktop/src/components/TombstoneModal.tsx`
- Create: `apps/desktop/src/components/LanSyncModal.tsx`
- Modify: `apps/desktop/src/App.tsx`, `apps/desktop/src/styles/app.css`
- Test: `apps/desktop/src/__tests__/review_and_sync.test.tsx`

- [ ] **Step 1: Write failing Vitest suite `review_and_sync.test.tsx`**

Cover:
- `ReviewDigestPanel` mounted ONLY when `study_mode === "Review"` (`SilentMerge` unmounts digest panel, hides `Unreviewed` badge and Weft Provenance Thread stripes cleanly without altering editor/sync flows).
- Renders segmented Weft Provenance Thread bars, `SemanticFacet` badges, compound/conflict badge, `Move` old->new ancestor path trails, before/after edit excerpts, honest attribution (`"Unknown actor (<short-id>)"`, disambiguated duplicates), rationale display (`"No rationale note provided"` fallback), facet filter chips, live click-to-navigate vs tombstoned `TombstoneModal` opening (`FR-029`), and snapshot-locked `"Mark reviewed"` passing `digest.target_heads` verbatim (`FR-030`).
- `LanSyncModal`: `set_doc_shared` toggle for local documents, manual `IP:port` target input, `toggle_mdns` + `list_discovered_peers` picker, `fetch_peer_catalog` catalog list + pull/sync trigger (`sync_with_peer`), and non-blocking `PeerUnreachable` / `TransportInterrupted` alert banners (`FR-013`, `FR-020`).

- [ ] **Step 2: Run Vitest to confirm RED**

Run: `pnpm --dir apps/desktop test`
Expected: FAIL.

- [ ] **Step 3: Implement `ReviewDigestPanel.tsx`, `TombstoneModal.tsx`, `LanSyncModal.tsx`, and wire into `App.tsx`**

- [ ] **Step 4: Run frontend + Rust workspace gates, then commit**

Run:
```powershell
pnpm --dir apps/desktop typecheck; if ($LASTEXITCODE -ne 0) { throw "typecheck failed" }
pnpm --dir apps/desktop test; if ($LASTEXITCODE -ne 0) { throw "test failed" }
pnpm --dir apps/desktop build; if ($LASTEXITCODE -ne 0) { throw "build failed" }
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
```

Commit:
```powershell
git add apps/desktop/
git commit -m "feat(desktop): implement ReviewDigestPanel, TombstoneModal, and LanSyncModal"
```

---

### Task 5: Impeccable Visual Inspection, Detector Audit, Polish & `DESIGN.md` Documentation

**Files:**
- Modify (polished batch): `apps/desktop/src/styles/*.css`, `apps/desktop/src/**/*.tsx` (if visual/detector inspection identifies refinements)
- Create: `DESIGN.md`, `.impeccable/design.json` (generated from built styles/components; zero ungrounded claims)

- [ ] **Step 1: Run `impeccable detect --json apps/desktop/src`, capture rendered viewports, and inspect visually**

- Run `.agent/skills/impeccable/scripts/impeccable.cmd detect --json apps/desktop/src` and fix mechanical issues cleanly.
- Build `apps/desktop/dist`, serve briefly on `127.0.0.1` via bounded preview script / `vite preview`, capture `.impeccable/review/` screenshots (`desktop-review-light.png` 1440×900, `desktop-review-dark.png` 1440×900, `desktop-silent-merge.png` 1440×900, `desktop-compact.png` 1024×700) using `.agent/skills/impeccable/scripts/impeccable.cmd shot`, tear down the preview server cleanly, and inspect EVERY captured PNG with `read_file` for visual overlap, clipping, contrast, hierarchy, Weft Provenance Thread, custom title bar spacing, and modal overlays (via URL/query preview toggles such as `?theme=dark&mode=Review` or `?mode=SilentMerge&modal=sync` so every critical state is visually captured!).
- Fix any visual defects in one batch and recapture modified views once.

- [ ] **Step 2: Run Impeccable Finish Review + generate `DESIGN.md` & `.impeccable/design.json`**

- Follow `.agent/skills/impeccable/reference/document.md` + `SKILL.md` §7 to perform fresh-context finish review against `.impeccable/surfaces/*` direction contract, `craft-floor.md`, and screenshots, then author token-bearing `DESIGN.md` and `.impeccable/design.json` strictly grounded in the built tokens/components.

- [ ] **Step 3: Re-verify all Rust & frontend gates, then commit**

Run:
```powershell
pnpm --dir apps/desktop typecheck; if ($LASTEXITCODE -ne 0) { throw "typecheck failed" }
pnpm --dir apps/desktop test; if ($LASTEXITCODE -ne 0) { throw "test failed" }
pnpm --dir apps/desktop build; if ($LASTEXITCODE -ne 0) { throw "build failed" }
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
```

Commit (confirming `.impeccable/review/` stays gitignored and untracked):
```powershell
git add apps/desktop/ DESIGN.md .impeccable/design.json
git commit -m "style(desktop): polish UI from Impeccable audit and document DESIGN.md"
```

---

### Task 6: Stage 6c Vault Documentation Sync & Full Verification

**Files:**
- Modify: `docs/06-implementation/Development-Log.md`
- Modify: `docs/06-implementation/Known-Limitations.md`
- Modify: `docs/00-project/Open-Questions-and-Assumptions.md`
- Modify: `docs/00-Home.md`
- Modify: `docs/00-project/Change-Log.md`

- [ ] **Step 1: Update Stage 6c vault documentation with exact verified facts only**

- `Development-Log.md`: Add Stage 6c (`M7a`: `apps/desktop`) deliverables table with real Tasks 1–5 commit SHAs, verified `cargo test --workspace` / `clippy` / `fmt` / `pnpm typecheck` / `pnpm test` / `pnpm build` / `impeccable detect` outputs, and mark Stage 6 implementation complete with Stage 7 campaign remaining `Pending Stage 7 Execution`.
- `Known-Limitations.md`: Record Stage 6c observations (Windows MSVC Tauri build & Vitest/Playwright preview screenshots verified; macOS/Linux multi-OS build/interop matrix `TEST-041` pending Stage 7; `window.__TAURI_INTERNALS__` fallback preview fixture used strictly for headless browser visual inspection).
- `Open-Questions-and-Assumptions.md`: Update `OQ-06` with exact `Cargo.lock` pins for `tauri`, `tauri-build`, `tauri-plugin-dialog` AND exact `apps/desktop/pnpm-lock.yaml` frontend dependency pins -> transition `OQ-06` status to `Resolved (Cargo.lock & pnpm-lock.yaml Locked in Stage 6c)`.
- `docs/00-Home.md` & `docs/00-project/Change-Log.md`: Link `[[2026-12-10-stage-6c-desktop-app]]`, update Current Stage to `Stages 0–6 Complete; Stage 7 Evaluation Next`, and log Stage 6c completion.
- Keep `spikes/move-tree-spike/` and `docs/05-quality-and-evaluation/Evaluation-Results.md` untouched.

- [ ] **Step 2: Run full Rust + pnpm + boundary + vault wikilink verification, then commit**

Run:
```powershell
cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
cargo clippy --workspace --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
cargo test --workspace; if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
pnpm --dir apps/desktop typecheck; if ($LASTEXITCODE -ne 0) { throw "typecheck failed" }
pnpm --dir apps/desktop test; if ($LASTEXITCODE -ne 0) { throw "vitest failed" }
pnpm --dir apps/desktop build; if ($LASTEXITCODE -ne 0) { throw "build failed" }
```
Verify vault wikilinks (`BROKEN=0`), protected diffs (`spikes/`, `Evaluation-Results.md`) empty, and `weft-core` / `weft-eval` / `weft-sync` dependency boundaries clean.

Commit:
```powershell
git add docs/06-implementation/ docs/00-Home.md docs/00-project/Open-Questions-and-Assumptions.md docs/00-project/Change-Log.md
git commit -m "docs(stage-6c): record desktop app deliverables, resolve OQ-06 lockfiles, and update vault"
```
