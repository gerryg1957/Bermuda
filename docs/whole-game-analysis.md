# Whole-game analysis

Open a personal game, a selected professional game, or a Study. In Study, choose **KataGo → Whole game…**. Select the visit budget per position, komi and rules,
then **Start analysis** (or **Resume analysis** for a partial report). The review workspace covers the area left of the board, including the game tree;
the board and divider keep their sizes. **Return to database** or **Return to
Study** reveals the previous view without resetting its search. Returning does
not pause an active analysis; use **Pause** first when desired. Japanese rules are an explicit initial assumption,
not inferred from SGF. Analysis covers position zero through the last position
of the loaded line; for branched Studies this is the selected replay line.

The source database/SGF is never rewritten. The engine runs on a background
worker, with at most two positions outstanding and full prior move history and
setup stones in each request. It submits another position when either finishes;
it does not queue the entire game. Position-only review still sends one request.
A separate worker owns the game pass; interactive analysis on that controller
is released before starting and is unavailable until the pass stops.

## Saved results and recovery

`game-analysis.sqlite3` is stored in Bermuda's per-user KataGo working directory.
Each completed position is committed before progress is shown, even when replies
arrive out of order. A separate inbox retains replies beyond a gap; the graph,
decision list and displayed count advance only through consecutive saved
positions. Resume reuses inbox results instead of analysing them again.

Pause stops further submission and cancels both outstanding requests. Full
replies already completed are retained; replies cut short by cancellation are
discarded. The worker allows up to two seconds for cancellation replies before
closing the process. Reopen the same game/line and use **Resume analysis** with
the same settings after a pause or
restart. Complete saved runs reload without launching an analysis process.
The configured engine/model/configuration files must still be accessible to
identify the matching run. The initial version has no separate saved-run browser.

Existing saved runs remain compatible. Request scheduling is not part of run
identity, so installing this change does not force completed games to rerun.

The run key includes the complete ordered move history, resolved setup,
initial player, board size, rules, komi, visit budget, policy version, and
SHA-256 hashes of the executable, network and configuration contents. Changed
settings/files create a separate run and retain old results. Executable hash
identifies the exact engine build (a human-readable KataGo version query is
not yet implemented). File paths, creation time, Bermuda version, the explicit
Black perspective override, warnings, actual visits, scores, win rates and
candidate principal variations are retained.

Do not replace engine/network/configuration files while a run is active.
Configurations that include other files are not fully fingerprinted in this
first version: changes in included files require a change to the primary config
(e.g. a comment) to create a new analysis identity.

## Engine configuration and throughput

The two-request limit is independent of KataGo's configuration. Actual parallel
search needs `numAnalysisThreads = 2` (or more); a configuration with one analysis
thread still works but processes queued positions in sequence. Bermuda does not
change the configured search-thread count, batch size, precision or visit budget.
Generated conservative CPU configurations are unchanged.

Whole-game replies now wake the worker immediately, instead of waiting for the
next 50 ms polling interval. A timed wait remains only to check Pause and request
deadlines when there is no output. Interactive requests still use their existing
supersession and cancellation rules.

On the RX 9070 XT test setup, two analysis threads with 32 search threads each
and `nnMaxBatchSize = 64` completed 266 directly queued positions in 370.31 s,
versus 479.19 s with batch size 16. Sequential batch-64 analysis took 512.59 s:
raising the batch limit alone did not help. These are single-run measurements
from the comparison script, not timings of this new Bermuda worker.

Desktop acceptance was confirmed on 6 December 2026. With the same game at
1,000 visits, Japanese rules and komi 0.5, Bermuda displayed 40.6 positions/minute,
up from the previous 26.7. No separate stopwatch time was captured for this run.
Pause/resume was checked separately and completed successfully. Batch 64 is
accepted for this machine, not a universal default. Keep a backup of the earlier
configuration when promoting the tested settings. Copying the tested config
byte for byte to the usual config path preserves its content hash and allows
matching test-run checkpoints to be reused; older saved analyses remain available.

On 8 December, the same machine and game completed in Bermuda at a displayed
109.3 positions/minute using the ROCm backend with FP16. Its direct queued
comparison took 142.99 s (111.62 positions/minute). The numerical check passed
on 2,247 positions, including batched inference. This improves on the accepted
OpenCL desktop rate by about 2.69 times without changing the two-request worker.
These are single local measurements; the different backend and precision were
changed together, so the result does not isolate Rusticl as the cause of the old
gap. See [ROCm acceptance details](katago-rocm-rx9070xt.md).

