# Bermuda — Read-only technical assessment

**Assessment date:** 17 December 2026
**Repository:** `~/bermuda`
**Branch:** `master`
**Revision:** `865a6c09ba24c536e38162566a0f66df3dbb52fe`
**Latest commit:** Improve KataGo analysis lifecycle, provenance and report workflows
**Application version:** 0.8.4, according to both Cargo manifests
**Working tree:** Clean, with no reported divergence from `origin/master`

I inspected the repository instructions, README, current workplan, architecture, relevant subsystem documentation, Rust implementation, Qt/QML implementation, packaging definitions, existing test code and relevant Git history.

This is a static implementation assessment. I have not exercised the application, measured its performance, executed tests, examined personal data or reproduced reported failures.

I made no changes, created no files, ran no builds or KataGo processes, and did not access the separate research project. The packaging hold has been respected.

---

# Part 1 — Executive summary

## 1.1 Overall judgement

Bermuda has developed into a substantial Go research and study application with a particularly valuable combination of capabilities:

- Professional game research.
- Personal game management.
- Pattern searching and continuation investigation.
- Interactive SGF study and variation editing.
- Persistent KataGo analysis.
- Longitudinal personal-game reporting.
- Integration of human precedent and engine evidence.

The underlying application is considerably more mature than parts of its documentation suggest.

However, the implementation has also accumulated several different generations of functionality, particularly around personal-game analysis, reporting, navigation and storage.

**I would recommend a period of consolidation and correctness work before adding another substantial analytical feature.**

There are three immediate reasons.

### A. Saved analysis ownership is insufficiently protected

I confirmed that removing My Games analysis **can delete matching whole-game analysis used by another project, a professional game or a saved study**.

The recent provenance work improves identification of where analysis originated, but deletion does not use that provenance to establish ownership.

This is the most important finding of the assessment.

### B. The point-loss issue affects almost the entire personal analytical subsystem

The same consecutive-position calculation supplies:

- Whole-game decision rankings.
- Whole-game summaries.
- Report Card.
- Live trends.
- Saved trends.
- Chamber of Horrors.
- Move Map.
- Historical snapshots.
- HTML reports.
- PDF reports.

Win-chance loss is also calculated from consecutive positions, so it shares the underlying methodological concern, although its behaviour and numerical sensitivity differ.

The implementation is internally coherent in several respects. In particular, the mover's perspective is generally handled correctly.

The scientific interpretation of the resulting number is the problem.

### C. Bermuda already preserves much of the evidence needed for future research

The application retains individual KataGo position results, candidate scores, candidate win rates, candidate visits, move histories and significant engine provenance.

The experimental Move Map already calculates a limited same-position candidate comparison.

Consequently, there is a good prospect of investigating alternative calculations using existing saved analysis without immediately requiring wholesale reanalysis.

Whether enough played moves are present among saved candidates remains unknown. That cannot be established from source inspection alone.

## 1.2 Priority findings

| Priority | Finding | Classification |
|---|---|---|
| **P0** | My Games removal can delete analysis shared outside My Games | Confirmed implementation defect |
| **P0** | Study autosaving directly overwrites existing SGF files | Confirmed data-loss exposure |
| **P0** | Game removal commits before dependent queue and analysis maintenance | Confirmed partial-failure exposure |
| **P0** | Managed move-file deletion trusts paths stored in the database | Confirmed integrity exposure |
| **P1** | Consecutive-position estimates are presented as move losses throughout reporting | Confirmed methodology and interpretation concern |
| **P1** | Whole-game and personal summaries use different loss bands | Confirmed inconsistency |
| **P1** | Candidate recommendation selection differs between displays | Confirmed implementation inconsistency |
| **P1** | Latest analysis can supersede more complete or more appropriate analysis | Confirmed selection behaviour |
| **P1** | Completed analysis can prevent higher-budget batch analysis | Confirmed limitation |
| **P1** | OGS import history can survive removal of its particular source occurrence | Confirmed implementation defect |
| **P1** | SGF setup changes occurring during play are flattened during canonical import | Confirmed reconstruction defect for affected SGFs |
| **P1** | Failed database loading can leave startup waiting for success | Confirmed recovery-path deficiency |
| **P1** | Historical reporting has no independent version for the loss calculation | Confirmed compatibility weakness |
| **P2** | Report storage duplicates considerable amounts of evidence | Confirmed design characteristic |
| **P2** | Global analysis lookup and report generation scale poorly | Confirmed algorithmic concern, performance unmeasured |
| **P2** | Remote analysis identity and cost safeguards are incomplete | Confirmed limitations |
| **P2** | Windows restart and PDF header problems remain unresolved | Reported problems requiring reproduction |
| **P3** | Obsolete navigation paths and a hard-coded influence experiment remain | Confirmed maintenance issues |

### Priority definitions

- **P0** — Risk of permanent data loss or corruption.
- **P1** — Incorrect or materially misleading behaviour.
- **P2** — Significant usability or reliability improvement.
- **P3** — Desirable enhancement or maintenance.

A P0 assessment identifies the potential consequence. It does not imply that data loss has already occurred.

---

# Part 2 — Feature-by-feature completeness

The following represents my assessment of the implementation present at the inspected revision. It is not a record of successful execution.

| Feature | Assessment | Recommendation |
|---|---|---|
| Professional database creation | Substantially implemented | Retain and strengthen recovery |
| Professional SGF importing | Mature for supported records | Retain |
| Duplicate detection | Good canonical foundation with source-related limitations | Retain and refine |
| Exact-position indexing | Substantial implementation | Retain subject to usage assessment |
| Pattern search | Mature core feature | Retain |
| Pattern continuation statistics | Valuable with interpretation and filtering limitations | Retain and refine |
| Experimental packed pattern index | Implemented separately from ordinary search | Defer further development |
| Professional catalogue | Substantial implementation | Retain |
| My Games catalogue | Substantial implementation | Retain |
| Player identity and aliases | Useful infrastructure with some ambiguity risks | Retain |
| Personal SGF importing | Implemented with restricted format support | Retain and improve provenance |
| OGS importing | Well-developed first implementation | Retain and correct lifecycle handling |
| Database switching | Implemented with substantial state management | Retain and strengthen testing |
| Database recovery | Partial but meaningful | Expand |
| Board replay | Mature for ordinary game records | Retain |
| External SGF study | Substantial implementation | Retain |
| SGF variations and comments | Substantial implementation | Retain and protect saving |
| Study Library | Substantial implementation | Retain |
| Joseki integration | Useful online and cached implementation | Retain |
| Influence display | Experimental explanatory tool | Review separately |
| Reply-aware influence | Development experiment still active | Retire production harness |
| Local KataGo setup | Strong implementation | Retain |
| Guided CPU installation | Well-developed | Retain |
| Custom GPU operation | Supported through external configuration | Retain |
| Remote/cloud analysis | Real implementation with operational limitations | Continue controlled evaluation |
| Single-position analysis | Substantial implementation | Retain |
| Whole-game analysis | Strong storage and execution foundation | Retain and revise interpretation |
| Candidate investigation | Particularly valuable | Retain and develop |
| Analysis interruption and resume | Strong design in the central analysis engine | Retain |
| Analysis provenance | Recently improved, incomplete ownership semantics | Extend |
| Report Card | Useful workflow, questionable analytical interpretation | Redesign analytical presentation |
| Live trends | Useful longitudinal mechanism | Retain with comparability safeguards |
| Saved groups | Useful for controlled comparisons | Retain |
| Snapshots | Valuable research infrastructure | Retain with storage redesign |
| Weekly reports | Useful for consistent period comparisons | Consolidate |
| Saved report trends | Distinct purpose from live trends | Retain |
| Chamber of Horrors | Useful study-selection tool | Retain and redesign ranking |
| Move Map | Genuine research experiment | Defer expansion |
| HTML reports | Valuable detailed and portable evidence | Retain with lighter export options |
| Native PDF reports | Valuable concise presentation | Retain and correct |
| Decision labelling and longer-term study sets | Incomplete planned functionality | Defer pending evidence model |
| Linux native packaging | Substantial implementation | Retain |
| Flatpak packaging | Substantial with sandbox limitations | Retain alongside native Linux |
| Windows packaging | Implemented, acceptance incomplete | Maintain hold |

---

# Part 3 — Point loss, win-chance loss and candidate evidence

## 3.1 The complete calculation pipeline

The central execution path is:

```text
Game record or Study
        │
        ▼
Reconstructed board positions and move history
        │
        ▼
KataGo AnalysisRequest
        │
        ▼
Independent engine searches at successive positions
        │
        ▼
AnalysisResult
    ├── Root score
    ├── Root win rate
    ├── Root visits
    ├── Candidates
    │     ├── Move
    │     ├── Score
    │     ├── Win rate
    │     ├── Visits
    │     └── Principal variation
    └── Warnings
        │
        ▼
Persistent analysis SQLite database
        │
        ▼
GameAnalysis::decisions()
        │
        ├── Whole-game review
        ├── Personal Report Card
        ├── Live trends
        ├── Chamber of Horrors
        ├── Move Map
        └── Frozen snapshots
                 ├── Saved trends
                 ├── HTML
                 └── PDF
```

The central calculation is located in:

**`src/game_analysis.rs:180–198`**

This is the most important analytical function in the application.

## 3.2 Engine perspective and raw results

Bermuda requests Black-perspective results through the KataGo override:

`reportAnalysisWinratesAs=BLACK`

Source references:

- `src/katago.rs:123–135`
- `src/katago.rs:33–63`
- `src/katago.rs:908–949`

The retained root values include:

- `score_lead`
- `win_rate`
- `visits`
- `current_player`
- `turn_number`
- `candidates`
- `warnings`

Candidate values include:

- Vertex.
- Score lead.
- Win rate.
- Visits.
- Principal variation.

The protocol implementation converts KataGo coordinates into Bermuda coordinates and treats pass separately.

**Assessment:** The decision to preserve numerical engine evidence is sound and should be retained.

## 3.3 Current point-loss calculation

Let:

- \(S_b\) be Black's estimated score lead before the move.
- \(S_a\) be Black's estimated score lead after the move.
- \(c=1\) for Black and \(c=-1\) for White.

Bermuda calculates:

\[
L_{\mathrm{points}}=c(S_b-S_a)
\]

For Black:

\[
L_{\mathrm{Black}}=S_b-S_a
\]

For White:

\[
L_{\mathrm{White}}=S_a-S_b
\]

The implementation uses adjacent result pairs and requires consecutive turn numbers.

**Source:** `src/game_analysis.rs:182–196`.

### What is correct

- The sign changes according to the player who moved.
- The actual played vertex is taken from the recorded move history.
- Position zero is not counted as a played move.
- The move number refers to the position after the recorded move.
- Negative results are retained.
- Missing intermediate positions do not produce a fabricated decision.

### What is scientifically uncertain

The two score estimates come from separate searches.

There is no requirement that the second search reproduce the evaluation of the played candidate from the first search.

An observed change can therefore contain contributions from:

- The move itself.
- Search variation.
- Different candidate exploration.
- Different visit allocation.
- Changes in tactical discovery.
- Different search depth.
- Engine evaluation uncertainty.
- Changes in the estimated continuation.

The implementation establishes a change in estimated score between successive positions.

It does not establish that the entire change was caused by the quality of the played move.

**Classification: P1.**

The consequences are particularly important because the number is subsequently ranked, categorised and aggregated.

## 3.4 Current win-chance-loss calculation

For Black, the calculation is:

\[
L_{\mathrm{win}}=100(W_b-W_a)
\]

For White:

\[
L_{\mathrm{win}}=100((1-W_b)-(1-W_a))
\]

The results are percentage points.

The code also records whether the mover's pre-move winning estimate was at or below 5%.

**Source:** `src/game_analysis.rs:188–196`.

This is correctly expressed from the mover's perspective.

However, the same independent-search concern applies.

### Additional interpretation issues

Win probability is nonlinear.

For example, a substantial score change in a position already evaluated as overwhelmingly won or lost may produce a very small win-rate change.

Conversely, a relatively modest score change near an evenly balanced position may produce a large win-rate change.

This explains why Bermuda can identify entirely different moves as:

- The largest point losses.
- The largest win-chance drops.

That distinction is useful and worth retaining.

The win estimate also represents engine expectations under its assumptions about subsequent play. It cannot directly establish the probability that a particular human player would win against their actual opponent.

The existing explanatory wording in `WholeGameReviewPanel.qml:379` recognises part of this distinction.

### Recommendation

Preserve both measurements as separate observations.

Avoid presenting either as an established measure of personal playing quality until its interpretation has been validated.

## 3.5 Negative losses

Negative point loss is explicitly preserved in the central calculation.

Tests demonstrate that this is intentional:

- `src/game_analysis.rs:847–867`
- `src/game_analysis.rs:1040–1045`
- `src/personal_report.rs:359–360`
- `src/horrors.rs:209–230`

The downstream treatment varies.

| Destination | Treatment of negative point loss |
|---|---|
| Stored raw position evidence | Preserved indirectly through root scores |
| Central decisions | Preserved as a signed value |
| Whole-game decision list | Excluded by positive thresholds |
| Whole-game summary | Clamped to zero for grouping |
| Personal Report Card | Included in the lowest band |
| Live trends | Included in the lowest band |
| Saved trends | Included in frozen lowest-band counts |
| Chamber of Horrors | Generally excluded by minimum-loss conditions |
| Move Map | Plotted at zero, signed value retained in details |
| Detailed snapshot HTML | Signed values can appear |
| PDF summary | Included in the lowest band |

Relevant implementation:

- `bermuda-qt/src/qml/WholeGameReviewPanel.qml:339–343`
- `src/personal_report.rs:18–19`
- `src/horrors.rs:53–55`
- `src/move_map.rs:34–57`
- `bermuda-qt/src/qml/MoveMapDialog.qml:125–137`
- `src/snapshot_html.rs:204–230`

### Scientific consequence

Combining negative values with low positive losses hides potentially useful information about the instability of the calculation itself.

For example, these two sets of measurements produce the same lowest-band count:

| Set A | Set B |
|---:|---:|
| 0.1 | -8.0 |
| 0.2 | -3.0 |
| 0.4 | -1.0 |
| 0.8 | 0.8 |

The interpretations are quite different.

The current categorisation can conceal a high frequency of large negative changes.

### Recommendation — P1

