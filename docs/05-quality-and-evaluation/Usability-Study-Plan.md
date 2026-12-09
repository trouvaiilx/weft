---
title: Usability Study Plan
status: Proposed
created: 2026-12-09
updated: 2026-12-09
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
  GATE["Gate OQ-05: Confirmed Ethics Clearance and Informed Consent"] --> ONB["5-Min Standardized Onboarding and Neutral Sandbox Warm-Up"]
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

---

## 3. Parallel Task Scenarios (`Set A` and `Set B`) & Worksheet Questions

Both `Set A` (e.g., *Software Architecture Specification Outline*) and `Set B` (e.g., *Research Project Planning Outline*) contain `16–20` live hierarchical nodes at `last_seen_heads = H0` and inject a controlled pre-scripted multi-peer offline delta (`H1`) synced via on-demand LAN sync:

| Controlled Change Slot | `Set A` (16–20 Nodes) | `Set B` (16–20 Nodes) | Target Awareness Dimensions |
|---|---|---|---|
| **1. Node Addition (`Add`)** | Peer `"Maya"` adds 1 new subsection beneath an existing branch | Peer `"Maya"` adds 1 new subsection beneath a parallel branch | `What`, `Where`, `Who` |
| **2. Subtree Deletion (`Delete`)** | Peer `"Liam"` deletes a 2-node obsolete section | Peer `"Liam"` deletes a 2-node obsolete section | `What`, `Where` (prior path), `Who` |
| **3. Title Rename (`Rename`)** | Peer `"Maya"` renames 1 existing heading | Peer `"Maya"` renames 1 existing heading | `What` (old vs. new title), `Where`, `Who` |
| **4. Plain-Text Edit (`Edit`)** | Peer `"Liam"` modifies a specific paragraph inside a nested node | Peer `"Liam"` modifies a specific paragraph inside a nested node | `What` (exact text delta), `Where`, `Who` |
| **5. Structural Reparent (`Move`)** | Peer `"Maya"` moves a node across top-level sections | Peer `"Maya"` moves a node across top-level sections | `What`, `Where` (old -> new parent path), `Who` |
| **6. Compound / Conflict + Rationale Mix** | 1 node edited concurrently by `"Liam"` + participant's local baseline (`Move + Edit` or child rescue); 1 edit batch carries an explicit author rationale note (`FR-026`) while other edits carry `"No rationale note provided"` (`FR-028`) | Structurally symmetric multi-author node + 1 explicit author rationale batch + missing-rationale edits | `What`, `Where`, `Who` (both authors), `Why` (supplied note vs. honest `"none provided"`) |

### 3.1 Session Procedure (Approx. 30–35 Minutes per Participant)

1. **Consent & Briefing (5 min):** Verify signed consent form, assign anonymous ID (`P01`..`P12`), and explain both modes neutrally without guiding answers.
2. **Sandbox Warm-Up (5 min):** Participant creates, edits, moves, and syncs a dummy 6-node sample document so basic tree navigation is familiar before timing starts.
3. **Trial 1 (`Set A` under Assigned First Mode, ~8–10 min):** Participant opens `Set A` (with a copy of baseline state or printed baseline snapshot only in Silent-Merge? *Note:* In both modes participants use the live Weft desktop app after clicking `"Sync"`, inspecting the live document—without extra paper cheatsheets—matching real post-absence catch-up workflow). Timer starts immediately after sync finishes and stops when the participant submits the structured change-identification worksheet.
4. **Trial 2 (`Set B` under Second Mode, ~8–10 min):** Same procedure on parallel `Set B` under the opposite mode.
5. **Post-Study SUS & Brief Debrief (5–7 min):** Participant completes the 10-item **System Usability Scale (SUS)** and answers 4 short structured debrief questions.

---

## 4. Quantitative Metrics & Scoring Rubric (`AC-044`)

1. **Task Completion Time (`seconds`):** Elapsed wall-clock seconds from sync completion to worksheet submission per condition.
2. **Change-Identification Accuracy Score (`%` and Sub-Scores):** Each of the 6 remote changes + solo-edit control is graded strictly against a pre-defined objective rubric across four awareness axes:
   - **`What` (Operation Classification):** Correctly identifying add / delete / rename / edit / move / compound conflict.
   - **`Where` (Location & Path):** Identifying exact affected node and old -> new parent path (or prior parent path for deletions).
   - **`Who` (Attribution):** Identifying exact collaborator name(s) (`"Maya"`, `"Liam"`, or `"Maya + local"`), scoring `0` if omitted or guessed incorrectly.
   - **`Why` (Rationale Honesty):** Accurately reporting the supplied rationale note where provided **and** explicitly stating `"Not provided / unknown"` where absent rather than guessing intent (`NFR-007`).
3. **System Usability Scale (SUS, `0–100`):** Standard 10-item 5-point Likert questionnaire scored via Brooke's formula (`2.5 * (sum(odd - 1) + sum(5 - even))`).
4. **Structured Debrief Themes:** Coded qualitative observations on confusing UI labels, navigation friction, and perceived value of missing-rationale transparency.

---

## 5. Data Anonymization, Privacy & Retention Rules (`OQ-05`)

- **Pseudonymization:** Study logs, timing sheets, accuracy scores, and SUS forms use strictly `P01`..`P12` codes. No names, student IDs, emails, screenshots of faces, or personal documents are recorded inside `Evaluation-Results.md` or Git.
- **Separation of Consent Records:** Signed consent forms are stored separately from coded study metrics under supervisor-approved access control and are **never** committed to this repository.
- **Retention & Disposal:** Raw coded worksheets are retained on encrypted local university/team storage solely until BIT304 final examination/moderation completes per the ethics approval window (`OQ-05`), then securely deleted; only aggregate anonymized tables remain in the report.

---

## 6. Statistical Analysis Plan & Methodological Limitations (`OBJ-7`)

- **Paired Analysis Plan:** Because each participant completes both modes (`N = 8–12`), summarize per-condition completion time, overall accuracy, and `what`/`where`/`who`/`why` sub-scores using **median + IQR** (alongside mean + SD). Evaluate within-subjects differences using the **Wilcoxon signed-rank test** ($\alpha = 0.05$, two-sided; paired $t$-test reported only if paired differences pass normality checks), and explicitly check `Group 1` vs. `Group 2` difference scores for residual order/period effects.
- **Small-Convenience-Sample Limitations (Disclosed in Stage 7):**
  1. **Low Statistical Power ($n = 8\text{–}12$):** Small convenience samples detect large usability shifts reliably but cannot precisely estimate small effect sizes or generalize broadly beyond similar technical/student cohorts.
  2. **Compressed Simulated Absence:** Syncing a scripted 6-change batch compresses real multi-day collaborative absence into a 10-minute session.
  3. **Learning & Hawthorne Effects:** Repeated interaction with the tree outline can speed up Trial 2 regardless of mode (mitigated via AB/BA counterbalancing and neutral mode naming), and awareness of participating in an FYP study may heighten diligence across both conditions.
  4. **Ethics Contingency (`RISK-04`):** If institutional ethics clearance (`OQ-05`) is delayed past the submission deadline, Stage 7 reports the study cleanly as ethics-blocked rather than conducting unauthorized trials or fabricating participant data.
