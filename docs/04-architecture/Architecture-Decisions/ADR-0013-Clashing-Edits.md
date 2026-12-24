---
title: "ADR-0013: Finding and Settling Clashing Edits"
status: Proposed
created: 2026-12-23
updated: 2026-12-23
tags:
  - weft
  - stage-6
  - architecture
  - adr
  - semantic-diff
  - review-layer
related:
  - "[[ADR-0001-Template]]"
  - "[[ADR-0007-Semantic-Diff-and-Compound-Conflict-Scoring]]"
  - "[[ADR-0010-Section-Body-Editor-and-Native-Rich-Text]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
  - "[[Scope-and-Boundaries]]"
  - "[[Functional-Requirements]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Data-Model]]"
  - "[[Diff-Accuracy-Evaluation]]"
---

# ADR-0013: Finding and Settling Clashing Edits

## Status

`Proposed` — user decision of `2026-12-23`; realizes `FR-053` and `FR-054` ([[Functional-Requirements]]) under the scope amendment in [[Scope-and-Boundaries]] §3.3.

---

## Context & Problem

Automerge merges text character by character and keeps every character everyone typed. For changes in different places that is right. For two changes to the same word it can make something nobody wrote:

| Before | One person | Another person | Merged |
|---|---|---|---|
| `10 dollars` | `15 dollars` | `20 dollars` | `25 dollars` |
| `on Friday` | `on Monday` | `on Tuesday` | `on TuesMonday` |
| `recieve` | `receive` | `receive` | `receeive` |
| `We are ready` | `We are ready.` | `We are ready!` | `We are ready!.` |

The review digest showed such a section as edited by two people with a `Conflict` pill, but not which words had gone wrong or what each person had written. `25` looks like a number someone chose.

The user asked whether an algorithm or language processing could decide how to merge such changes instead of merging blindly.

---

## Decision

Weft finds these places after the merge, shows every version in the review digest, and lets a person choose. **Only a person's choice changes the text.**

1. **Where changes met.** The history says which changes were made without having seen each other (`clash/history.rs`). For each section, a *meeting* is a set of latest changes by different people that the document now holds together, with the last state they all started from. Only meetings with a change that is new since `last_seen_heads` count. A clash that was already there at the last review is not raised again.
2. **Words.** Text is split by Unicode's word rules (UAX #29, `unicode-segmentation`), and a number is one word with what belongs to it: `$45`, `9:00`, `50%`, `2026-12-23` (`words.rs`).
3. **Comparison.** Each side is compared with the common start by character identity, never by looking alike, and its edits are widened to whole words (`clash/compare.rs`). Edits of two people that touch the same words are a clash of one kind:

   | Kind | When | What can be chosen |
   |---|---|---|
   | `same` | Everyone made the same change | Keep one |
   | `number` | Every version has a number, and they differ | One version |
   | `punctuation` | Only the marks differ | One version |
   | `wording` | The words differ, or one sentence was reworded in several places | One version, or both one after the other |
   | `removed` | One person removed what another changed | Remove, or the changed version |
   | `meaning` | A "not" came or went in a sentence that someone else also changed elsewhere | The sentence as it is, or one version |

   Not a clash: corrections to different letters of one word, two sentences or list items added at one place, and changes to different words, unless a "not" is involved.
4. **Derived, not stored.** Clashes are computed with the digest and never written, so every copy with the same document finds the same ones. A clash is named by its characters and its versions. It ends when someone who had every version changes the words again, or settles it.
5. **Settling.** Keeping a version is an ordinary body write by the person who chose, with a field `settled:<id>` on the section beside it. The field is needed because the choice may be to leave the text as it is. A version that can be reached by taking letters out is written that way; otherwise the old words are removed and the version is typed in one piece. Two people who keep the same version before hearing from each other both type it, and Automerge keeps both: `15` becomes `1515`. The review then asks once more, as `same`, and that answer only removes letters, so it cannot double again. If the words changed after the digest was opened, nothing is written and the review says so.
6. **Live editing keeps words whole.** The three-way merge of a body save (`body_merge.rs`, [[ADR-0011-Live-Collaboration-over-iroh]] §4) used to work by character too. When both sides replaced the same letters of a word, or the word is a number, both words now stay side by side, where the two people can see them. A word changed inside text that the other person removed stays whole.

Clashes are part of the review digest, so they show in `Review` only. `SilentMerge` merges, stores and syncs exactly the same (`FR-031`, `NFR-012`).

---

## Alternatives considered

- **Let an algorithm pick the winner** (last writer, longest text, most recent change). Every rule is wrong part of the time and hides that it chose. It would bring back the silent merge the project exists to avoid ([[Scope-and-Boundaries]] §2).
- **Repair clashes automatically on every computer.** Two computers that repair the same clash before hearing from each other write the words twice, and so make a new one.
- **Language models or a trained classifier.** They could notice contradictions far apart in a text. They would also need a model on every computer or a service that reads people's documents (`NFR-010`), give different answers on different computers, and could not be scored against fixed expectations (`NFR-006`). Rules on words, numbers and marks cover the cases above, and each finding can be explained.
- **Block the merge until someone decides.** Pre-merge gating is out of scope and would stop people from working offline.
- **Undo one person's change from the digest.** That is the selective revert ruled out in [[Scope-and-Boundaries]] §1. Choosing among versions of the same words touches nothing else.

---

## Consequences

- `weft-core` gains one dependency, `unicode-segmentation` (MIT or Apache-2.0), which Automerge and Tauri already brought in.
- Finding clashes takes time with the digest. On the build machine, for `500` sections and `1,000` changes, the digest took at most about 4% longer than before; in a live session of `300` keystrokes by each of two people it went from about `12` to `38 ms`, and with `1,000` each from about `27` to `130 ms`. These are development checks, not Stage 7 measurements.
- A digest from an older build has no clashes. A document with a `settled:` field opens in older builds, which ignore it.
- The limits, among them contradictions in different places and negation in English only, are in [[Known-Limitations]] §22.