Retain the original signed evidence and make its distribution inspectable.

Useful diagnostic information would include:

- Number and proportion of negative observations.
- Number below a substantial negative threshold.
- Median signed change.
- Distribution of absolute changes.
- Differences by visit budget.
- Differences between moves matching the recommendation and other moves.

These would help establish whether the measurement behaves as intended.

They should initially be treated as research diagnostics.

## 3.6 Confirmed inconsistency in loss bands

The whole-game summary uses:

| Band | Whole-game review |
|---|---:|
| First | Below 1 |
| Second | 1 to below 3 |
| Third | 3 to below 6 |
| Fourth | 6 and above |

Source:

`bermuda-qt/src/qml/WholeGameReviewPanel.qml:893–902`

The personal reporting system uses:

| Band | Report Card and trends |
|---|---:|
| First | Below 1 |
| Second | 1 to below 3 |
| Third | 3 to below 5 |
| Fourth | 5 and above |

Sources:

- `src/personal_report.rs:18–19`
- `bermuda-qt/src/qml/PersonalReportPanel.qml:397–410`
- `bermuda-qt/src/qml/LiveTrends.qml:37`
- `bermuda-qt/src/qml/ReportTrends.qml:29`

A five-and-a-half-point observation is placed in different categories depending on the screen.

**Confirmed defect — P1.**

This inconsistency has presumably survived because whole-game summary categorisation is implemented independently in QML.

The thresholds and their descriptions should eventually have one authoritative definition, including a version identifier.

I would settle the scientific interpretation before deciding what the replacement thresholds should be.

## 3.7 Decision thresholds

| Function | Current threshold or selection |
|---|---|
| Whole-game point-loss list | At least 1 point |
| Whole-game win-chance list | At least 5 percentage points |
| Personal point examples | At least 1 point |
| Personal win examples | At least 5 percentage points |
| Personal examples retained | Up to 20 per list per settings group |
| Already unlikely | Pre-move win estimate at or below 5% |
| Chamber minimum point loss | Default 3 points |
| Chamber count | 1–200 positions |
| Move Map initial loss boundary | 3 points |
| Move Map initial distance boundary | 3 grid spacings |
| Snapshot graphical examples | Up to three distinct games per group |

References:

- `src/game_analysis.rs:195–196`
- `src/personal_report.rs:198–207`
- `src/horrors.rs:29–55,77–87`
- `bermuda-qt/src/qml/WholeGameReviewPanel.qml:194–197,626`
- `bermuda-qt/src/qml/HorrorsDialog.qml:31–53`
- `src/snapshot_html.rs:389–418,574–604`

These are product choices. I found no implementation of a statistical justification for these particular thresholds.

They are reasonable as configurable investigation aids. Their use as implicit quality classifications needs reconsideration.

## 3.8 Candidate recommendation inconsistency

This is a separate confirmed issue from the consecutive-position calculation.

Whole-game review sorts candidate moves by their original visit counts.

**Source:** `bermuda-qt/src/qml/WholeGameReviewPanel.qml:181–192`.

The Move Map chooses:

`before.candidates.first()`

**Source:** `src/move_map.rs:38–46`.

The Chamber of Horrors also chooses the first returned candidate.

**Source:** `src/horrors.rs:69–74`.

The KataGo parser preserves incoming candidate order:

`src/katago.rs:918–940`.

These selection rules are different.

If the first returned candidate does not have the greatest visit count, the application can identify different moves as the recommendation.

The candidate refinement code uses yet another explicit highest-visit selection when selecting the continuation after an investigated move:

`src/game_analysis.rs:591–600`.

**Confirmed inconsistency — P1.**

I cannot establish how often actual saved KataGo responses differ under these rules without inspecting saved data.

### Recommendation

Define explicitly what constitutes the preferred move:

- KataGo's ranking order.
- Highest visit count.
- Highest expected score.
- Highest winning probability.
- Another documented recommendation rule.

These concepts need not identify the same move.

Choose and version the rule appropriate to each analytical purpose. Ensure that every report referring to *the recommendation* uses that decision consistently.

## 3.9 Existing same-position comparison

The experimental Move Map already calculates a second number.

**Source:** `src/move_map.rs:39–55`.

It looks for the played move among the earlier position's saved candidates.

When present, it calculates:

\[
G_{\mathrm{candidate}}=
c(S_{\mathrm{preferred}}-S_{\mathrm{played}})
\]

Both candidate values come from the saved search before the move.

This is stored in the generated presentation data as `candidate_gap`.

The QML distinguishes this from the ordinary consecutive-position loss:

`bermuda-qt/src/qml/MoveMapDialog.qml:130–137`.

This is directly relevant to the concern raised in the assessment request.

### Important limitations

The current implementation:

- Uses the first candidate as the preference.
- Does not require comparable candidate visits.
- Does not impose a minimum candidate visit count.
- Does not calculate a corresponding candidate win-rate difference.
- Does not report aggregate candidate coverage.
- Does not distinguish a candidate based on substantial evidence from one based on very few visits.
- Does not compare the original and refined evidence systematically.
- Continues to use consecutive-position loss for the principal vertical axis.

There is also a wording issue. A negative candidate gap could be displayed as a negative number of points *behind* the first choice.

**Recommendation — P1:** Preserve this experimental comparison as an investigation facility. Do not promote it automatically into the application-wide replacement calculation.

## 3.10 Missing played candidates

An important finding is that KataGo's saved candidate list is not required to contain the played move.

The raw candidate list is retained as returned.

Whole-game review displays a primary selection of five candidates, with additional focused candidates and a user-proposed move handled separately.

**Source:** `WholeGameReviewPanel.qml:181–192`.

This means two different conditions must be distinguished:

1. The played move exists among saved candidates but is outside the displayed top five.
2. The played move is entirely absent from the saved engine response.

The first condition permits retrospective candidate comparison.

The second does not.

Move Map correctly leaves `candidate_gap` unavailable when the played move cannot be found.

### Statistical consequence

The absence of a played candidate is unlikely to be an innocuous missing-data condition in every case.

Unusual moves, low-priority moves and potentially poor moves may be less likely to appear in the retained candidate set.

Calculating a new aggregate only from available played candidates could therefore systematically exclude some of the decisions most worth investigating.

This is a major consideration for any future quality measure.

### Recommendation

Every alternative comparison should eventually report at least:

- Total personal moves.
- Moves with usable pre-move analysis.
- Moves where the preferred candidate is identified.
- Moves where the played candidate is present.
- Moves where the played candidate is absent.
- Moves excluded for insufficient visits.
- Moves excluded for other reasons.

The coverage itself is important evidence.

## 3.11 Differing visits

Bermuda contains several separate concepts of visit count.

| Visit count | Meaning |
|---|---|
| Requested position visits | The configured analysis budget |
| Actual root visits | Visits reported for the position |
| Preferred candidate visits | Search attention allocated to that candidate |
| Played candidate visits | Search attention allocated to the actual move |
| Focused refinement visits | Visits in a separate search after a chosen move |

These should not be treated as interchangeable.

The whole-game summary correctly exposes actual root visits at the current position:

`WholeGameReviewPanel.qml:907–908`.

Candidate rows display candidate visits:

`WholeGameReviewPanel.qml:748–749`.

However, Chamber of Horrors and Move Map attach the configured `max_visits` to their entries:

- `src/horrors.rs:65`
- `src/move_map.rs:53–55`

Personal reporting groups also use requested visit budgets:

`src/personal_report.rs:8–15,173–177`.

The implementation validates root score and win rate but does not generally require every completed root result to reach the configured budget:

`src/game_analysis.rs:665–674,775–781`.

A special case rejects under-budget replies received while stopping.

### Consequence

Two moves labelled as having 1,000 visits may have:

- Different actual root visits.
- Very different preferred candidate visits.
- Extremely different played candidate visits.

A 1,000-visit search might allocate hundreds of visits to one move and very few to another.

A same-position comparison removes one source of instability while leaving this unequal-evidence concern.

**Recommendation — P1:** Distinguish requested budget, actual root visits and candidate-specific visits in analytical evidence and exports.

## 3.12 Deeper candidate investigations

The deeper-search implementation is relevant here.

Sources:

- `src/game_analysis.rs:573–602`
- `src/game_analysis.rs:611–663`
- `bermuda-qt/src/app.rs:576–604`

Bermuda constructs a request by preserving the earlier move history and appending the chosen candidate.

It then performs a separate search **after that move**.

The refined candidate record contains the root evaluation of that resulting position.

The original root position results are retained separately.

For the whole-game presentation, `whole_game_report()` overlays refined candidate values onto the displayed candidate list, preserving original ranking visits.

### Assessment

This is a useful distinction and sensible for interactive study.

However, an original candidate estimate and a focused post-move estimate have different evidential meanings.

A future comparison must avoid silently combining:

- Original search candidate A.
- Separately investigated candidate B.

That would reintroduce part of the methodological concern in another form.

### Additional storage limitation

The refinement table has a primary key consisting of:

- Run ID.
- Turn.
- Vertex.

See `src/game_analysis.rs:405–408,509–514`.

Repeated investigation of the same candidate updates its stored refinement rather than preserving a complete sequence of investigations.

That is acceptable for an operational cache. It limits historical reproducibility of successive investigations.

---

# Part 4 — Is the existing saved evidence sufficient?

## 4.1 Analysis storage

The central store is a per-user SQLite database under the KataGo working directory.

Implementation:

- `bermuda-qt/src/app.rs:5775–5780`
- `src/game_analysis.rs:400–409`

Its principal tables are:

| Table | Purpose |
|---|---|
| `analysis_runs` | Run header, request and provenance |
| `analysis_positions` | Accepted root analysis results |
| `analysis_position_inbox` | Completed results awaiting contiguous promotion |
| `analysis_candidates` | Separately investigated candidate results |

The numerical results are stored as structured JSON.

The ordinary analysis store generally retains original evidence and derives decisions when required.

This is a considerable advantage.

## 4.2 Evidence availability

| Required information | Available in existing ordinary saved runs? |
|---|---|
| Recorded move sequence | Yes |
| Player who moved | Yes |
| Board size | Yes |
| Initial stones | Yes |
| Initial player | Yes |
| Rules | Yes |
| Komi | Yes |
| Requested visits | Yes |
| Actual root visits | Yes |
| Root score | Yes |
| Root win rate | Yes |
| Candidate coordinates | Yes, for returned candidates |
| Candidate score | Yes |
| Candidate win rate | Yes |
| Candidate visits | Yes |
| Candidate principal variation | Yes |
| Original candidate order | Preserved in the returned array |
| Played candidate always present | No |
| Complete search tree | No |
| Explicit uncertainty intervals | No |
| Complete history of candidate refinements | No |
| Engine executable identity | Strong for local runs |
| Network identity | Strong locally, variable remotely |
| Configuration identity | Strong locally, variable remotely |
| Original source ownership | Partial in recent runs |
| Independent loss-calculation version | No |

### Conclusion

Existing analysis is potentially sufficient to calculate and compare multiple alternative observations retrospectively.

It is insufficient to guarantee complete same-position coverage or equivalent search confidence.

The actual extent of usable historical evidence remains an empirical question.

## 4.3 Historical compatibility

Recent provenance additions include:

- Canonical game hash.
- Catalogue project and game reference.
- Study path.
- Original SGF path.
- Whole-game or focused-position scope.

See `src/game_analysis.rs:15–78,269–281`.

Older records are decoded with optional fields and defaults.

Tests include:

- `src/game_analysis.rs:1369–1426`

This is sensible backward-compatible design.

However, the current policy version and the application version do not independently describe the meaning of each derived measurement.

The snapshot schema is currently identified as version 1:

`src/personal_snapshots.rs:276–304`.

### Important future compatibility problem

If the implementation of `GameAnalysis::decisions()` were changed directly:

- Live reports could immediately reinterpret old analysis.
- Whole-game review could show new numerical values.
- Existing frozen snapshots could retain old decisions.
- Their historical report buckets could remain unchanged.
- Saved trends and live trends could become scientifically incompatible.
- Reopening an old game could produce a different assessment from its preserved report.

The same game and same analysis run would then support two distinct interpretations without adequate explanation.

**P1 recommendation:** Separate the following concepts:

1. Analysis evidence format.
2. Engine analysis policy.
3. Measurement definition.
4. Recommendation-selection rule.
5. Threshold set.
6. Report presentation version.

Preserve existing historical decisions under their original definition.

Do not automatically overwrite or relabel them as results of a future measurement.

## 4.4 Recommended research architecture

My design recommendation is to distinguish three layers.

### Layer 1 — Retained evidence

The numerical KataGo results and their provenance.

### Layer 2 — Derived observations

Potentially several calculations derived from the same retained evidence, each explicitly identified.

Examples could include:

- Consecutive score-estimate change.
- Consecutive win-estimate change.
- Same-search candidate score difference.
- Same-search candidate win-rate difference.
- Candidate coverage.
- Visit allocation.

These are possible observations for evaluation. I am not recommending any particular one as the replacement quality calculation.

### Layer 3 — Reports

Presentation and aggregation of observations whose definitions are known.

This arrangement would allow research to proceed without destabilising storage, game review or historical reports.

---

# Part 5 — Assessment of reports and analytical displays

## 5.1 Report inventory

| Report or display | Main purpose | Judgement |
|---|---|---|
| Whole-game score graph | Follow estimated game balance | Retain |
| Whole-game win graph | Follow changes in winning prospects | Retain |
| Whole-game decision list | Find positions to investigate | Retain and revise terminology |
| Whole-game summary | Compare distributions by colour | Retain provisionally |
| Candidate moves | Investigate alternatives | Strongly retain |
| Report Card overview | Show coverage and recent performance evidence | Retain and redesign |
| Analysed games list | Reopen saved work | Retain |
| Awaiting analysis list | Manage pending work | Retain |
| Live trends | Explore current personal evidence over time | Retain |
| Saved groups | Define reproducible cohorts | Retain |
| Snapshot reports | Preserve a particular state of evidence | Retain |
| Weekly reports | Produce consistent chronological cohorts | Consolidate |
| Saved trends | Compare frozen historical evidence | Retain |
| Chamber of Horrors | Select decisions for further study | Retain and redesign |
| Move Map | Explore geometric relationship with recommendations | Defer expansion |
| Snapshot HTML summary | Read and print an analytical overview | Retain |
| Snapshot HTML detailed tables | Investigate individual observations | Retain |
| Embedded analysis downloads | Transfer or inspect underlying evidence | Make optional |
| Native PDF | Produce concise portable reports | Retain |
| Chamber printable HTML | Produce study material | Retain |
| Influence diagrams | Explore board characteristics | Review experimentally |