## Reading the report

The title identifies the currently loaded game. A stored report is displayed
only when its complete replay line matches that game. Opening another game
hides the previous report; starting analysis reuses matching checkpoints. If
another game is still being analysed, pause it before starting the new game.

Switch the graph between Black-perspective score and Black win probability. Click a saved point to visit
that position; the decision list takes you to the position **before** the
chosen move. Navigation verifies the currently loaded replay line against the
analysed snapshot so a report cannot silently navigate another game. The **Candidate moves** tab shows the five most visited candidates plus any recommendation or refined candidate outside that group, with
Black-perspective estimates and first-move coordinates. Lettered markers
identify their first moves on the board; selecting a row highlights its marker.
Pass candidates have no board marker. The AI checkbox hides these suggestions.
The **Summary** tab counts estimated loss bands for each colour, treating
negative losses as zero for grouping. Engine and network provenance is available under **Analysis details**.

Estimated loss is the difference between adjacent position scores, signed for
the player who moved. Negative values are retained in storage. The list shows
the largest 20 estimates of at least one point. These are noisy comparisons of
two independent searches, particularly at low visits, not definitive mistake
labels. Final positions (including passes) are analysed, but resignation is
not treated as a move. The visit budget is the requested maximum per position.
Review shows the actual root visits reported for the selected position in
Summary. These can fall short of the budget. Each candidate row shows the
visits allocated to that move within the search.
Rate and ETA are rough position-throughput estimates for newly completed work.

## Acceptance checks

1. Analyse a short game at low visits with known rules and komi; check both
   colours' score signs and the final position.
2. Pause midway; resume and confirm completed positions are reused.
3. Close and restart Bermuda after pausing; reopen the game and resume.
4. Restart a completed run: it should load saved results promptly.
5. Change visits or komi: a separate run should begin. Restore the original
   settings and confirm the prior results reload.
6. Try a selected professional game, a handicap/setup game and a game with
   passes; check board navigation and suggested coordinates.
7. Switch to a different game while a report is open: graph navigation must
   refuse to move the unrelated board.
8. Resize the window and divider: the panel should fit the left pane and scroll
   at smaller sizes. Return should reveal the original view and preserve its search.
9. After pausing/completing, leave the review and use the existing interactive
   Analyse control for a deeper investigation of a selected position.

Automated core tests cover checkpoint reopening, run separation, score signs,
bounded concurrent requests, reversed replies and warning routing, pause/resume
across a missing earlier reply, recovery after engine errors, cancellation of
partial results, focused analysis and cached completion without an engine.
Real-engine and full-application checks are separate acceptance work.

## Preview and save suggested continuations

The default is a small set of candidate next moves, with matching lettered
board markers and Black-perspective estimates. Click a board letter or a row
to preview that move immediately; **Return to position** restores the source position.
Other candidate letters remain available during a single-move preview.
Selecting another candidate lets the player compare alternatives. Preview
uses a temporary board and does not edit the game or move its slider.

After pausing/completing analysis, **Save move to study** adds only the chosen
next move with an analysis/provenance comment, as one undoable edit. It follows
an existing matching move rather than duplicating it and preserves existing
comments and sibling variations. The normal Study Library copy-on-write path
protects imported games and external SGFs.

Long engine sequences are supporting detail, hidden by default. **Explore engine
continuation (optional)** shows the line as numbered stones on the existing board.
Previous/Next and a slider replay it from the source position, including captures
and passes. Captured stones lose their labels; passes appear in the move counter.
Candidate letters are hidden beyond the first move; selecting another row returns
to a single-move preview. A separate **Save engine
line to study** action. That explicitly saves the whole line. Neither candidate
estimates nor a principal variation are presented as instructions for the player.

**Bermuda organises evidence; KataGo evaluates; the player investigates.**

### Candidate ordering

