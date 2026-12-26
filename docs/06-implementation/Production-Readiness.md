---
title: Production Readiness Report
status: Active
created: 2026-12-25
updated: 2026-12-26
tags:
  - weft
  - implementation
  - audit
  - security
  - reliability
related:
  - "[[00-Home]]"
  - "[[Development-Log]]"
  - "[[Known-Limitations]]"
  - "[[Persistence-and-Transport]]"
  - "[[Component-Design]]"
  - "[[Versioning]]"
  - "[[Test-Strategy]]"
---

# Production Readiness Report

> **Status:** `Active` (audit of `main` at `8d1246f` and the fixes on `production-readiness`, version `0.3.1`, `2026-12-25`)

## 1. Result

**No critical or high finding is open.** The audit found one critical and nine high ones. Each was reproduced, measured or traced in the code, then fixed, and has a test or a check in the real window.

**The code is ready to be packaged. Weft is not yet ready to be given to the public:** there is no installer, no update path and no collected library notices, the app has never run on Linux, and live collaboration has not had its full check between two computers (§4). Those belong to the packaging and release phases; the end of §4 says what became of them.

## 2. What Was Checked

| Area | How |
|---|---|
| Data safety | Read every path that writes a file; two processes on one workspace; saving to a file that cannot be written; closing with unsaved changes |
| Untrusted input | `60,000` damaged documents, archives and sync messages; a WebSocket request as a browser sends it; `200` silent connections; every place a peer's bytes are decoded |
| Window | Permissions, content policy, links, what runs when drawing fails |
| Performance | Release-build timings of the list, digest, open, edit and save, for `50` to `2,000` sections |
| Dependencies | `cargo audit`, `pnpm audit`, `cargo about` for licences |
| Build and tests | Every check in the README, before and after; the GitHub workflow |

## 3. Findings Fixed

| # | Severity | Finding | Now | Commit |
|---|---|---|---|---|
| 1 | Critical | Starting Weft twice gave two processes on one workspace, each overwriting the other's edits | One Weft per workspace; a second start shows the first window | `4c2b3a8` |
| 2 | High | A failed save was dropped without a word, and the window said the document was saved | Shown, tried again every 3 s, and asked about before closing | `4c2b3a8` |
| 3 | High | Typing was not saved when the next command in that document was refused | Saved whether or not the command works | `4c2b3a8` |
| 4 | High | One damaged document, review file or profile kept every document from opening | The others open; the damaged one is named as missing and left alone | `4c2b3a8` |
| 5 | High | Some malformed `.weft` files and sync messages made Automerge panic | Contained where bytes come in, and refused | `4c2b3a8` |
| 6 | High | A failure at startup ended Weft without any message | A dialog says what is wrong and where the documents are | `4c2b3a8` |
| 7 | High | Any web page open on the network's computers could talk to LAN Sync and read or change a shared document | Requests from browsers are refused | `d5a9a52` |
| 8 | High | The window had no content policy, so one injection fault anywhere would have had full use of Weft's commands | Only Weft's own scripts run, and only Weft can be reached | `d5a9a52` |
| 9 | High | An error while drawing left an empty window that could not be closed with the mouse | A page that says so, with Reload and the window buttons | `0676b0f` |
| 10 | High | Every change reopened and compared every document while the window stood still: `6.6 s` with `100` documents | Kept until something changes: `0.2 ms` | `30d398b` |
| 11 | Medium | A network port was open to everyone from the moment Weft started, and Weft would not start without it | Opened at the first share; a failure is a message | `d5a9a52` |
| 12 | Medium | LAN Sync held any number of connections, and one failed accept ended it; a live connection could make Weft read 16 MiB before showing an invite | `32` at a time, the listener goes on, and 64 KiB for a stranger | `d5a9a52` |
| 13 | Medium | The live key and sessions were replaced when they could not be read, which broke every invite code | Kept; going live says that it failed | `d5a9a52` |
| 14 | Medium | An archive of any size was read into memory | Refused above 256 MiB; the largest test document takes 0.8 MB | `4c2b3a8` |