## 5.2 Whole-game review

**Implementation:**

- `src/game_analysis.rs`
- `bermuda-qt/src/app.rs:576–604`
- `bermuda-qt/src/qml/WholeGameReviewPanel.qml`

This is one of the application's most useful features.

Its principal strengths are:

- Direct relationship between estimates and the board.
- Navigation to the position before a decision.
- Separate win and score graphs.
- Visibility of the actual played move.
- Ability to try candidates.
- Deeper investigation.
- Ability to save useful candidates and continuations into a study.
- Preservation of partial analytical work.

The candidate-saving implementation records analysis details in the inserted SGF comment, including focused provenance where available.

`bermuda-qt/src/app.rs:2862–2895`.

### Concerns

- The ranked list encourages an interpretation stronger than the underlying calculation supports.
- The word *best* can imply a more definitive conclusion than a search recommendation.
- Summary bands differ from personal reporting.
- The user must open secondary controls to understand some of the analytical assumptions.
- A displayed focused result can sit alongside original candidate values.

### Recommendation

Retain this as the principal analytical investigation workspace.

Make the distinction between the original position search and subsequent investigation visually unambiguous.

## 5.3 Report Card

The report generation implementation is in:

`src/personal_report.rs`.

It:

- Identifies games belonging to the personal identity.
- Deduplicates canonical game IDs.
- Determines personal colour.
- Selects games by limit or explicit selection.
- Loads saved whole-game evidence.
- Calculates coverage.
- Groups analysis settings.
- Derives personal decisions.
- Produces bucket counts and ranked examples.

### Confirmed presentation change

The back end still groups results by analysis settings.

However, the Report Card QML combines those groups into a single overview:

`bermuda-qt/src/qml/PersonalReportPanel.qml:75–82`.

The explanatory label acknowledges mixed budgets and komi:

`PersonalReportPanel.qml:417–423`.

Older documentation states that aggregates do not mix settings:

`docs/my-games-report-card.md:23–35`.

The latest workplan describes the combined presentation, so this appears to be a deliberate subsequent product decision.

### Concern — P1

Pooling results from different:

- Engines.
- Networks.
- Configurations.
- Visit budgets.
- Rules.
- Komi values.
- Levels of game completeness.

can change the displayed proportions independently of any change in the player's decisions.

The fact that the mixture is disclosed is helpful, but disclosure alone does not make the observations comparable.

### Useful aspects to retain

- Overall analysis coverage.
- Identified and unidentified counts.
- Pending and partial work.
- Direct reopening of analysed games.
- Recent-game selection.
- Batch analysis controls.

### Functionality worth reconsidering

The back end still generates capped ranked example lists, although the current overview mainly presents aggregate bars and games.

The default-game selection uses the capped win-example lists:

`PersonalReportPanel.qml:92–103`.

A game can contain a qualifying win-chance drop yet have none of its examples in the group-wide top 20. The default selection can consequently fall back to move one.

This deserves a clearer distinction between choosing the largest event **within a game** and finding an event from a cross-game ranked list.

## 5.4 Live trends

Sources:

- `bermuda-qt/src/qml/LiveTrends.js`
- `bermuda-qt/src/qml/LiveTrends.qml`

The implementation includes:

- Date validation.
- Date ranges.
- Individual-game and grouped views.
- Handling of empty periods.
- Per-game and aggregated bucket counts.
- Visit-budget information.
- Comparable analysis groups.
- An all-settings option.

The live trends use all available My Games evidence for their own selected period, while the main Report Card can use a recent or explicitly selected subset.

This is a legitimate distinction, but potentially confusing.

**References:**

- `PersonalReportPanel.qml:462–469`
- `LiveTrends.js:7–13,63–131`
- `LiveTrends.qml:16–30`

### Good implementation decisions

The trend calculation uses summed counts divided by assessed moves.

It avoids simply averaging percentages from differently sized games.

It also distinguishes missing evidence from a genuine zero percentage.

### Statistical limitations

The default analysis selection is all settings:

`LiveTrends.qml:24`.

The comparable-settings implementation omits komi:

`LiveTrends.js:21–31`.

This is an explicit pooling decision.

Additional issues include:

- Long games contribute more observations than short games.
- Partial games can overrepresent openings.
- The distribution of game lengths can change over time.
- Opponents and ranks may vary.
- Handicap circumstances may vary.
- Search budgets may change with hardware.
- Newer analysis can replace previously selected evidence.
- Different moves within a game are statistically related.

Therefore, a rising proportion of low estimated losses does not by itself demonstrate improvement.

### Recommendation

Retain Live Trends, but describe it as a view of selected analytical observations over time.

Display clearly:

- Number of contributing games.
- Number of assessed moves.
- Partial-game contribution.
- Missing evidence.
- Analysis settings and changes.
- Whether unlike settings have been pooled.

Comparable analysis should be the preferred interpretation route.

## 5.5 Saved groups and frozen snapshots

The snapshot implementation has genuine research value.

A group captures membership and game representations.

A snapshot captures:

- Group.
- Game representations.
- Saved runs.
- Derived decisions.
- Report summaries.
- Creation time.
- Schema information.

Sources:

- `src/personal_snapshots.rs:182–218`
- `src/personal_snapshots.rs:231–289`

The central analysis store uses a read transaction when freezing the latest evidence:

`src/game_analysis.rs:451–464`.

This is good practice.

The archive prevents ordinary updates to immutable groups and snapshots using SQLite triggers:

`src/personal_snapshots.rs:167–180`.

### Why these features are worth retaining

Live reports answer:

> What does the currently selected evidence show?

Frozen snapshots answer:

> What evidence and interpretation were available when this report was created?

These are distinct research questions.

Snapshots permit controlled comparison of:

- Previous and later analysis.
- Different engines.
- Different networks.
- Different visit budgets.
- Different player-identification decisions.
- Changes in the reporting methodology.

Removing snapshots simply because live reports exist would discard useful functionality.

## 5.6 Snapshot storage and removal

There is considerable duplication.

A group's stored game representation is copied into each snapshot. The snapshot then includes full analysis runs, separately retained decisions and calculated report summaries.

A new snapshot can duplicate most of an earlier snapshot.

### Confirmed removal behaviour

Removing reports and groups creates tombstone records.

`src/personal_snapshots.rs:309–324`.

Replacing reports with weekly reports also tombstones old records:

`src/personal_snapshots.rs:412–421`.

The previous evidence remains physically stored.

### Consequences

- Removal from the library does not reclaim the majority of its space.
- Repeated weekly regeneration can accumulate substantial hidden data.
- A user may believe removed information has been erased.
- Backup size can grow significantly.
- Repeated analysis can be copied many times.
- Reopening archive listings may become more expensive.

There is a valid reason for immutable historical evidence and recovery protection. The current implementation does not provide a sufficiently explicit retention model.

### Recommendation — P2

Distinguish:

- Hide or archive.
- Remove from the visible library.
- Permanently delete preserved evidence.
- Reclaim unused storage.

Consider immutable content-addressed analysis records shared by snapshots, with explicit references.

That design would require reliable ownership protection first. It would be premature to deduplicate historical copies without establishing safe retention semantics.

## 5.7 Weekly reports

Weekly reporting supplies consistent chronological periods and handles a remembered anchor.

The replacement operation:

- Recomputes the preview.
- Verifies that the preview still matches.
- Uses a transaction in the snapshot database.
- Preserves previous archived evidence through tombstones.

`src/personal_snapshots.rs:378–439`.

Tests explicitly cover rollback and stale previews:

`src/personal_snapshots.rs:534–623`.

This is relatively careful implementation.

### Concern

Weekly generation currently has the ability to replace all visible groups and reports, including manually created research groups.

The QML confirmation explicitly explains this:

`PersonalSnapshotsDialog.qml:122–123,388–405`.

Even with preserved underlying data, this is a substantial disruption to the user's organisation of evidence.

### Recommendation

Keep weekly grouping, but treat it as one way to define report cohorts.

Avoid making weekly report generation replace unrelated manually curated research groups.

## 5.8 Saved trends

Saved trends operate from preserved bucket counts and reconstruct comparable provenance groups.

References:

- `src/personal_snapshots.rs:59–87`
- `bermuda-qt/src/qml/SnapshotTrends.js:1–74`
- `bermuda-qt/src/qml/ReportTrends.qml:22–55`

The implementation:

- Rejects malformed bucket totals.
- Avoids duplicate game contributions when combining groups within a snapshot.
- Preserves chronological gaps.
- Rejects uncertain group identity in several circumstances.
- Uses assessed moves as the denominator.

This is worthwhile functionality.

### Concern

A saved trend series can still compare reports with overlapping membership, reanalysed games or changing methodological assumptions.

A graph of those reports can look like a chronological player-performance series even when some points represent the same games analysed differently.

### Recommendation

Retain the existing comparison capability.

Explicitly distinguish:

- Different games played at different times.
- The same games analysed again.
- Overlapping groups.
- Different analysis policies.
- Different measurement definitions.

The second category is especially useful for validating analysis stability.

## 5.9 Chamber of Horrors

Sources:

- `src/horrors.rs`
- `bermuda-qt/src/horrors_model.rs`
- `bermuda-qt/src/qml/HorrorsDialog.qml`

Its actual function is selecting a manageable collection of personal decisions for further investigation.

The valuable elements are:

- Date selection.
- Configurable collection size.
- One move per game.
- Review tracking.
- Hiding reviewed decisions.
- Direct investigation.
- Printable diagrams.

These features turn analytical evidence into practical study material.

### Confirmed selection behaviour

The point-loss minimum applies even when the ranking metric is win-chance drop.

`src/horrors.rs:53–55`.

With the default three-point minimum, a move that loses 30 percentage points of estimated winning chance but only two estimated points will be excluded.

A move losing four estimated points and a fraction of a percentage point can qualify for win-chance ranking.

This is consistent with the Chamber's documented design, but it makes the meaning of *largest win-chance drops* dependent on a second measurement.

### Recommendation — P1

Make the cross-filter explicit and optional.

The Chamber should eventually be capable of selecting study material by different independent criteria, including:

- Score-estimate change.
- Win-estimate change.
- Disagreement with the recommendation.
- Missing played candidates.
- Uncertain evidence.
- User-saved decisions.

I would retain this feature. It has more direct practical study value than several aggregate reports.

## 5.10 Chamber review-marker identity

The Chamber constructs a review key from:

```text
game_id : move_number
```

`src/horrors.rs:57–63`.

The QML adds the project path:

`HorrorsDialog.qml:35–53`.

The games table uses `INTEGER PRIMARY KEY`:

`src/database.rs:45–52`.

The insert code uses ordinary SQLite-generated game IDs:

`src/importer.rs:281–309`.

SQLite row IDs can be reused following deletion, particularly when the highest existing ID is deleted.

Consequently, a newly imported different game can potentially inherit an old game's reviewed decision marker.

**Confirmed identity weakness — P1.**

The newly available canonical game hash provides a better basis for stable review identity, together with move number and any necessary position fingerprint.

## 5.11 Move Map

The Move Map is explicitly experimental.

Its current purpose is to explore the relationship between:

- Distance from the recommended move.
- Estimated consecutive-position point loss.

The distance calculation uses Euclidean distance between board coordinates.

`src/move_map.rs:7–13`.

Passes are excluded, and missing recommendations are counted as omitted.

The implementation correctly warns that distance does not establish strategic purpose:

`MoveMapDialog.qml:137`.

### Evaluation

The map is interesting, but its principal interpretation depends on both:

1. The reliability of the point-loss calculation.
2. The usefulness of geometric distance as a description of strategic similarity.

A nearby move can have a completely different purpose. A distant move can be strategically equivalent or superior.

I would not invest heavily in the current quadrant analysis.

Nevertheless, the existing ability to display a same-position candidate gap gives Move Map a useful potential role as a research diagnostic.

### Recommendation

**Defer expansion.**

Retain temporarily for evaluation. Decide later whether it should:

- Become a small candidate-comparison diagnostic.
- Remain a geometric investigation tool.
- Be retired if it does not produce useful study discoveries.

## 5.12 HTML reports

The snapshot HTML implementation is extensive.

`src/snapshot_html.rs`.

It includes:

- Summary information.
- Coverage charts.
- Loss-band charts.
- Highlighted decisions.
- Individual game information.
- Score graphs.
- Personal decision tables.
- Engine provenance.
- Downloadable SGF.
- Downloadable analysis JSON.

The detailed table and graphical summary have genuine complementary purposes.

### Confirmed source of excessive HTML size

Each included game can embed a pretty-printed copy of its complete analysis as a percent-encoded data URL.

`src/snapshot_html.rs:245`.

Each game also contains an embedded SGF download:

`src/snapshot_html.rs:182`.

The analysis JSON can include all saved position results, candidates and principal variations.

The latest workplan records earlier measurements attributing most HTML size to these downloads. I confirmed the mechanism from source but did not independently measure the size.

### Additional privacy concern

The exported run JSON can include:

- Local executable paths.
- Model paths.
- Configuration paths.
- Original SGF paths.
- Project paths.
- Study paths.
- Remote engine details.

These fields are retained in provenance and serialised as part of the run.

A person sharing a visually ordinary HTML report may unknowingly share considerably more information.

**Recommendation — P1 for disclosure, P2 for storage redesign.**

Offer distinct export choices:

- Lightweight readable HTML.
- Detailed HTML.
- Complete evidence archive.
- Shareable report with local paths and unnecessary identifying metadata omitted.

The complete evidence option remains valuable for research.

## 5.13 PDF reports

There are at least two materially different PDF routes.

### Native snapshot PDF

Implemented through:

- `src/snapshot_html.rs:570–615`
- `bermuda-qt/src/personal_snapshot_model.rs:184–193`
- `bermuda-qt/src/report_pdf.h`

The native implementation uses Qt's PDF writer and `QSaveFile`.

The transactional output handling is a particular strength.

It produces summary material, charts and selected board diagrams.

### Browser print-to-PDF

The HTML snapshot and Chamber reports also support browser printing.

