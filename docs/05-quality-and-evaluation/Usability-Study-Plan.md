---
title: Usability Study Plan
status: Proposed
created: 2026-12-09
updated: 2026-12-21
tags:
  - weft
  - stage-5
  - evaluation
  - usability
  - ethics
  - oq-05
related:
  - "[[00-Home]]"
  - "[[Project-Charter]]"
  - "[[Stakeholders-and-Actors]]"
  - "[[Open-Questions-and-Assumptions]]"
  - "[[Functional-Requirements]]"
  - "[[Non-Functional-Requirements]]"
  - "[[Acceptance-Criteria]]"
  - "[[Use-Case-Catalogue]]"
  - "[[Review-and-Semantic-Diff-Design]]"
  - "[[Work-Breakdown-Structure]]"
  - "[[Milestones-and-Roadmap]]"
  - "[[Risk-Register]]"
  - "[[Test-Strategy]]"
  - "[[Evaluation-Results]]"
  - "[[ADR-0011-Live-Collaboration-over-iroh]]"
---

# Usability Study Plan

> **Status:** `Proposed` (**Strictly Ethics-Gated on `OQ-05`.** Defines the within-subjects counterbalanced usability study protocol comparing Weft Review Mode vs. Weft Silent-Merge Mode across `8–12` volunteers for Stage 7 execution in `WBS-6.5` (`M7b`); zero volunteer recruitment or human-subject data collection occurs before written university/supervisor ethics clearance and signed informed consent.)

This protocol satisfies `OBJ-6`, `FR-031`, `NFR-012`, and `AC-044` (`TEST-044`, `UC-035`) while addressing `ASM-04`, `RISK-04` (ethics approval gate), and `RISK-10` (recruitment and order-bias mitigation).

---

## 1. Ethics Gate & Governance Preconditions (`OQ-05`)

1. **Mandatory Pre-Execution Gate (`RISK-04`):** No participant recruitment, pilot human testing, timing capture, or questionnaire collection may begin until:
   - University / academic supervisor ethics review confirms approval (`OQ-05` in [[Open-Questions-and-Assumptions]]).
   - Participant Information Sheet (PIS) and Informed Consent Form templates are approved and ready for offline physical/local archival.
2. **Voluntary Participation & Withdrawal:** Participants are unpaid/voluntary recruits (`~8–12` adults with basic collaborative document familiarity, e.g., university peers or developers), explicitly informed that participation is voluntary, ungraded, and withdrawable at any point without penalty or data retention.
3. **Decoupled Software Verification:** Implementing and testing `StudyMode::Review` vs. `StudyMode::SilentMerge` (`FR-031`, `TEST-031`) occurs completely offline in Stage 6 (`WBS-5.5`) without human subjects.

---

## 2. Counterbalanced Within-Subjects Design (`AB / BA` Crossover)

```mermaid
flowchart LR
  GATE["Gate OQ-05: Confirmed Ethics Clearance and Informed Consent"] --> ONB["4-Min Standardized Onboarding and Neutral Sandbox Warm-Up"]
  ONB --> SPLIT{"Alternating Group Assignment (N = 8-12)"}
  SPLIT -->|"Group 1 (Odd P01, P03, ...)"| G1A["Condition A: Review Mode on Set A"]
  G1A --> G1B["Condition B: Silent-Merge Mode on Set B"]
  SPLIT -->|"Group 2 (Even P02, P04, ...)"| G2A["Condition B: Silent-Merge Mode on Set A"]
  G2A --> G2B["Condition A: Review Mode on Set B"]
  G1B --> POST["Post-Task System Usability Scale (SUS) and 4-Question Debrief"]
  G2B --> POST
```

*Figure 1: Within-subjects counterbalanced crossover design pairing `StudyMode::Review` and `StudyMode::SilentMerge` across matched parallel change scenarios (`Set A`, `Set B`) to isolate the review layer's causal impact.*

### 2.1 Why Within-Subjects Mode Isolation (`2026-12-09-weft-design` §5.9)

- **Treatment Condition — `StudyMode::Review`:** Participants use Weft with `ReviewDigestPanel` and unreviewed badges visible (`FR-024`–`FR-030`).
- **Conventional Baseline — `StudyMode::SilentMerge`:** Participants use the **identical** Weft desktop window, tree editor, and on-demand LAN sync workflow with `ReviewDigestPanel` hidden (`FR-031`), mirroring how conventional CRDT/collaborative editors merge changes silently without an attributed semantic review layer.
- **Confounding Eliminated:** Testing two modes of the exact same desktop client removes layout, font, and keybinding differences between unrelated third-party apps, while alternating mode order (`Group 1`: `Review -> SilentMerge`; `Group 2`: `SilentMerge -> Review`) across matched parallel scenarios (`Set A`, `Set B`) balances learning/fatigue transfer (`RISK-10`). During sessions, conditions are labeled neutrally as `"Mode 1"` and `"Mode 2"` rather than hinting which mode is preferred.