Finding 10 was measured on two different sets of documents: `6.6 s` before, on ones with a long history, and `906 ms` for the first list and `0.2 ms` for the next after the fix, on shorter ones. The first list after a start still takes its full time.

## 4. Open Risks

| Severity | Risk | What to do |
|---|---|---|
| Must be done before an installer | The notices of `471` Rust and `64` JavaScript libraries are not collected ([[Known-Limitations]] §21). All licences allow the use | Generate them in the release build |
| Medium | Live collaboration has not been through the full check between two real computers ([[Development-Log]] §8.6) | The team runs it before a public release |
| Medium | On Linux the app has been neither built nor started, and GitHub runs only the frontend's checks there | Add a Linux build with the packages, and call it a preview |
| Medium | Installers will not be signed, by the user's decision, so Windows SmartScreen will warn | Say so in the install guide; leave room for a certificate |
| Medium | The workspace has no format number, so an older Weft would not notice newer data ([[Known-Limitations]] §23) | Add one with the first incompatible change |
| Medium | LAN Sync has no encryption or sign-in, by design ([[Known-Limitations]] §8) | Described in `SECURITY.md` and the README |
| Medium | A digest of `2,000` sections and `10,000` changes takes `1.8 s`, during which the window does not respond ([[Known-Limitations]] §4) | Leave it until Stage 7 has measured the algorithm; it is what the project evaluates |
| Low | No log file or crash report ([[Known-Limitations]] §23) | Decide with the installer |
| Low | Four libraries are no longer maintained: `chrono` (`RUSTSEC-2026-0543`), `zbus_names` (`-0371`), `zvariant` (`-0370`), `zvariant_derive` (`-0372`). None has a known vulnerability; all come with other libraries, the last three on Linux only | Update when the libraries that use them do |
| Low | GitHub does not check dependencies for new advisories | Add it with the release workflows |

**Since then, on `packaging` (`2026-12-25`, version `0.4.0`, [[Development-Log]] §8.17):**

| Risk above | Now |
|---|---|
| Notices of the libraries | Closed: `THIRD-PARTY-LIBRARIES.txt` is in every package, and GitHub checks that it is complete |
| Linux neither built nor started | Built for five processors, installed and started in clean containers. Not tried on a real Linux desktop |
| Installers not signed | As decided. [[Installing-Weft]] explains the warnings; updates have a signature of their own |
| No format number in the workspace | Closed: a Weft that finds a newer format leaves the folder alone ([[Persistence-and-Transport]] §1.4) |
| No check for new advisories | Closed: on every pull request and once a week |
| Live collaboration between two real computers | Still open. The user decided on `2026-12-26` to release `0.4.0` without it, and the README says that live editing is new |

## 5. Test Results

All on `production-readiness` at `0676b0f` with the version raised to `0.3.1`, on Windows 11.

| Check | Before (`8d1246f`) | After |
|---|---|---|
| `cargo fmt --all -- --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo test --workspace` | `234` passed | `249` passed, `0` failed |
| No window or network library in `weft-core` | pass | pass |
| `pnpm typecheck` | pass | pass |
| `pnpm test` | `235` passed | `239` passed, `0` failed |
| `pnpm build` | pass | pass |
| `cargo audit` | no vulnerabilities, `4` unmaintained | no vulnerabilities, `4` unmaintained |
| `pnpm audit` | no vulnerabilities | no vulnerabilities |

**Tried in the real window** (a debug build with the finished frontend and its own test workspace): a second start; both startup dialogs; a document that cannot be written, with each answer to the question at closing; a damaged document beside a good one; typing, sharing and the content policy, which blocked an injected script and an outside request and nothing of Weft's own; no open port before sharing; a forced drawing error and Reload.

**Not tried:** Linux and macOS, two computers, a full disk (a file that cannot be written stood in for it), a release build of the app.

## 6. Data and Compatibility

Nothing about stored documents, `.weft` files, LAN Sync or live sessions changed: `0.3.1` reads what `0.3.0` wrote and works with it over the network. The workspace gains an empty `in-use.lock`. Weft before `0.3.1` does not look at it, so an old and a new Weft must not be open at once.