The Chamber HTML is generated by:

`src/horrors.rs:115–131`.

The resulting PDF is then governed by browser printing behaviour and print CSS.

### Reported header problem

The native PDF uses explicit page dimensions, manually positioned content and separate footer handling.

`report_pdf.h:19–65,135–173`.

It draws the main report heading during initial rendering. Subsequent pages are generated by `room()` and do not automatically repeat the complete initial heading.

The browser route uses different markup and rendering.

I cannot identify the reported header defect conclusively without an affected example and its export route.

**P2 — Reproduction required.**

The appropriate first investigation is to establish:

- Native PDF or browser print.
- Snapshot or Chamber.
- First page or subsequent page.
- Long title or ordinary title.
- Operating system and fonts.
- Whether the problem is clipping, overlap, omission or an incorrect title.

There is no basis from source inspection alone to attribute the reported problem to one particular renderer.

---

# Part 6 — Database integrity, ownership and recovery

## 6.1 Critical finding — Cross-project analysis deletion

**Priority P0. Confirmed.**

This deserves a detailed explanation.

### Where analysis is stored

The QML and Qt bridge use a common per-user KataGo working directory:

`bermuda-qt/src/app.rs:5775–5780`.

Multiple analysis entry points use the same file:

```text
game-analysis.sqlite3
```

Examples include:

- `bermuda-qt/src/app.rs:2971`
- `bermuda-qt/src/app.rs:3011`
- `bermuda-qt/src/app.rs:3044`
- `bermuda-qt/src/app.rs:3101`
- `bermuda-qt/src/game_list_model.rs:345–347`
- `bermuda-qt/src/horrors_model.rs:48,71`
- `bermuda-qt/src/personal_snapshot_model.rs:150–183`

Saved whole-game analysis is shared across the application.

### How My Games removal works

The removal entry point opens the personal project:

`bermuda-qt/src/app.rs:1635–1652`.

It calls:

`src/personal_game_removal.rs:8–34`.

That function:

1. Loads the game being removed.
2. Obtains its analysis history.
3. Removes its source occurrence.
4. Enumerates the remaining games in that project.
5. Reconstructs their histories.
6. Determines whether a remaining game matches.
7. Removes the associated paused batch work if appropriate.
8. Potentially deletes matching analysis.

The critical limitation is that the retained-game enumeration comes from the supplied personal project alone.

### How analysis deletion works

`src/game_analysis.rs:348–382`.

The deletion function compares:

- Board size.
- Initial player.
- Initial stones.
- Entire move sequence.
- Whole-game scope.

It then deletes all matching:

- Candidate investigations.
- Inbox results.
- Accepted position results.
- Run headers.

It does not consult:

- Other database projects.
- Professional catalogue ownership.
- Saved Study Library references.
- Open external SGF references.
- Other retained uses of the same history.
- The recently added catalogue provenance.
- The original source of each run.
- A complete set of registered analysis owners.

### Concrete failure scenario

Consider the following sequence.

1. A professional game is analysed.
2. The matching game is subsequently imported into My Games.
3. My Games discovers the saved whole-game analysis through its matching history.
4. The My Games occurrence is removed.
5. No other personal game has the same history.
6. The default analysis-deletion option remains checked.

The analysis-deletion implementation can remove the original professional-game analysis.

The same issue exists if the run originated from an otherwise independent saved study with an identical move history.

This is a direct consequence of the examined control flow. It does not depend on proving that such duplicate histories currently exist in your library.

### Additional concern — Default choice

The QML sets the delete-analysis checkbox to checked when coverage is known to exist:

`Main.qml:3931–3936`.

If coverage lookup fails and the coverage entry is unavailable, the code also takes the conservative assumption that analysis exists, but then selects deletion by default.

The confirmation states that shared analysis is retained when another My Games game depends on it:

`Main.qml:4062–4071`.

That statement only describes sharing within My Games.

It does not warn about other uses of the same global analysis.

### What is protected

The examined deletion code does protect:

- Runs with `focus_turn` set.
- Matching histories retained elsewhere within the personal project.
- Physical SGF Study Library documents.
- Independently copied frozen snapshot evidence.
- Original external SGF files, assuming ordinary valid managed paths.

However, the ability to reopen the matching live whole-game analysis from a professional game or saved study can be lost.

Candidate refinements attached to a deleted whole-game run are also deleted.

### Why the provenance changes do not solve this

The run key is derived from the request, analysis policy and engine identity.

`src/game_analysis.rs:269–281`.

Origin metadata is descriptive and does not affect that key.

`AnalysisStore::restore()` preserves the original stored provenance:

`src/game_analysis.rs:411–417`.

Consequently, a single analysis run can be reused by multiple owners while describing only its recorded origin.

An origin is insufficient to represent all current owners.

### Existing test coverage

`src/personal_game_removal.rs:44–96` checks shared histories created by two sources within one project.

`src/game_analysis.rs:807–841` checks matching, retained and focused runs.

These are useful tests, but they do not establish protection across independently retained projects and saved studies.

### Recommendation

The immediate design priority should be to separate:

- Removing a game from My Games.
- Removing an association with an analysis run.
- Permanently deleting analytical evidence.

Until ownership is established reliably, ambiguous or shared analysis should be preserved.

A future implementation could maintain explicit many-to-many associations between analysis runs and their users.

Historical runs with incomplete provenance must be handled conservatively.

This recommendation should precede storage consolidation or any automated analysis cleanup.

## 6.2 Partial failure during game deletion

**Priority P0. Confirmed exposure.**

The underlying removal of a source is transactional inside `GameStore`.

`src/game_store.rs:102–181`.

For the final source occurrence:

1. The source row is deleted.
2. The canonical game row is deleted.
3. The database transaction commits.
4. The move file is removed.

The move-file deletion is outside the SQLite transaction.

Further operations occur later in `personal_game_removal.rs`.

| Stage | Can already have committed when a later stage fails? |
|---|---|
| Delete source occurrence | Yes |
| Delete final game metadata | Yes |
| Delete managed move file | Yes |
| Reconstruct other games | Subsequently performed |
| Adjust paused queue | Subsequently performed |
| Delete shared-store analysis | Subsequently performed |

A failure reading another retained game's move file can occur after the requested game has already been removed.

A failure opening the analysis database can occur after source removal and queue maintenance.

A user can consequently receive a generic removal failure after some or most of the removal has succeeded.

The UI refreshes the catalogue after failure:

`Main.qml:3967–3971`.

This helps reveal the resulting state but does not make the overall operation atomic.

### Further operational limitation

The removal function reconstructs every remaining game.

This happens even when analysis deletion is not selected, because the paused queue dependency is also being checked.

An unrelated damaged game can therefore cause removal maintenance to fail.

### Recommendation

A robust recovery design should include:

- Preflight dependency checks.
- A durable record of the removal operation.
- Clear separation of completed and outstanding steps.
- Idempotent recovery.
- Explicit partial-success messages.
- Safe retry after restart.

A single SQLite transaction cannot make independent databases and filesystem operations automatically atomic. The application needs an explicit recovery strategy across those boundaries.

## 6.3 Managed move-file deletion paths

`src/game_store.rs:108–128,160–178`.

The move file recorded in the metadata database is joined to the managed database root and then removed.

I did not find a corresponding containment check in this removal path.

A damaged or incorrectly constructed metadata entry could therefore direct file handling outside the intended managed move-file area.

Normally the importer creates appropriate hash-derived relative paths:

`src/importer.rs:120–129`.

The concern relates to corrupted, manually moved or otherwise inconsistent project metadata.

**P0 defensive recommendation:** Validate that a deletion target belongs to the expected managed move-file hierarchy and matches its canonical game identity before removing it.

This is a preventive integrity finding. I have no evidence of an affected database.

## 6.4 Database creation

`src/project_manager.rs:14–38`.

Project creation:

- Refuses an existing root.
- Creates the directory structure.
- Initialises the metadata database.
- Writes project configuration.

The refusal to overwrite an existing project is good.

However, a failure after creating the root directory can leave an incomplete directory that subsequently prevents normal creation at the same destination.

The Qt database-operation bridge creates the project before recording the continuation task:

`bermuda-qt/src/database_operation_model.rs:598–624`.

A failure between those operations can leave a new project without its expected continuation instructions.

**P2 recommendation:** Distinguish an incomplete managed creation from an existing valid project, and offer a safe recovery route.

## 6.5 Canonical game identity and duplicate handling

Canonical identity is a strong part of Bermuda.

`src/canonical.rs:19–43`.

It is based on game content, including the initial board and move sequence, while excluding ordinary descriptive metadata.

This permits different SGF sources of the same game to share one canonical game record.

### Advantages

- Reduces duplication.
- Preserves source associations.
- Avoids counting overlapping collections as independent games.
- Supports shared analysis discovery.
- Separates game identity from file location.

### Inherent limitation

Identical move histories do not necessarily establish that two records represent the same historical event.

This matters especially for:

- Short games.
- Truncated games.
- Repeated teaching sequences.
- Studies.
- Frequently repeated openings.
- Games with contradictory metadata.
- Games with different rules or komi.

The canonical hash deliberately omits much of this metadata.

That is useful for content deduplication, but the application needs to preserve the distinction between:

- Identical game content.
- Identical historical occurrence.
- Identical analytical request.
- Identical ownership.

Those are currently conflated in some reporting and deletion paths.

## 6.6 Changed files at an existing source location

**Confirmed behaviour — P1.**

`src/importer.rs:137–151`.

When an existing source and path are found, the importer checks whether the current canonical hash matches the recorded game before undertaking limited rank recovery.

Regardless of whether the canonical hash matches, it subsequently returns `AlreadyImported`.

This means a changed SGF at the same source locator can be reported as already imported even though its move history is now different.

The previous data is protected from accidental replacement, which is valuable.

However, the distinction between an unchanged duplicate and changed source content is lost.

The OGS importer contains a more explicit changed-record check:

`src/ogs_import.rs:422–441`.

### Recommendation

Report a changed source record as a separate outcome.

Preserve the existing game and require a deliberate decision about importing the changed record.

## 6.7 Import transactions and move files

`src/importer.rs:130–196`.

The implementation opens a transaction, performs canonical and source checks, writes the managed move file for a new game, inserts metadata and commits.

The move file is written before the database transaction commits.

`src/move_file.rs:34–74` writes through a buffered file writer and flushes it.

### Failure cases

- A later database failure can leave an orphaned move file.
- A process interruption can leave a partially written move file.
- A filesystem durability failure can affect the move file independently of SQLite.
- The code does not provide a unified audit proving that every canonical database row has a corresponding valid managed file.

The repeated, hash-derived path makes some recovery possible.

Nevertheless, this is a data-integrity boundary worth strengthening.

**P0/P2 recommendation:** Treat canonical move data as essential user data. Provide atomic move-file publication and a consistency audit for missing, truncated, mismatched and orphaned files.

## 6.8 Schema migration

`src/database.rs:249–272,614–683`.

The schema migration implementation has several good properties:

- Foreign keys are enabled.
- Older versions have explicit migration steps.
- A write lock is acquired before migration.
- The schema version is re-read after acquiring the lock.
- Newer unsupported schemas are rejected.
- Migration changes commit transactionally.

There are migration-specific tests in `src/database.rs`.

The main metadata database is better protected than several adjunct storage formats.

### Limitation

Analysis databases, snapshot archives, queue manifests and JSON analysis headers have distinct and less comprehensive compatibility mechanisms.

For upgrades, the application should eventually provide an inventory of all data formats and their compatibility requirements.

## 6.9 Exact-position indexing

References:

- `src/indexer.rs:143–231`
- `src/indexer.rs:528–687`
- `src/index_build.rs`

The implementation supports:

- Per-game replay.
- Transactional index replacement.
- Index version checking.
- Identifying games requiring indexing.
- Bulk index construction.
- Progress and cancellation.
- Finalisation work.

The build and recovery design recognises that completed game records should remain usable during subsequent index preparation.

This is a solid foundation.

### Important architectural distinction

Ordinary rectangular pattern searching does not simply query the precomputed exact-position table.

It reads stored games and performs replay-based pattern searching.

`src/pattern_search.rs:1260–1319`.

The separate experimental packed-pattern index is also not the primary search path.

Consequently, the application should explain accurately what each index accelerates and why it is being built.

Before making exact-index creation mandatory for every user workflow, its real benefits and storage costs should be established from usage.

## 6.10 Database task recovery

`src/database_task.rs:1–61`.

The application records unfinished import and index work in a separate SQLite file.

Import recovery re-scans with completed game transactions acting as checkpoints.

The Qt bridge persists task stages and clears the task after successful completion.

`database_operation_model.rs:704–708,746–816,845–851`.

This is a sensible implementation of recoverable long-running operations.

### Remaining limitations

- The task describes work to resume, rather than complete filesystem integrity.
- It does not replace backup or repair mechanisms.
- It cannot recover a missing original import directory.
- It does not make initial project creation fully atomic.
- It does not establish that every interrupted deletion is recoverable.

## 6.11 My Games file imports

`src/personal_import.rs:18–49`.

The personal importer:

- Processes selected files serially.
- Supports cancellation between files.
- Rejects multi-game collections.
- Rejects records without moves.
- Uses canonical hashes as source locators.
- Re-attempts indexing on duplicate imports.
- Reports per-file problems.

### Advantages

- Reimporting can recover missing indexing work.
- Existing game analysis is preserved.
- Duplicate game contents are recognised despite different filenames.

### Limitation

The canonical hash is used as the source locator for ordinary personal imports.

This sacrifices the original filename and filesystem location as a source association in that import route.

The application should distinguish between privacy-conscious content identification and complete original-source provenance.

The current recent provenance additions cannot reconstruct an original SGF path that was never recorded.

## 6.12 OGS importing

`src/ogs_import.rs`.

The OGS implementation includes:

- Account identification.
- Stable remote identifiers.
- Date selection.
- HTTP timeout and retry handling.
- Cancellation.
- Eligibility filters.
- Duplicate handling.
- Preservation of downloaded SGF bytes.
- Explicit indexing.
- Import-history records.

The design deliberately records successful remote imports after ingestion and indexing complete.

`src/ogs_import.rs:445–476`.

This allows useful retry behaviour.

### Confirmed OGS source-removal problem

The OGS history table is linked to `games.id`:

`src/ogs_import.rs:45–58`.