### 2.2 Live Documents Stay Off During the Study (Stage 6f amendment, `2026-12-21`)

Stage 6f added opt-in live collaboration ([[ADR-0011-Live-Collaboration-over-iroh]]). The study's condition is the on-demand sync described in §3: a participant pulls `H1` with Sync, then identifies changes. Live mode would deliver the same changes continuously and show carets and notices, which would change what is being compared. Therefore no study document is put live, the facilitator confirms before each trial that the title bar shows no live state, and on-demand sync is unchanged by Stage 6f. Live mode works the same in `Review` and `SilentMerge`, so it does not differ between the two arms if it were ever enabled; it is simply out of the protocol.

---

## 3. Parallel Task Scenarios (`Set A` and `Set B`) & Worksheet Questions

Both `Set A` (*Software Architecture Specification Outline*) and `Set B` (*Research Project Planning Outline*) contain `16–20` live hierarchical nodes at `last_seen_heads = H0`. Each scenario combines **6 remote peer changes** (`Slots 1–6`, authored offline by simulated collaborators `"Maya"` and `"Liam"` and synced into `H1` via on-demand LAN sync) plus **1 local solo-edit control** (`Slot 7`, committed locally under the participant's `ActorId` prior to sync to evaluate `FR-025` self-edit suppression):

| Controlled Scenario Slot | `Set A` (`16–20` Nodes) | `Set B` (`16–20` Nodes) | Target Awareness Dimensions |
|---|---|---|---|
| **1. Node Addition (`Add`)** | Peer `"Maya"` adds 1 new subsection beneath an existing branch | Peer `"Maya"` adds 1 new subsection beneath a parallel branch | `What`, `Where`, `Who` (`"Maya"`) |
| **2. Subtree Deletion (`Delete`)** | Peer `"Liam"` deletes a 2-node obsolete section | Peer `"Liam"` deletes a 2-node obsolete section | `What`, `Where` (prior path), `Who` (`"Liam"`) |
| **3. Title Rename (`Rename`)** | Peer `"Maya"` renames 1 existing heading | Peer `"Maya"` renames 1 existing heading | `What` (old vs. new title), `Where`, `Who` (`"Maya"`) |
| **4. Plain-Text Edit (`Edit`)** | Peer `"Liam"` modifies a specific paragraph inside a nested node | Peer `"Liam"` modifies a specific paragraph inside a nested node | `What` (exact text delta), `Where`, `Who` (`"Liam"`) |
| **5. Structural Reparent (`Move`)** | Peer `"Maya"` moves a node across top-level sections | Peer `"Maya"` moves a node across top-level sections | `What`, `Where` (old -> new parent path), `Who` (`"Maya"`) |
| **6. Compound / Conflict + Rationale Mix** | 1 node edited locally by participant during `H0` familiarization and concurrently modified offline by `"Liam"` (`Move + Edit` or child rescue); 1 remote edit batch carries an explicit author rationale note (`FR-026`) while other remote edits carry `"No rationale note provided"` (`FR-028`) | Structurally symmetric multi-author node (`"Liam"` + local) + 1 explicit author rationale batch + missing-rationale edits | `What`, `Where`, `Who` (`"Liam + local"`), `Why` (supplied note vs. honest `"none provided"`) |
| **7. Solo-Edit Control (`Local Only`, `FR-025`)** | Designated non-conflicting `Control Node A` receives a scripted 1-line self-authored local edit committed under the participant's local `ActorId` during `H0` familiarization prior to sync, with zero remote peer edits | Structurally parallel `Control Node B` receives a scripted 1-line self-authored local edit under the participant's `ActorId` prior to sync, with zero remote peer edits | **Suppression Control:** Stays visible in tree but suppressed from `Review Mode` incoming digest (`solo_local_nodes_excluded == 1`); must **not** be reported as a peer change |

### 3.1 Session Procedure (Approx. 30–35 Minutes per Participant)

1. **Consent & Briefing (5 min):** Verify signed consent form, assign anonymous ID (`P01`..`P12`), and explain both modes neutrally (`"Mode 1"` / `"Mode 2"`) without hinting at expectations.
2. **Sandbox Warm-Up (4 min):** Participant creates, edits, moves, and syncs a dummy 6-node sample document so basic tree navigation is familiar before timed trials begin.
3. **Trial 1 (`Set A` under Assigned First Mode, ~9–10 min):**
   - **Pre-Sync `H0` Baseline Familiarization (2 min, identical in both modes):** Participant opens `Set A` at `last_seen_heads = H0` in the live Weft desktop app alongside a standardized, mode-neutral `H0` baseline outline reference sheet (identical across both modes so memory capacity alone does not confound change detection). During this fixed 2-minute window, the participant inspects the initial tree hierarchy and commits the scripted 1-line local edit on `Control Node A` (`Slot 7`) plus the local baseline edit for `Slot 6` under their local `ActorId` (persisted via auto-commit before sync).
   - **On-Demand Sync & Timed Identification (~7–8 min):** Participant clicks `"Sync"` to pull `H1` (`Slots 1–6` remote peer edits). The stopwatch starts immediately upon sync completion and stops when the participant submits the structured change-identification worksheet inside the live Weft desktop app (no asymmetric aids across conditions).
4. **Trial 2 (`Set B` under Assigned Second Mode, ~9–10 min):** Identical 2-minute `H0` baseline familiarization + `Control Node B` (`Slot 7`) and `Slot 6` local commits followed by on-demand sync and timed worksheet submission on parallel `Set B` under the opposite mode.
5. **Post-Study SUS & Brief Debrief (5–6 min):** Participant completes the 10-item **System Usability Scale (SUS)** and answers 4 short structured debrief questions.

---

## 4. Quantitative Metrics & Scoring Rubric (`AC-044`)

1. **Task Completion Time (`seconds`):** Elapsed wall-clock seconds from sync completion to worksheet submission per condition.
2. **Change-Identification Accuracy Score (`%` and Sub-Scores):** Participants are instructed to report **only incoming peer-authored or multi-author changes** (including `Slot 6` where `"Liam"` modified a locally edited node, while excluding their own `Slot 7` solo edit). Each of the **6 remote change slots (`Slots 1–6`)** is graded strictly against a pre-defined objective rubric across four awareness axes, paired with an explicit **Solo-Edit Control (`Slot 7`) check**:
   - **`What` (Operation Classification):** Correctly identifying `add` / `delete` / `rename` / `edit` / `move` / compound conflict across `Slots 1–6`.
   - **`Where` (Location & Path):** Identifying exact affected node and old -> new parent path (or prior parent path for deletions) across `Slots 1–6`.
   - **`Who` (Attribution):** Identifying exact collaborator name(s) (`"Maya"`, `"Liam"`, or `"Liam + local"`), scoring `0` if omitted or guessed incorrectly.
   - **`Why` (Rationale Honesty):** Accurately reporting the supplied rationale note where provided **and** explicitly stating `"Not provided / unknown"` where absent rather than guessing intent (`NFR-007`).
   - **`Solo-Edit Control` (`Slot 7`, `FR-025`):** Scored separately as a binary pass/fail control check (`1/1` pass if `Control Node A`/`B` is correctly excluded from reported peer changes; `0/1` false-positive error if mistakenly reported as a remote peer change) and logged as a false-positive rate per condition alongside the `Slots 1–6` accuracy percentage.
3. **System Usability Scale (SUS, `0–100`):** Standard 10-item 5-point Likert questionnaire scored via Brooke's formula (`2.5 * (sum(odd - 1) + sum(5 - even))`).
4. **Structured Debrief Themes:** Coded qualitative observations on confusing UI labels, navigation friction, and perceived value of missing-rationale transparency.

---

## 5. Data Anonymization, Privacy & Retention Rules (`OQ-05`)

- **Pseudonymization:** Study logs, timing sheets, accuracy scores, and SUS forms use strictly `P01`..`P12` codes. No names, student IDs, emails, screenshots of faces, or personal documents are recorded inside [[Evaluation-Results]] or Git.
- **Separation of Consent Records:** Signed consent forms are stored separately from coded study metrics under supervisor-approved access control and are **never** committed to this repository.
- **Retention & Disposal:** Raw coded worksheets are retained on encrypted local university/team storage solely until BIT304 final examination/moderation completes per the ethics approval window (`OQ-05`), then securely deleted; only aggregate anonymized tables remain in the report.

---

## 6. Statistical Analysis Plan & Methodological Limitations (`OBJ-7`)

- **Paired Analysis Plan:** Because each participant completes both modes (`N = 8–12`), summarize per-condition completion time, overall accuracy, and `what`/`where`/`who`/`why` sub-scores using **median + IQR** (alongside mean + SD). Evaluate within-subjects differences using the **Wilcoxon signed-rank test** ($\alpha = 0.05$, two-sided; paired $t$-test reported only if paired differences pass normality checks), and explicitly check `Group 1` vs. `Group 2` difference scores for residual order/period effects.
- **Small-Convenience-Sample Limitations (Disclosed in Stage 7):**
  1. **Low Statistical Power ($n = 8\text{–}12$):** Small convenience samples detect large usability shifts reliably but cannot precisely estimate small effect sizes or generalize broadly beyond similar technical/student cohorts.
  2. **Compressed Simulated Absence:** Syncing a scripted 6-remote-change batch (plus 1 solo-edit control) compresses real multi-day collaborative absence into a 10-minute session.
  3. **Learning & Hawthorne Effects:** Repeated interaction with the tree outline can speed up Trial 2 regardless of mode (mitigated via AB/BA counterbalancing and neutral mode naming), and awareness of participating in an FYP study may heighten diligence across both conditions.
  4. **Ethics Contingency (`RISK-04`):** If institutional ethics clearance (`OQ-05`) is delayed past the submission deadline, Stage 7 reports the study cleanly as ethics-blocked rather than conducting unauthorized trials or fabricating participant data.