Review, quick suggestions, Chamber of Horrors and Move Map share one
recommendation. For new searches this is the [validated candidate](katago-integration.md#candidate-evidence)
with KataGo's unique `order: 0`. Review assigns letters by original visits,
breaking ties in response order. The recommendation can have any letter.
A focused search uses its own preferred reply to extend the investigated
move. Its estimates and visits never change the original recommendation.

Without a confirmed preference, valid alternatives remain available.
Chamber omits the recommendation marker, Move Map omits the comparison
and a focused continuation stops at the investigated move. Root estimates
and decision losses remain available.

Historical unranked results retain engine array order. The parser at
`865a6c0` collected `moveInfos` directly and the store serialized the result
without sorting. The later individual checks preserved survivor order and
recorded rejection of the first entry. Bermuda therefore uses the original
first entry for these results only, provided it survived validation.
This is a compatibility convention. The discarded numerical ranks cannot
be recovered. Opening old runs or snapshots does not rewrite them.

### Deeper candidate investigation

Select a candidate and use **Analyse this candidate more deeply**. The visit
budget defaults to at least 1,000 (or five times its current visits), up to
100,000. Pause whole-game analysis first. **Stop** cancels the focused search
and retains previous results.

The request includes the original game history followed by the selected move.
KataGo therefore searches the replies to that move, even if it originally gave
the move little attention. Completed results update that candidate's estimate,
graphical continuation and displayed count. Review labels this count as root
visits after the move. Hover over a refined engine candidate to see its
original candidate visits. A trial outside the saved list has no such count.
The focused request budget cannot be inferred from the result. Letters,
whole-game totals, the score graph and the decisions list stay unchanged.

Completed refinements are stored alongside the matching game analysis and
restored with it. Engine/network/configuration hashes must match the original
run. Saving a refined move or line into a study includes its focused-search
provenance. The technical **Analysis details** dialog is no longer shown.

Preview/save verify that the complete loaded replay line matches the report.
An invalid continuation is rejected without changing the in-memory collection.
Saving is disabled while whole-game analysis is running.

## Acceptance checkpoint — 15 October 2026

The user confirmed that the graphical continuation works and subsequently that
the deeper-candidate patch works, finding it useful to investigate why a
plausible move falls short. Functionality is accepted for the current milestone;
explanatory wording and control arrangement remain a follow-up after reflection.

Local checks passed for QML syntax, mocked-controller interactions, candidate
letter stability and incremental patch applicability. Rust tests were supplied
for request history/side-to-move, Black score perspective, persistence and
retention of prior results on cancellation or changed engine files. This
development environment has no Rust compiler; no separate test-output transcript
was supplied with the user's acceptance.

Retain pass/capture previews, save/undo/redo/reopen and source-game preservation
in release regression checks; acceptance here does not claim exhaustive coverage.

## Current-position parity — 26 October 2026

The ordinary **Analyse** button now opens the shared candidate review panel in
position-only mode and searches only the displayed position. Whole-game review
remains a separate action. The earlier current-position circles were display-only;
that split was an implementation gap, not the intended interaction.

Both routes now provide lettered board candidates, per-candidate Black score and
win estimates, single-move previews, numbered continuation stepping, deeper
candidate investigation and saving into Study. Position-only mode hides the
whole-game graph, decisions and summary tabs. Navigating away clears the preview
and hides candidates that do not belong to the displayed position.

Position runs preserve move history and have separate cache identities from
whole-game runs. They save only the requested turn, including its original move
number, and can restore completed deeper-candidate investigations. Existing
whole-game checkpoints remain compatible.

QML interaction and syntax checks passed locally. A Rust regression test covers
single-turn dispatch, cache separation, restore and deeper analysis at a nonzero
turn. Rust build/test execution and real-engine acceptance remain to be checked
on the user's machine.

## Follow-up refinements

### Recommendation, alternatives and “Why not this?”

KataGo markers no longer share the red pattern-search circles or encode visits
through their size. A filled teal marker identifies the unrestricted search's
recommendation; quieter blue markers identify alternatives. Explicit visit
counts remain in the candidate rows. A focused search's root visit count
does not promote that move to the unrestricted search recommendation.

**Why not this?** restores the source position and lets the player click a
legal move, or choose **Try pass**, for investigation at the deeper-search visit
budget. Occupied points, suicide and ko are rejected before starting the worker.
No study move is inserted. On completion, an additional move not in the original
candidate list is shown in purple as **Your idea**, automatically selected and
previewed. It supports the same graphical continuation, deeper analysis and
explicit saving into Study. Completed investigations are retained in saved
reports; comments distinguish player-proposed moves from engine suggestions.

The continuation is evidence to investigate, not an automatic verbal explanation
or proof that an alternative is inferior. A future quiz can reuse the chosen-move
analysis path, but quiz selection, scoring and hidden answers are not implemented
by this change.

### Reopening saved evidence

**Open preferred analysis** uses the same whole-game selection as My Games.
**Analysis → Choose saved analysis…** opens any non-empty whole-game run
for the loaded history. Opening restores saved settings and refinements without
requiring engine files. Focused Review still opens the newest result for that
turn. **About these estimates** includes technical details.

### Standard whole-game analysis

The first startup with this feature copies the existing position visit budget
(200 on a new installation). Later position investigations and temporary
Review or batch edits leave that preference independent. Use **Report card →
Batch settings → Save as standard** to set visits, rules and fallback komi.
Recorded komi takes precedence. The catalogue has no separate rules field,
so choose the appropriate rules and compare only matching saved requests.

**Analysis → Use saved run as standard** in Review pins the engine, network,
configuration, policy, perspective, rules and visit budget of an identified complete
run. The game's komi is not copied to other games. To change the reference,
select another saved run. Bermuda never picks a reference from the store.

Selection first requires an exact board, setup, initial player and move
history. Focused searches and empty runs are ignored. Completed runs always
precede partial runs. Within each class, prefer suitable evidence, then
standard-compatible evidence, then the lexicographically smallest run ID.
Neither creation date nor greater depth breaks a tie. Review can open a
saved game even when no result qualifies for reporting.

Suitable evidence uses the selected rules, recorded komi (or the fallback),
current analysis policy, Black score perspective and identifiable engine,
network and configuration. A pinned network must match. Without a pin the
preferred budget defines the standard among suitable runs. With a pin the
preferred budget and reporting compatibility below must both match.

### Reporting compatibility

Report Card, live Trends, Chamber and new snapshots use complete suitable
runs by default. **Mixed analysis settings** shows visit budgets and counts
of engine builds, networks and configurations on demand. These differences
can affect estimates. Pooled results are descriptive comparisons.
For a controlled comparison, pin a run in Review and select **Matching
settings only** on Report Card. This shared filter excludes alternatives
from reports without changing Review or starting analysis.

Strict compatibility checks network, configuration, engine type, policy
and perspective. A matching reported KataGo version allows different local
binaries and hardware. Changed versions are separate. If a version is
unavailable, the same local binary digest is required. Remote names alone
are insufficient. [Incomplete remote runs](katago-integration.md#what-identifies-remote-analysis)
remain available in Review and preserved snapshots. They cannot establish
a standard or resume across sessions. This leaves the default preference
for suitable completed alternatives across builds and budgets unchanged.

New local headers may also carry a digest of simple configuration assignments
after removing logging, analysis concurrency, batch sizing and device selection.
Search settings and unknown keys remain significant. Includes, ambiguous
syntax and old headers without this digest require matching raw config hashes.
Bermuda never infers old config contents from a mutable file path. This does
not resolve transitive include contents. Exact file digests remain recorded.

- Review explanatory wording and control arrangement after user reflection.
- Broader saved-position comparisons beyond the implemented per-candidate
  refinements; keep focused searches distinct from the original score graph.

Recurring-pattern analysis across My Games remains item 4.

## Recorded next-move marker (7 November 2026)

In whole-game review a black square with a white rim marks the actual next move.
It appears whether or not the move is among the candidates; overlapping candidate
letters and recommendation colours remain visible. Clicking the square invokes
Investigate played move. The text beside the board identifies the move and colour.
A pass is identified in text only. The square is independent of Show AI suggestions
and disappears while choosing a trial or previewing a continuation, at the end of
the record, and in current-position-only analysis. It uses the same coordinate
transform as the stones, including board rotations/reflections.

Verification: core rank import/recovery/export and additive-column migration tests,
plus offscreen QML checks for recommended/alternative/non-candidate moves, passes,
preview hiding and SGF-to-board coordinates. The full Rust/Qt application build
and interactive acceptance must be checked on the maintainer's Qt toolchain.

## Review entry and status clarity (14 November 2026)

Study's KataGo panel now presents **Review whole game…** and **Analyse this
position** together. The former opens the existing graph/review workflow; the
latter starts focused analysis of the displayed board. The adjacent visit field
is labelled **Visit budget**; whole-game settings remain in game review.

Completion text and progress must belong to the displayed review mode. Moving
to another position without a focused result shows readiness rather than stale
completion. Missing report move metadata does not imply the end of the game;
that label requires the board to be at the recorded move count. Review selection
tracks board navigation even before matching analysis has been loaded.

Saved analysis settings are explicitly labelled separately from settings for the
next run. A fresh review without a matching saved report resets the rules to the
standard whole-game selection (Japanese by default).
Single-position review shows score and win estimate together; graph mode buttons
are shown only in whole-game review.

Validation: offscreen Qt checks cover mode isolation, a focused result at turn
267, navigation away from that result, rules reset, and absence of a false game-end
label at move zero. Real-application acceptance is still required.