Its successful-import check joins that history to the canonical game:

`src/ogs_import.rs:399–411`.

When a particular source occurrence is removed, `GameStore::remove_source()` retains the canonical game if other sources still exist:

`src/game_store.rs:128–149`.

Therefore:

1. A game is imported locally.
2. OGS subsequently attaches its own source occurrence.
3. The OGS source occurrence is removed.
4. The local source remains.
5. The canonical game remains.
6. The OGS successful-import history remains.
7. A later OGS fetch can skip the removed occurrence.

This is inconsistent with the expectation that deliberate removal permits deliberate refetch.

**P1 recommendation:** Associate remote import history with the relevant source occurrence, or explicitly reconcile history when that occurrence is removed.

### Further risk

The original downloaded SGF is retained within the OGS history record. Removing the final canonical game can cascade-delete that retained copy.

This needs to be distinguished in the UI from preserving an original external SGF file.

## 6.13 Player identity

The identity system is essential for personal reporting.

The Report Card uses source metadata to establish whether the recognised personal identity occurred as Black or White.

`src/personal_report.rs:96–119`.

The snapshot game catalogue retains ambiguity states:

`src/personal_snapshots.rs:115–157`.

Games where both colours resolve to the personal identity are separated from unambiguous personal decisions.

This is good.

### Remaining concerns

- Source-specific identity mappings can conflict.
- A game matching the personal identity through one source may obtain its displayed metadata from another.
- Duplicate-source dates may disagree.
- Rank evidence may vary between sources.
- Changes to name associations can alter live report membership.

The frozen snapshot approach is particularly valuable here because it can preserve the identity decision made at capture time.

---

# Part 7 — Pattern search, board reconstruction and study

## 7.1 Pattern search

The pattern-search implementation is one of Bermuda's strongest assets.

Relevant sources include:

- `src/pattern.rs`
- `src/pattern_search.rs`
- `src/occurrence_context.rs`
- `src/search.rs`
- `bermuda-qt/src/search_result_model.rs`

The implementation includes:

- Rectangular board selection.
- Exact matching of selected points.
- Wildcard behaviour.
- Transformations and reflections.
- Colour-reversal options.
- Board-edge constraints.
- Handicap filtering.
- Move-number limits.
- Continuation distributions.
- Result filtering.
- Deferred occurrence reconstruction.
- Cancellation.
- Parallel game batches.

### Appearance handling

`src/pattern_search.rs:1040–1094`.

Consecutive positions containing the same matching pattern are consolidated into an appearance span.

This prevents a stable pattern remaining on the board for many moves from automatically being counted as many independent appearances.

The identity includes:

- Game.
- Location.
- Transformation.
- Colour assignment.

This is an important and useful design decision.

### Parallel behaviour

`src/pattern_search.rs:1279–1320`.

Workers replay and search games in parallel. Their results are consumed in the original game order.

This supports deterministic presentation despite parallel execution.

### Statistical interpretation

Continuation distributions are based on appearances, while some result filters select supporting games.

`src/pattern_search.rs:1327–1378`.

A single game may contain more than one relevant appearance.

Therefore:

- Number of appearances.
- Number of matching games.
- Number of supporting games.
- Number of next moves.

can legitimately differ.

The UI should make the denominator explicit wherever percentages or frequencies are shown.

## 7.2 Continuation filtering

The result model maintains the original rows and filters the displayed rows:

`bermuda-qt/src/search_result_model.rs:634–658`.

It recalculates outcome summaries for filtered rows.

The imported continuation distribution is retained separately.

### Potential interpretation issue — P1/P2

A user applying metadata filters may reasonably expect all displayed continuation statistics to refer to the newly filtered population.

The examined filter path does not itself recalculate the complete next-move distribution.

This may be intentional, particularly when a continuation is serving as the filter used to select games.

The UI should distinguish clearly between:

- Continuations from the original search.
- Continuations from the currently filtered result set.

This requires a targeted UI reproduction before classifying every presentation as incorrect.

## 7.3 Experimental packed-pattern index

Relevant sources:

- `src/pattern_index.rs`
- `src/pattern_index_format.rs`
- `src/pattern_index_build.rs`
- `src/main.rs:787–847`

The index builder has a careful publication path.

It writes a temporary file, flushes and synchronises it, refuses publication after game errors and then renames it into place.

`src/pattern_index_build.rs:200–238`.

The normal search implementation still operates through game replay.

The packed matching implementation has supporting tests, including:

`src/pattern_search.rs:1576–1612`.

### Assessment

This is a legitimate performance experiment.

I would defer further development until ordinary search performance is measured on representative databases.

If it is not used operationally, the product should avoid encouraging users to build or retain large experimental indexes without a clear benefit.

## 7.4 Board reconstruction

Bermuda has distinct reconstruction mechanisms:

- Canonical game replay.
- SGF Study tree replay.
- Interactive board play.
- KataGo move-history construction.
- Pattern-search replay.

The distinction is necessary, but consistency between them is critical.

### Archival replay

`src/board.rs:130–141`.

Archival play deliberately relaxes immediate simple-ko enforcement while retaining other board checks.

`src/replay.rs:17–47`.

The position stream obtains the next side from the recorded move sequence where available.

This is suitable for reproducing many historical game records.

It should be recognised that an archively accepted record is not guaranteed to be accepted by an engine under a selected modern ruleset.

## 7.5 Confirmed SGF setup reconstruction defect

**P1.**

`src/game.rs:93–159` collects setup properties and moves separately while walking the main variation.

`src/replay.rs:17–30` applies all collected setup stones before playing any moves.

Consider an SGF containing:

1. A normal opening.
2. A later setup stone addition.
3. Further recorded play.

The canonical representation can place that later setup stone on the initial board.

This changes earlier positions and can produce:

- Incorrect opening boards.
- Incorrect captures and liberties.
- Incorrect pattern matches.
- Incorrect canonical identity.
- Incorrect analysis requests.
- Rejection of an otherwise representable study sequence.

The Study tree has a more sophisticated implementation that handles setup properties as nodes are encountered:

`src/study_tree.rs:218–230,275–289,336–386`.

This produces a real difference between the two reconstruction paths.

### Related issue — KataGo conversion

`src/katago.rs:177–247`.

Analysis position construction records:

- The initial board.
- The subsequent producing moves.

It does not represent arbitrary later setup edits as separate engine operations.

A Study position containing later setup changes could therefore have displayed board contents which are not fully represented by the constructed engine history.

The exact affected navigation and analysis cases require reproduction.

### Recommendation

Define formally which SGF constructs the canonical game representation supports.

For unsupported mid-game setup changes:

- Preserve the SGF Study tree.
- Explicitly reject unsupported canonical imports or engine analysis.
- Alternatively, extend the representation to retain those changes.

Silent changes to the board history should be avoided.

## 7.6 SGF collections

The general importer reads an SGF collection and extracts its first game tree:

- `src/importer.rs:53–75`
- `src/game.rs:56–58`

The personal importer explicitly rejects a file containing multiple games:

`src/personal_import.rs:23–25`.

This difference deserves attention.

The professional importer can accept the first game while other trees in the same file are excluded.

**P1 recommendation:** Explicitly report multi-game SGF files, including the number of games processed or omitted.

Whether Bermuda should support all game trees is a separate product decision.

## 7.7 Study documents, comments and variations

Sources:

- `src/study_document.rs`
- `src/study_tree.rs`
- `src/study_edit.rs`
- `src/study_structure.rs`
- `src/sgf_writer.rs`
- `bermuda-qt/src/app.rs`

This subsystem has a substantial implementation.

The source distinguishes between structural SGF nodes and displayed board positions, preserves variations and supports undoable edits.

`src/sgf_writer.rs:213–266` provides full collection writing rather than always regenerating a simplified game record.

That is important for:

- Comments.
- Variations.
- Board markup.
- Empty nodes.
- Study metadata.

The recent application bridge also initialises both the structural and replay tree for catalogue-loaded games:

`bermuda-qt/src/app.rs:5471–5512`.

### Strengths

- Direct external SGFs can remain independent of their managed Study copies.
- Editing can promote a document to a saved study.
- Candidate lines can be added as explicit study edits.
- Existing variations are retained.
- Saved study documents have identifiable library paths.
- Deleted library references are handled for open and parked documents.

Relevant existing tests include:

`bermuda-qt/src/app.rs:6407–6495`.

### Concern

Catalogue games are reconstructed from canonical move files plus selected metadata.

They are not generally equivalent to the complete original annotated SGF.

This is appropriate if clearly communicated.

Opening an original SGF for study and opening a canonical game imported from that SGF are different operations, particularly when the original contains annotations and alternative variations.

## 7.8 Critical Study autosaving problem

**P0. Confirmed exposure.**

`bermuda-qt/src/app.rs:4489–4518`.

The study persistence function:

1. Obtains the SGF collection.
2. Applies study metadata.
3. Serialises the collection.
4. Selects the existing library path or creates a new path.
5. Calls `fs::write(&path, sgf)`.

When updating an existing study, this directly overwrites the target.

This persistence function is used throughout editing:

- `app.rs:2894`
- `app.rs:4431`
- `app.rs:4720`
- `app.rs:4810`
- `app.rs:4903`
- `app.rs:4996`
- `app.rs:5103`
- `app.rs:5243`
- `app.rs:5327`

### Failure consequence

A failed write caused by:

- Exhausted disk space.
- Interrupted process.
- Storage failure.
- Unexpected filesystem error.

can leave a previously valid study file truncated or partially written.

Maintaining an unchanged in-memory document on failure does not restore the previous file contents.

The existing failed-save tests cover some error-handling behaviour, but a failure before opening the target is different from a failure after truncating it.

### Recommendation

Use an atomic save procedure for existing studies, including:

- Secure temporary destination in the same managed directory.
- Complete write and validation.
- Durable publication.
- Preservation of the prior valid file on failure.
- Recovery of interrupted saves.

The native PDF writer already demonstrates the value of transactional file replacement.

Protecting user-created studies should have at least equivalent priority.

## 7.9 Navigation and project switching

The application has accumulated considerable navigation state:

- Professional browser.
- My Games browser.
- Study workspace.
- Parked documents.
- Pattern-search source.
- Match navigation.
- Joseki navigation.
- Report investigations.
- Candidate previews.

`Main.qml:1135–1193` resets project-related selection and handles database opening.

The search model has useful stale-result protections:

- `search_result_model.rs:879–906`
- `search_result_model.rs:1337–1378`

The game-list analysis coverage loader also checks its generation and row count:

`game_list_model.rs:329–375`.

These mechanisms are valuable.

### Remaining risks requiring reproduction

- Switching databases while analysis or search completion is being delivered.
- Returning from report investigation after game removal.
- Restoring a parked study after switching the underlying catalogue.
- Restoring the board orientation following a transformed match.
- Navigating to an existing candidate after a deeper investigation.
- Reopening a partially analysed game from an old report.

The application has several mechanisms for preserving different layers of state. This makes integrated workflow tests especially important.

## 7.10 Joseki integration

The Joseki model implements:

- Online position retrieval.
- Background operation.
- A request timeout.
- Cached responses.
- Cached fallback on network or parsing failure.
- Navigation through explored nodes.
- Reconstruction of explored study branches.

Sources:

- `bermuda-qt/src/joseki_model.rs:573–645`
- `joseki_model.rs:645–725`
- `joseki_model.rs:799–891`

The fallback behaviour is particularly useful for an external online dependency.

### Recommendation

Retain the integration.

Improve where necessary:

- Visibility of cached versus freshly retrieved content.
- Cache age and refresh status.
- Preservation of the original joseki source reference in saved studies.
- Recovery when a previously cached response is invalid.
- Integration tests for transitions between Joseki, pattern search and Study.

Automatic refresh or more extensive downloading is unnecessary without a demonstrated user requirement.

## 7.11 Influence and obsolete experimental code

I found a particularly clear example of a development experiment remaining active.

**`bermuda-qt/src/qml/Main.qml:8241–8320`**

Inside the general `applyLoadedPosition()` function, the application tests whether the move number equals 92.

It then performs reply-aware influence calculations for hard-coded board coordinates and logs the results.

The code itself describes this as a temporary regression harness.

This applies to any suitable loaded game reaching move 92.

The experimental calculation resides in:

`bermuda-qt/src/qml/ReplyInfluenceAnalysis.qml`.

### Assessment

The hard-coded harness is obsolete production behaviour.

It can perform unnecessary work during ordinary navigation, and its particular coordinates have no general relationship to the game being viewed.

**P3 recommendation:** Retire the production harness and preserve any useful calculation as an explicit experiment or regression test.

The ordinary influence display deserves a separate usefulness assessment. It should remain clearly distinguished from KataGo evaluation and observed professional continuations.

---

# Part 8 — KataGo integration and reliability

## 8.1 Overall architecture

The core KataGo integration is a significant strength.

The implementation has dedicated components for:

- Protocol serialisation and parsing.
- Process management.
- Interactive request supersession.
- Background workers.
- Whole-game analysis.
- Persistent checkpoints.
- Focused analysis.
- Candidate investigation.
- Personal batches.
- Remote engine identification.

Primary sources:

- `src/katago.rs`
- `src/katago_worker.rs`
- `src/game_analysis.rs`
- `src/personal_batch.rs`
- `bermuda-qt/src/katago_install.rs`

This is much more than a simple external-command wrapper.

## 8.2 Local engine installation and configuration

The guided setup chooses appropriate CPU packages for supported hardware and platforms.

`bermuda-qt/src/katago_install.rs:7–49`.

It includes:

- Architecture checks.
- AVX2 and FMA detection.
- Conservative and faster worker settings.
- Fixed download identities.
- Expected download sizes.
- SHA-256 verification.
- Temporary installation handling.
- Cancellation.

Download and installation implementation:

`katago_install.rs:139–164,269–285`.

The application also supports custom installations.

The environment override and remote/local selection logic are separated in:

`bermuda-qt/src/qml/KataGoEngine.js:1–63`.

### Assessment

This is a relatively mature setup design.

The use of a test operation before saving a configuration is worthwhile.

The separation between local installation paths and a remote program is appropriate.

### Improvements

- Indicate whether settings have become invalid since testing.
- Distinguish a missing executable, model and configuration.
- Explain environment overrides wherever they affect an attempted repair.
- Offer a clear route back to a working guided installation.
- Show hardware capability and actual tested backend separately.

A visible GPU does not establish that a particular engine can use it. The implementation and setup documentation generally recognise this.

## 8.3 Engine identity and reproducibility

For local runs, Bermuda computes SHA-256 identities for:

- Executable.
- Network.
- Analysis configuration.

`src/game_analysis.rs:228–240`.

The run identity includes the request and engine identities:

`src/game_analysis.rs:269–281`.

This is considerably stronger than identifying analysis by a user-supplied engine name.

The request includes rules, komi, move history and requested visits.

### Good properties

- A network change generally produces a new run.
- An executable change generally produces a new run.
- A config change generally produces a new run.
- Identical content can be reused despite some path changes.
- Earlier results can remain available.
- Focused and whole-game analysis have separate identities.

### Limitations

The retained evidence does not establish complete reproducibility of every search.

Variables that may matter include:

- Hardware.
- GPU and library versions.
- Backend implementation.
- Threading.
- Search nondeterminism.
- External configuration dependencies.
- Runtime environment.

An exact run identity is best understood as matching recorded inputs under Bermuda's current policy.

It does not prove that a fresh run will return identical numerical values.

## 8.4 Latest-run selection

This is one of the most consequential design choices.

`src/game_analysis.rs:466–506`.

The selection logic matches position history and scope.

It then compares:

- `created_at`.
- Run ID as a deterministic tie-breaker.

The newest run with accepted position results is selected.

It does not prefer:

- Complete analysis.
- Higher visits.
- A specified network.
- A specified ruleset.
- The game's recorded komi.
- A specific analysis origin.
- A currently preferred configuration.

### Consequence

Suppose a game has:

- A completed 5,000-visit run.
- A newer, interrupted 100-visit run.

The latter can become the latest selected evidence for ordinary reporting.

The previous complete analysis still exists, but the game can now appear partial.

This is documented in the snapshot design and appears deliberate.

Nevertheless, it creates instability for scientific interpretation.

### Additional concern

`created_at` records preparation time. It is not necessarily:

- Last update time.
- Completion time.
- Last successful investigation.
- Last user selection.

Resuming an older run may not make it the selected latest run.

**P1 recommendation:** Provide a selectable analysis evidence policy.

Potential choices include:

- Most recently created.
- Most recently completed.
- Specific analysis settings.
- Explicitly selected run.
- Best available evidence under a documented criterion.

For historical and comparative work, explicit selection is especially valuable.

## 8.5 Batch handling of completed games

The pending-game selection in:

`src/personal_report.rs:44–75`

excludes a game when the selected analysis coverage reports completion.

The batch builder:

`src/personal_batch.rs:94–134`

collects pending and partial games.

A game completed at a small visit budget will therefore normally be omitted from a later pending-game batch even if the user selects a much larger budget.

The same issue arises when wishing to perform a controlled reanalysis under a new network.

The existing workflow is effective for finishing pending work.

It is insufficient for systematic comparison of previous and new analysis.

### Recommendation — P1/P2

Separate these operations:

- Analyse missing games.
- Resume matching partial analysis.
- Analyse below a requested budget.
- Analyse with a selected engine or settings.
- Reanalyse an explicit group.
- Preserve a baseline for comparison.

Avoid allowing the selected new budget to imply that all included games eventually satisfy it unless that is guaranteed.

## 8.6 Result validation

The whole-game result validator checks:

- Expected turn.
- Turn range.
- Whether the response is final.
- Finite root score.
- Finite root win rate.
- Win rate within zero to one.
- Expected side to move.

`src/game_analysis.rs:665–674`.

The engine parser also checks coordinate syntax and board limits.

These are valuable checks.

### Missing or incomplete validation

I did not find equivalent comprehensive validation of all retained candidate evidence.

Areas include:

- Candidate win-rate bounds.
- Zero candidate visits.
- Duplicate candidate vertices.
- Candidate legality on the reconstructed board.
- Candidate principal variation consistency.
- Whether the principal variation starts with its candidate.
- Consistency between stored database turn keys and payload turn numbers.
- Whether actual root visits indicate a meaningful completed search.
- Consistency of older saved refinement records.

The saved candidate refinement loader deserialises entries directly:

`src/game_analysis.rs:429–431`.

### Recommendation — P1

Validate evidence before allowing it to participate in analytical reports.

Distinguish:

- Invalid result.
- Incomplete result.
- Valid low-confidence estimate.
- Valid result unavailable for a particular comparison.

A single malformed candidate should ideally be isolated without destroying access to the rest of the valid analysis.

## 8.7 Whole-game checkpointing

The checkpoint design is particularly good.

`src/game_analysis.rs:524–570`.

The system can accept completed results out of order into a durable inbox.

It promotes a contiguous series into the accepted position table inside a transaction.

In-memory state advances following successful commit.

On restart, pending completed work can be recovered:

`src/game_analysis.rs:692–696`.

This avoids:

- Losing completed out-of-order work unnecessarily.
- Presenting gaps as complete game analysis.
- Deriving decisions from nonconsecutive results.

The engine currently allows two concurrent outstanding whole-game requests, with single-position analysis using one.

`src/game_analysis.rs:724–758`.

### Recommendation

Retain this design.

It is stronger than several other application persistence paths and provides a useful model for recovery-oriented implementation.

## 8.8 Cancellation and interruption

The interactive worker supports supersession of earlier requests.

`src/katago_worker.rs`.

The whole-game operation:

- Checks cancellation.
- Sends termination requests.
- Allows time to drain completed replies.
- Limits the stopping wait.
- Preserves committed results.
- Rejects under-budget responses received during termination.

`src/game_analysis.rs:731–784`.

Candidate analysis also checks cancellation before storing the result:

`src/game_analysis.rs:626–663`.

### Potential concerns requiring execution

- A remote forwarder may terminate locally while remote compute continues.
- A forwarder may spawn subprocesses outside the immediate process lifecycle.
- Cancellation timing can vary when requests are queued or starting.
- A process interruption during a database write should be tested explicitly.
- Application shutdown while a queue is active needs integrated acceptance testing.

The implementation establishes local process and checkpoint handling. It cannot independently guarantee that a third-party cloud provider has stopped billing.

## 8.9 Personal batch queue storage

`src/personal_batch.rs:16–39`.

The durable queue is stored under the project's cache directory:

```text
personal-analysis-queue.sqlite3
```

This is a questionable classification.

The queue can represent user-requested, unfinished work and preserve the intended engine configuration.

Deleting a directory described simply as a cache could remove the planned work even though accepted analytical positions remain.

**P2 recommendation:** Classify durable queue state separately from disposable generated reports and rebuildable caches.

## 8.10 Remote/cloud KataGo

The implementation is real and substantially integrated.

Recent Git history includes:

- `31fd750` — Add a remote engine kind.
- `2a06508` — Recheck a remote engine that analyse_game starts itself.
- `573d09e` — Merge tested cloud integration and UI polish.

The remote model starts a user-configured local program which forwards KataGo requests.

It supports:

- Version identification.
- Engine-reported identities.
- Cold-start waiting.
- Status messages.
- Whole-game analysis.
- Candidate analysis.
- Batch resume.
- Detection of certain engine changes.

Relevant sources:

- `src/katago.rs:272–321`
- `src/game_analysis.rs:97–109,242–257`
- `src/game_analysis.rs:706–721`
- `src/personal_batch.rs:158–179`

### Remote identity limitation

An engine-supplied identity is accepted when the expected network fields are reported.

When fuller identity is unavailable, Bermuda can fall back to the reported engine version and the user's configured engine name.

`src/game_analysis.rs:97–109`.

A network or remote configuration can change behind an unchanged forwarder name.

An optional configuration hash can also be absent.

This limits the confidence with which remote results may be reused or compared.

**P1 recommendation:** Explicitly identify remote runs with incomplete provenance as such.

Avoid presenting weakly identified remote runs as fully equivalent evidence.

### Privacy and cost

The configuration dialog explains that the engine runs elsewhere:

`Main.qml:615–619`.

The engine request contains board history, setup stones and analysis settings.

The implementation does not provide a general provider-independent guarantee of:

- Remote billing limits.
- Provider cancellation.
- Remote data retention.
- Remote worker shutdown.
- Accurate projected cost.
- Provider account state.

These are reasonable limitations of a generic forwarder model, but they need explicit operational treatment.

### Recommendation

Retain the unified engine abstraction.

Before treating cloud analysis as ready for general distribution, establish:

- Clear disclosure of transmitted information.
- Remote identity confidence.
- Expected and maximum work before starting a batch.
- Cancellation and remote shutdown acceptance.
- Recovery behaviour after connection failure.
- Clear responsibility for provider configuration and costs.

The existing packaging hold is justified.

---

# Part 9 — Usability and discoverability

## 9.1 First-run experience

The current startup code supports:

- Automatic preparation of the personal project.
- Detection of an existing professional database.
- A welcome screen.
- Professional database creation.
- Continuing without immediately loading a professional collection.

See:

`Main.qml:4150–4184,4322–4482`.

This is more flexible than the original README description suggests.

A user should be able to understand quickly that Bermuda can be useful with:

- A professional collection.
- Personal games only.
- An individual external SGF.
- A newly created study.

A professional database should not appear to be an absolute prerequisite.

## 9.2 Failed database startup recovery

**P1.**

The application starts the loading state and completes it when `gameList.projectLoaded` becomes true.

References:

- `Main.qml:74–96`
- `Main.qml:4168–4184`
- `Main.qml:4496–4580`
- `Main.qml:4674–4679`

The Continue button is enabled only when the project is loaded.

The game list records failure separately:

`GameList.qml:58,107–113,764`.

The workspace has an error display and tooltip:

`Main.qml:4301–4310`.

However, the startup overlay's normal completion path depends on successful loading.

I found no equivalent explicit failure transition in the examined startup logic that turns a failed project load into a usable recovery screen.

### Consequence

An invalid or unreadable managed database may leave the user looking at an apparently continuing startup operation.

This is a plausible contributor to reports of application freezes. It does not establish the cause of the reported Windows crash.

### Recommendation

Provide an explicit startup failure state offering:

- Retry.
- Open another database.
- Start without a professional database.
- Open My Games.
- Inspect the failure.
- Resume interrupted preparation where appropriate.

The user should never need to rename or remove an application-data directory merely to reach recovery controls.

## 9.3 Discoverability

The current default navigation provides a sensible Library and Study structure.

`Main.qml:3219–3220`.

The application nevertheless has a large number of overlapping entry routes.

A suggested conceptual organisation is:

| Area | User's principal question |
|---|---|
| Library | Which games and studies do I have? |
| Search | What similar positions have occurred? |
| Study | What happened here and what alternatives are possible? |
| Analysis | What does the engine estimate? |
| Progress | What observations recur across my games? |
| Saved evidence | What did earlier analysis and reports show? |

This is a design direction. It does not require visibly introducing six new tabs.

The aim should be consistent vocabulary and predictable return navigation.

## 9.4 Report terminology

The following labels risk implying excessive certainty:

- Points lost.
- Best move.
- Estimated cost of my moves.
- Largest losses.
- Higher is generally better.

A less definitive terminology would be appropriate while the measurement remains under investigation.

For example:

| Current concept | Possible clearer description |
|---|---|
| Points lost | Estimated score change |
| Best move | KataGo recommendation |
| Winning chance lost | Estimated win-rate drop |
| Actual visits | Root visits |
| Visits | Requested visits, where applicable |
| Candidate gap | Difference within the saved candidate search |

The calculation itself need not change to make the current limitations clearer.

## 9.5 Error reporting

Some existing errors are already useful.

Examples include:

- Identifying changed engine files.
- Explaining that saved positions are retained.
- Reporting an import that succeeded while indexing failed.
- Describing invalid dates.
- Explaining that an engine configuration has changed.

Other areas would benefit from better distinctions.

| Situation | Desirable user-facing result |
|---|---|
| Source removed but analysis deletion failed | Identify both completed and outstanding actions |
| Database unavailable at startup | Provide a recovery choice |
| Missing model | Identify the missing model and offer setup |
| Missing remote program | Offer selection or local setup |
| Corrupt saved analysis | Identify the affected run and preserve other access |
| Same source path with changed contents | Explain record conflict |
| Analysis budget differs | Explain which evidence was selected |
| Candidate absent | Explain that no comparison is available |

## 9.6 Responsiveness and performance

Several tasks appropriately use background workers.

Examples include:

- Database importing.
- Pattern search.
- Catalogue loading.
- Report generation.
- Joseki retrieval.
- Guided engine installation.
- Whole-game analysis.

However, several paths can still have substantial synchronous work.

### Confirmed example

My Games removal calls the removal function directly from the Qt bridge and reconstructs the remaining personal games.

`app.rs:1635–1653`

`personal_game_removal.rs:15–19`.

With a large personal library, this can become expensive.

### Analysis lookup complexity

`src/game_analysis.rs:488–506` scans saved headers and compares each run against the selected position histories.

This has a nested structure proportional to the number of run headers multiplied by the number of selected games, with additional history-comparison cost.

Personal reporting also reconstructs selected games and collects loaded runs:

`src/personal_report.rs:121–142`.

The all-games trend and report routes are increasingly important here.

### Recommendation — P2

Use the recently available canonical identity to support indexed candidate lookup while retaining exact-history verification.

Separate inexpensive report summaries from full candidate and principal-variation loading.

I have not measured a present performance problem. The implementation establishes a scaling concern.

---

# Part 10 — Linux, Flatpak, Windows and upgrades

## 10.1 Linux native

Linux remains the established development and supported platform.

The RPM spec contains:

- Rust and Qt build dependencies.
- Kirigami and QML runtime requirements.
- Frozen workspace build.
- A version matching the current application manifests.

`packaging/opensuse/bermuda.spec:1–38`.

Native Linux remains especially valuable for:

- Custom KataGo installations.
- GPU runtimes.
- External scripts.
- Shared filesystem access.
- Remote forwarders.
- Advanced research use.

### Recommendation

Retain the native route even if Flatpak eventually becomes the more widely distributed package.

## 10.2 Flatpak

The manifest:

`packaging/flatpak/org.bermuda.app.json:1–38`

contains:

- KDE runtime.
- Wayland and fallback X11 access.
- DRI device access.
- Network access.
- Frozen application builds.

The guided CPU installation route is designed to work inside the application environment.

The setup documentation explicitly recognises limitations around:

- Custom executables.
- Host libraries.
- GPU runtime availability.
- SSH and remote programmes.
- Separate managed profiles.

`docs/katago-setup.md:102–121`.

### Outstanding issues

- Real GPU operation within the sandbox.
- External directory persistence through file selection.
- Access to custom engines and dependent files.
- Host tools required for a remote engine.
- Clean-machine upgrade preservation.
- Migration between native and Flatpak profiles.

The current manifest grants network access, but network access alone does not provide host SSH configuration or compute libraries.

### Recommendation

Continue supporting the guided CPU path.

Make unsupported combinations clear within the application, especially remote-engine selection under Flatpak.

Do not infer general GPU support from an accessible graphics device.

## 10.3 Windows

The Windows packaging workflow exists.

`.github/workflows/windows.yml:1–35`

It is manually dispatched.

The build script includes:

- MSVC-targeted core tests.
- Application packaging.
- A clean user environment.
- Paths containing spaces.
- Startup smoke checks.
- SGF opening checks.
- A guided KataGo installation check.

`packaging/windows/build-windows.ps1:41–42,104–148`.

This is substantially more complete than sections of the packaging documentation describe.

### Outstanding reported problem

The workplan records an unresolved Windows restart or memory problem after database creation.

`docs/bermuda-workplan.md:478–483,872–876`.

The current smoke-test route does not by itself demonstrate:

1. Creation of a populated database.
2. Completion of indexing.
3. Clean application shutdown.
4. Relaunch using exactly the same populated application profile.
5. Subsequent browsing and search.

The startup logic discussed earlier makes failed-load recovery a particularly important area.

### Classification

- **P1** if the reported restart failure remains reproducible on the current release candidate.
- **P2** for completing the required diagnostic and acceptance coverage.

I cannot determine whether the failure is:

- A database migration issue.
- Memory exhaustion.
- A startup state-machine problem.
- A native Qt failure.
- A file-path problem.
- An interrupted index.
- A platform-specific engine configuration defect.

All remain hypotheses.

## 10.4 Upgrade and recovery requirements

Bermuda now has enough independent storage that an upgrade should be considered a data-lifecycle operation.

Important stored material includes:

| Storage | Classification |
|---|---|
| Professional metadata | Essential catalogue information |
| Managed move files | Essential game data |
| Personal project | Essential personal information |
| Player identities | Essential user-created data |
| Study Library SGFs | Essential user-created data |
| KataGo analysis | Valuable and potentially expensive evidence |
| Snapshot archive | Preserved historical evidence |
| Paused analysis queue | Durable outstanding work |
| Database continuation tasks | Durable recovery information |
| Exact-position indexes | Rebuildable |
| Experimental pattern index | Rebuildable |
| Generated report HTML | Usually regenerable |
| Joseki response cache | Generally replaceable, subject to external availability |
| User preferences | Valuable configuration |

There is currently a danger in treating everything beneath a directory named `cache` as disposable.

The queue and generated HTML demonstrate that these directories already contain material of different importance.

### Recommendation

Before any future consolidation of local Bermuda files, document:

- Data ownership.
- Location.
- Format version.
- Backup requirements.
- Whether it can be regenerated.
- Whether it is safe to delete.
- How recovery works.

## 10.5 Packaging hold

The workplan explicitly requires a packaging hold pending further confidence in the cloud option.

The Windows workflow is appropriately restricted to manual execution.

I recommend maintaining the hold.

There is no reason to undertake release preparation during this review.

---

# Part 11 — Confirmed defects and integrity risks

The following is a consolidated defect register.

## 11.1 P0 findings

| ID | Finding | Source |
|---|---|---|
| P0-01 | Deletion can remove whole-game analysis shared with independent projects and studies | `src/personal_game_removal.rs:8–34`; `src/game_analysis.rs:348–382`; `bermuda-qt/src/app.rs:1640–1652,5775–5780` |
| P0-02 | Existing study SGFs are directly overwritten during persistence | `bermuda-qt/src/app.rs:4489–4518` |
| P0-03 | Game removal commits before filesystem, queue and analysis maintenance complete | `src/game_store.rs:128–181`; `src/personal_game_removal.rs:13–33` |
| P0-04 | Managed move-file removal does not verify stored-path containment | `src/game_store.rs:108–128,160–178,218–230` |
| P0-05 | Canonical move files and metadata are published through independent filesystem and SQLite operations | `src/importer.rs:130–196`; `src/move_file.rs:34–74` |

P0-04 and P0-05 are structural data-integrity exposures. They are not reports of observed corruption.

## 11.2 P1 findings

| ID | Finding | Source |
|---|---|---|
| P1-01 | Consecutive independent estimates interpreted as move loss | `src/game_analysis.rs:180–198` |
| P1-02 | Inconsistent five-point versus six-point upper loss boundary | `src/personal_report.rs:18–19`; `WholeGameReviewPanel.qml:893–902` |
| P1-03 | Different preferred-candidate selection rules | `WholeGameReviewPanel.qml:181–192`; `src/move_map.rs:38–46`; `src/horrors.rs:69–74` |
| P1-04 | Latest-run selection can displace more complete or appropriate evidence | `src/game_analysis.rs:466–506` |
| P1-05 | Completed low-budget games can be excluded from higher-budget pending batches | `src/personal_report.rs:44–75`; `src/personal_batch.rs:94–134` |
| P1-06 | Requested visits can be presented without distinguishing actual visit evidence | `src/horrors.rs:65`; `src/move_map.rs:53–55` |
| P1-07 | Same source locator with changed content can be reported as already imported | `src/importer.rs:137–151` |
| P1-08 | OGS source history can remain after its specific occurrence is removed | `src/ogs_import.rs:45–58,399–411`; `src/game_store.rs:128–149` |
| P1-09 | Mid-game SGF setup changes are flattened during canonical extraction | `src/game.rs:93–159`; `src/replay.rs:17–30` |
| P1-10 | Professional multi-game SGF import extracts only the first tree | `src/importer.rs:53–75`; `src/game.rs:56–58` |
| P1-11 | Chamber review identity depends on potentially reusable database row IDs | `src/horrors.rs:57–63`; `HorrorsDialog.qml:35–53`; `src/database.rs:45–52` |
| P1-12 | Startup completion depends on successful project loading without a sufficient failure transition | `Main.qml:74–96,4496–4580,4674–4679` |
| P1-13 | Historical metric definition is not independently versioned | `src/game_analysis.rs:40–78,180–198`; `src/personal_snapshots.rs:276–304` |
| P1-14 | Candidate evidence lacks comprehensive validation | `src/katago.rs:918–949`; `src/game_analysis.rs:419–432,665–674` |
| P1-15 | Analysis exports can include private local filesystem and configuration details | `src/snapshot_html.rs:245`; `src/game_analysis.rs:15–78` |
| P1-16 | Weakly identified remote runs can be treated as matching | `src/game_analysis.rs:97–109`; `src/katago.rs:305–319` |

Several P1 findings are deliberately implemented selection or interpretation choices. They become defects when their output is understood to mean something stronger than the code establishes.

## 11.3 P2 and P3 findings

| ID | Finding | Priority |
|---|---|---|
| R-01 | Report deletion and weekly replacement retain hidden full snapshots | P2 |
| R-02 | HTML embeds large duplicate analysis downloads | P2 |
| R-03 | My Games removal reconstructs all remaining games synchronously | P2 |
| R-04 | Global run selection uses nested history comparisons | P2 |
| R-05 | Durable queue storage is classified under cache | P2 |
| R-06 | Personal file source paths are generally unavailable after canonical import | P2 |
| R-07 | Created projects can outlive failed continuation setup | P2 |
| R-08 | Live and saved trends use separate calculation and presentation code | P2 |
| R-09 | Cloud cancellation and billing acceptance remain incomplete | P2 |
| R-10 | Report and setup documentation contains contradictory historical statements | P2/P3 |
| R-11 | Hard-coded move-92 influence diagnostics remain active | P3 |
| R-12 | Permanently selected navigation mode retains obsolete UI branches | P3 |
| R-13 | Experimental packed index is maintained separately from ordinary search | P3 |

---

# Part 12 — Potential defects requiring reproduction

The following should not be treated as confirmed runtime failures.

| Suspected issue | Reason for investigation | Priority |
|---|---|---|
| Windows restart freeze or crash | Existing tester report and incomplete restart acceptance | P1 |
| PDF header problem | Existing report, multiple export paths | P2 |
| Incorrect board following later SGF setup changes | Divergent canonical and Study reconstruction | P1 |
| KataGo analysing a different position from the displayed Study board | Analysis conversion cannot represent arbitrary later setup changes | P1 |
| Candidate list retains old scroll position | Existing workplan follow-up | P2 |
| Stale results after project switching | Multiple asynchronous models and navigation states | P1/P2 |
| Filtered results retain misleading continuation totals | Distribution and row filtering have different lifecycles | P1 |
| Duplicate-date display inconsistencies | Multiple source dates and preferred catalogue metadata | P2 |
| Analysis queue continues following partially failed removal | Queue maintenance occurs after committed removal | P0/P1 |
| Remote computation continues after cancellation | Forwarder and remote process lifetimes can differ | P1 |
| Excessive memory usage while preparing all-game reports | Full run loading and duplicated JSON | P2 |
| Saved analysis becomes inaccessible after unrelated malformed header | Shared header scanning propagates decoding failures | P1/P2 |
| Candidate refinement displayed as though directly comparable to original estimates | Presentation overlays focused evidence | P1 |
| Conflicting edits from multiple open application instances | Study writes lack obvious conflict detection | P0/P2 |

A particularly worthwhile future exercise would be systematic failure injection using disposable test projects. No such exercise was performed during this assessment.

---

# Part 13 — Test coverage

## 13.1 Existing strengths

The source contains substantial unit, integration and UI regression test material.

Examples include:

| Area | Existing test locations |
|---|---|
| Board and core behaviour | `tests/core.rs` |
| Canonical identity | `src/canonical.rs` |
| Import behaviour | `tests/import_record.rs`, `src/importer.rs` |
| Database migration | `src/database.rs` |
| Pattern transformations and search | `tests/pattern_search.rs`, `src/pattern_search.rs` |
| Local activity | `tests/occurrence_context.rs` |
| Recorded ranks | `tests/recorded_ranks.rs` |
| SGF round trips | `src/sgf_writer.rs` |
| Study edits and variations | `src/study_edit.rs`, `src/study_tree.rs` |
| Study Library persistence | `bermuda-qt/src/app.rs` |
| KataGo protocol | `src/katago.rs` |
| Worker cancellation | `src/katago_worker.rs` |
| Real local engine integration | `tests/katago_process.rs` |
| Analysis lifecycle | `src/game_analysis.rs` |
| Batch resume | `src/personal_batch.rs` |
| Personal deletion | `src/personal_game_removal.rs` |
| Personal reporting | `src/personal_report.rs` |
| Snapshots | `src/personal_snapshots.rs` |
| HTML generation | `src/snapshot_html.rs` |
| OGS importing | `src/ogs_import.rs` |
| Live trends | `tests/live-trends.cjs` |
| Saved trends | `tests/snapshot-trends.cjs` |
| Move Map | `tests/move-map.cjs`, `tests/move-map-dialog.py` |
| Review workflow | `tests/review-workflow.py`, `tests/review-entry.cjs` |
| Played-move presentation | `tests/played-move-review.py` |
| Catalogue presentation | `tests/catalogue-row-layout.py` |
| Chamber | `tests/horrors-dialog.py` |
| OGS dialog | `tests/ogs-import-dialog.py` |

There is clear evidence of meaningful regression testing.

I have not verified whether they currently compile or pass.

The workplan's previously recorded test counts are historical results. They should not be represented as results of this assessment.

## 13.2 Important distinction — Testing the formula versus validating it

Existing tests verify the current calculation's:

- Sign.
- Perspective.
- Negative values.
- Thresholds.
- Inclusion and exclusion.
- Partial evidence.
- Example ranking.

This is useful implementation testing.

It does not establish the scientific validity of consecutive-position loss as a measure of decision quality.

A calculation can be implemented exactly as specified and still produce misleading observations.

Future work needs both engineering tests and scientific validation.

## 13.3 Most important missing tests

### P0 — Analysis ownership

A disposable test matrix should include:

| Analysis owner | Additional matching owner | Removal outcome to establish |
|---|---|---|
| My Games | None | Explicit deletion policy |
| My Games | Another My Games source | Preserve |
| My Games | Professional project | Preserve |
| Professional project | My Games | Preserve |
| Saved study | My Games | Preserve |
| External SGF | My Games | Preserve unless explicitly disposed of |
| Legacy run | Ownership unknown | Preserve conservatively |
| Whole-game run | Focused run | Preserve focused run |
| Whole-game run | Saved candidate refinement | Respect refinement ownership |
| Personal game | Paused queue | Maintain valid queue |
| Personal game | Frozen snapshot | Preserve historical evidence |

### P0 — Persistence failure

Important failure cases include:

- Study target already exists.
- Temporary storage becomes unavailable.
- Partial write.
- Disk full during replacement.
- Failed metadata transaction.
- Failed move-file publication.
- Missing managed move file.
- Failure during post-removal maintenance.
- Failure reopening the analysis store.
- Application interruption between dependent operations.

### P1 — Analytical interpretation

Useful synthetic evidence cases include:

- Preferred candidate equals the played move.
- Preferred and played candidates are different.
- Played candidate missing.
- Preferred candidate missing.
- Different candidate visit counts.
- Zero candidate visits.
- Negative candidate score differences.
- Candidate ranking differs from visit ranking.
- Candidate ranking differs from score ranking.
- Identical candidate scores with different win rates.
- Negative consecutive-position changes.
- Partial results.
- Black and White perspective.
- Pass moves.
- Focused and original candidate evidence.
- Exact threshold boundaries.
- A complete low-budget run followed by a partial high-budget run.

The objective would initially be to establish consistency and availability of evidence, without presupposing a replacement metric.

### P1 — Historical compatibility

Tests should preserve fixed examples of:

- Analysis records before engine-version reporting.
- Analysis records before source provenance.
- Candidate records before focused investigation.
- Existing snapshot schema 1.
- Existing threshold definitions.
- Previous engine policies.
- Future measurement versions alongside historic ones.

### P1 — Board reconstruction

Use self-contained SGF test strings covering:

- Setup stones before play.
- Setup stones during play.
- Stone removal.
- Player-to-move properties.
- Empty nodes.
- Multiple variations.
- Nested comments.
- Nonalternating recorded moves.
- Passes.
- Ko recapture.
- Handicap games.
- Identical initial boards produced by different SGF setup sequences.

Compare the board seen by:

- External Study.
- Canonical import.
- Pattern search.
- Snapshot reconstruction.
- KataGo request construction.

### P2 — Integrated application workflows

Current isolated QML tests are useful, but stand-in models cannot prove complete Rust, Qt, database and navigation integration.

Particularly important workflows are:

- First launch with no professional database.
- Relaunch with a populated database.
- Starting with an invalid managed database.
- Import followed by interrupted indexing.
- Switch between professional and personal catalogues.
- Study edit, close, reopen and undo.
- Pattern search from a joseki investigation.
- Analysis completion while another screen is active.
- Candidate investigation and return.
- Removing a game while retaining its Study.
- Reopening a frozen report after removing the source game.
- Comparing a previous and new analysis of the same game.

## 13.4 Packaging acceptance gaps

When packaging is authorised again, priorities should include:

- Fresh Linux installation.
- Existing-profile upgrade.
- Native and Flatpak profile separation.
- External SGF directory access.
- Guided KataGo installation.
- Custom installation failure recovery.
- Remote-engine unavailability.
- Windows database creation and subsequent relaunch.
- Long filenames, paths containing spaces and non-ASCII names.
- Report printing and PDF pagination.
- Upgrade without losing studies, saved analysis or identity mappings.

---

# Part 14 — Documentation drift and maintainability

## 14.1 README

The README significantly understates the current application.

It refers to:

- Version 0.8.0 being published.
- Version 0.8.1 being prepared.
- Windows packaging being planned.
- Packaged releases being unavailable.

See `README.md:38–48,105–131`.

These statements conflict with one another and with current source and packaging definitions.

Both Cargo packages and the RPM spec identify 0.8.4.

The README should eventually be revised around actual current usage and clearly separated development, tested and released status.

## 14.2 Architecture document

`docs/architecture.md` remains useful for fundamental principles, particularly:

- Library-first behaviour.
- Separation of evidence.
- Canonical games and sources.
- Rebuildable indexes.
- Transactional integrity.

However, various passages continue to describe the graphical interface and other existing capabilities as future work.

For example:

`docs/architecture.md:471–509`.

The architecture document should identify current implementation boundaries separately from proposed future architecture.

## 14.3 Workplan

The canonical workplan is extensive and contains valuable historical decisions.

It also contains outdated sections that conflict with more recent dated updates.

Examples include:

- Remote engine support described as planned despite its implementation.
- Earlier Report Card behaviour differing from the current combined overview.
- Previously accepted navigation changes remaining alongside historical trial material.
- Older immediate-next-task sections overtaken by later development.

The latest dated update should remain authoritative, as specified in `AGENTS.md`.

For maintainability, I recommend separating:

- Current accepted behaviour.
- Outstanding defects.
- Agreed priorities.
- Deferred experiments.
- Historical development notes.

## 14.4 Report documentation

The older Report Card specification states that aggregation does not mix settings.

`docs/my-games-report-card.md:23–35`.

The current overview explicitly combines settings.

`PersonalReportPanel.qml:75–82,417–423`.

It also describes bounded generation and older example-list presentation which no longer fully describe the current implementation.

The documentation must eventually define:

- Which games are selected.
- Which analysis run is selected.
- Which measurements are calculated.
- Which groups are pooled.
- Which values remain historical.
- Which values are recalculated.

## 14.5 Storage documentation

`docs/database-design.md:71–79` describes move files as excluding metadata already available in SQLite.

However, the current move-file writer retains several metadata fields:

`src/move_file.rs:49–55`.

This includes player names, date, event, result, komi and handicap.

The application subsequently obtains some authoritative metadata from the catalogue.

The design documentation should identify exactly which stored values are authoritative, which are historical copies and which can be reconstructed.

## 14.6 Packaging documentation

`docs/packaging.md:57–59` says Windows packaging is not implemented.

It is implemented.

`docs/building-on-windows.md:7–11` describes automatic workflow execution on relevant pushes.

The actual workflow is manually dispatched:

`.github/workflows/windows.yml:1–5`.

These documents should eventually be corrected while retaining the packaging hold.

## 14.7 Application structure

The core workspace retains the right broad division between a Rust library and a Qt application.

However, the implementation is becoming difficult to maintain.

Examples of source size include:

| File | Approximate lines |
|---|---:|
| `bermuda-qt/src/app.rs` | 7,147 |
| `src/player_directory.rs` | 3,138 |
| `src/game_list.rs` | 2,264 |
| `src/pattern_search.rs` | 1,959 |
| `src/player_catalogue.rs` | 1,856 |
| `src/game_analysis.rs` | 1,705 |
| `src/katago.rs` | 1,490 |
| `src/study_edit.rs` | 1,454 |

`Main.qml` extends beyond 8,300 lines and combines numerous unrelated application responsibilities.

Large files alone do not prove poor design, but several concrete issues demonstrate boundary problems.

### A. Statistical rules implemented in QML

The whole-game loss-band discrepancy is a direct consequence of duplicated statistical policy.

### B. Multiple representations of the same evidence

The application moves between:

- Typed Rust structures.
- `serde_json::Value`.
- JSON strings.
- JavaScript objects.
- C++ JSON objects.
- HTML representations.

This creates opportunities for fields to become inconsistent or silently default.

### C. Duplicated selection logic

Personal reporting, batch preparation, snapshots, catalogue coverage, Chamber and Move Map repeatedly reconstruct related sets of games and analysis.

A common evidence-selection service would reduce drift.

### D. Historical navigation branches

`Main.qml:3219` defines the navigation trial as permanently true.

Alternative branches for the older interface remain throughout the file.

Some historic preference names are deliberately retained for compatibility, which is sensible. Permanently unreachable visual and behavioural branches are a different issue.

### E. Repeated presentation construction

The same analytical concepts are rendered independently in:

- QML.
- HTML.
- JavaScript trend code.
- C++ PDF code.

The renderers serve distinct purposes. They should consume shared definitions and presentation data wherever possible.

---

# Part 15 — What to retain, redesign, consolidate, retire or defer

## 15.1 Retain

I would give strong protection to:

1. Canonical game and source separation.
2. Professional pattern research.
3. Personal game management.
4. Player identity and aliases.
5. Interactive SGF Study editing.
6. Variation and comment support.
7. Joseki exploration.
8. Whole-game analysis checkpoints.
9. Raw numerical KataGo results.
10. Candidate and alternative-move investigation.
11. Analysis provenance.
12. Frozen groups and snapshots.
13. Direct movement from reports to board investigation.
14. Recoverable long-running operations.
15. Native Linux and Flatpak availability.

These form a coherent research application.

## 15.2 Redesign

The following deserve substantive redesign:

| Area | Desired direction |
|---|---|
| Analysis deletion | Explicit ownership and conservative retention |
| Study saving | Atomic persistence and recovery |
| Derived measurements | Independently versioned observations |
| Loss presentation | Clearer interpretation and uncertainty |
| Analysis selection | Explicit evidence policy |
| Candidate recommendations | Consistent documented selection |
| Report comparability | Visible settings and cohort definitions |
| Chamber ranking | Independent criteria and study-oriented selection |
| Upgrade recovery | Complete data inventory and failure recovery |
| Snapshot storage | Preserve evidence without uncontrolled duplication |
| Remote provenance | Distinguish verified and weakly identified engines |

## 15.3 Consolidate

### A. Reporting calculations

A common Rust implementation should define:

- Decision observations.
- Thresholds.
- Bucket counts.
- Example selection.
- Settings comparability.
- Coverage.
- Measurement versions.

### B. Live and frozen reporting

Share calculation and chart preparation where appropriate while preserving the distinction between current and frozen evidence.

### C. Report-generation services

Prepare common semantic report data once and permit separate HTML, QML and PDF renderers.

### D. Game and analysis identity

Unify:

- Canonical game identity.
- Source occurrence identity.
- Analysis run identity.
- Report cohort membership.
- Saved review identity.
- Analysis ownership.

These should remain distinct concepts within a common design.

### E. Data lifecycle

Provide consistent management of:

- User-created data.
- Expensive engine evidence.
- Rebuildable indexes.
- Generated exports.
- Recovery information.
- Disposable caches.

## 15.4 Retire

I would recommend eventual retirement of:

- The hard-coded move-92 reply-aware influence diagnostics.
- Permanently unreachable historical navigation UI.
- Documentation presenting superseded implementation states as current.
- Unused presentation helpers identified during later focused code review.
- Automatic embedding of full analysis downloads in every ordinary printable HTML report, once a complete archive alternative exists.

The last recommendation concerns the default export behaviour. The ability to preserve complete evidence should remain.

## 15.5 Defer

I would defer:

- A definitive application-wide quality index.
- New mistake classifications.
- Automated strategic diagnosis based on point loss.
- Accumulated costly-passage detection.
- Additional Move Map quadrant classifications.
- Expansion of the experimental packed index without performance evidence.
- Broad automated engine analysis of professional databases.
- Major navigation replacement.
- Cloud release packaging.
- macOS packaging.
- Large-scale physical storage consolidation before ownership is corrected.

In particular, the proposed costly-passage feature in the workplan would accumulate the current uncertain loss observations. That development should wait.

---

# Part 16 — Suggested priorities and dependencies

## Phase 1 — Protect existing evidence

**P0**

| Order | Work | Dependency |
|---:|---|---|
| 1 | Prevent unsafe cross-project analysis deletion | None |
| 2 | Establish regression tests for global analysis ownership | Alongside item 1 |
| 3 | Protect Study Library writes through atomic persistence | Independent |
| 4 | Define recoverable game-removal stages | Ownership design |
| 5 | Verify managed-file containment and publication | Independent |
| 6 | Define essential data and recovery requirements | Storage review |

This phase does not depend on establishing a replacement analytical calculation.

## Phase 2 — Establish the analytical evidence model

**P1**

Before changing any point-loss calculation:

1. Document the precise semantics of current measurements.
2. Inventory all report consumers.
3. Define independently versioned measurement identities.
4. Establish historical compatibility requirements.
5. Define authoritative candidate selection.
6. Distinguish requested, actual and candidate visits.
7. Determine how missing candidate evidence is represented.
8. Preserve existing frozen results.
9. Specify how different analytical policies may be compared.

This can proceed independently of deciding which future metric is scientifically preferable.

## Phase 3 — Evaluate measurement reliability

**P1, subject to separate authorisation**

An appropriate future evaluation would examine:

- Frequency of negative consecutive-position estimates.
- Frequency of recommended moves showing substantial apparent loss.
- Availability of played candidates.
- Candidate visit distributions.
- Agreement between candidate and consecutive estimates.
- Sensitivity to visit budgets.
- Stability across repeated analysis.
- Effects of different networks.
- Behaviour in already-won and already-lost positions.
- Missing-evidence bias.
- Comparability of opponent and player observations.

A replacement calculation should be selected only after these questions are sufficiently understood.

This assessment does not establish one.

## Phase 4 — Correct misleading and inconsistent behaviour

**P1**

- Resolve the inconsistent summary thresholds.
- Establish a consistent recommendation rule.
- Improve evidence selection for completed and partial runs.
- Correct OGS source-history handling.
- Improve startup failure recovery.
- Address SGF setup-history limitations.
- Make report measurement and settings differences explicit.
- Protect historical interpretation.
- Clarify export content and privacy.

## Phase 5 — Consolidate reports

**P2**

- Separate coverage management from statistical interpretation.
- Reuse common report calculations.
- Simplify weekly report management.
- Provide lightweight and complete evidence exports.
- Establish snapshot retention controls.
- Reduce unnecessary full-analysis loading.
- Reproduce and resolve the PDF problem.
- Review the usefulness of Move Map against practical study outcomes.

## Phase 6 — Reliability and platform acceptance

**P2**

- Reproduce the Windows restart problem.
- Exercise invalid database and configuration recovery.
- Complete integrated workflows.
- Validate remote failure, identity and cancellation.
- Assess Flatpak-specific limitations.
- Verify upgrades and retained user data.
- Reconsider packaging only after the existing hold is explicitly lifted.

## Phase 7 — Maintenance

**P3**

- Remove obsolete experimental harnesses.
- Reduce historical navigation branches.
- Divide large UI responsibilities into manageable components.
- Update documentation.
- Establish ongoing cross-renderer regression testing.
- Assess whether optional indexes continue to justify their cost.

---

# Part 17 — Final conclusions

## What Bermuda does particularly well

Bermuda's most distinctive strength is its ability to bring together several forms of evidence:

- What the player actually did.
- What professional players have done in comparable positions.
- What an engine currently recommends.
- What happens when an alternative is investigated.
- What the player decides is worth retaining for study.

The combination is more valuable than any single numerical performance score.

The existing implementation of raw analytical storage, candidate investigation and historical snapshots gives Bermuda a good foundation for more rigorous research.

## What currently concerns me most

The three most important issues are:

1. **The global analysis store does not have a safe ownership model for destructive operations.**
2. **User-created studies are exposed to direct-overwrite failure during autosaving.**
3. **A scientifically uncertain calculation has become the foundation of numerous reports and longitudinal comparisons.**

The first two should be addressed regardless of any future decisions about analytical methodology.

The third requires careful investigation before further performance classifications are introduced.

## What I would avoid doing at present

I would avoid:

- Replacing the existing calculation immediately with the candidate-gap experiment.
- Recalculating historical reports without preserving their original meaning.
- Deleting previous analysis to simplify storage.
- Removing snapshots merely because live reports exist.
- Expanding loss-based strategic classifications.
- Undertaking a wholesale UI rewrite.
- Preparing new release packages during the existing hold.

## Overall recommendation

Bermuda is sufficiently developed that its next substantial improvement should come from **protecting evidence, clarifying what measurements mean, strengthening recovery and simplifying duplicated reporting infrastructure**.

The current raw evidence is an asset. Preserve it.

The reports are useful where they help a player locate and investigate interesting decisions. Their numerical interpretations should remain open to revision.

No implementation work has been undertaken. The repository remains unchanged at the revision stated above.
