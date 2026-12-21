# Whole-game analysis

In Study choose **KataGo → Open saved analysis** to read the preferred
whole-game report. For a particular position, use **Open saved position
analysis** when available. Opening saved results never starts KataGo.

Choose **KataGo → Analyse whole game** to prepare a search. Check the visit
budget per position, komi and rules, then choose **Start analysis**, **Resume**
for a partial report or **Reanalyse game** for a completed report. Matching
results can be reused. **Study tools** closes the panel.

Navigate with the board controls or click
the graph. Gaps indicate missing estimates.
Review replaces the left-hand tools with the graph, investigation controls
and candidates. The tree and read-only SGF comments remain beside the board.

During an investigation the tree highlights the recorded decision. Selecting
a node ends the temporary line. A node on the analysed path updates the board,
graph and candidates together. A different branch opens in Study at that node,
even when the move number matches. Leaving the selected position in position-only
Review also returns to Study. Only explicitly saved continuations enter the tree.

Use **Back** beside **Home** to leave a trial and restore the same recorded decision. From ordinary Review, **Back**
reveals Study, the database, Report Card, Chamber of Horrors or Move Map,
depending on where you started. Leaving Review keeps whole-game analysis
running. Use **Pause** to suspend it. Back during a focused investigation
requests cancellation and clears the pending trial. Japanese rules are an explicit initial assumption,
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
that position. The default **Candidates** tab shows candidates immediately.
Expand **Find significant moves** to browse decisions by colour and rank
them by win-chance drop (at least 5 percentage points) or point loss (at
least 1 point). Selecting a decision closes the list and shows candidates
**before** the chosen move. Reopening the list restores its filters and
scroll position. Navigation verifies the currently loaded replay line against the
analysed snapshot so a report cannot silently navigate another game.
The candidate table shows up to five moves with the same A–E letters
as the board. Each row gives the coordinate, estimated lead for Black or
White, Black’s estimated win chance and original candidate visits. Selecting
a row highlights it in the table and leaves the board markers unchanged.
Pass candidates have no board marker. The AI checkbox hides these suggestions.
The **Summary** tab counts estimated loss bands for each colour, treating
negative losses as zero for grouping. Engine and network provenance is available under **Analysis details**.

Estimated loss is the difference between adjacent position scores, signed for
the player who moved. Negative values are retained in storage. The list shows
up to 20 decisions matching the selected threshold and colour. These are noisy comparisons of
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
board markers and Black-perspective estimates. Click a board letter to
preview a candidate. The square marks the recorded move. Click it or
choose **Investigate played move** to explore the game continuation.
Use **Investigate highlighted move** to preview the selected row. A is
highlighted by default when available. If A is absent, select a row first.
Use **Why not this?** to try a move of your own. These controls stay above
the graph. Hover over **Show AI suggestions** for the board marker key.
During a preview the board accepts replies. Use **Back** to restore the
recorded markers. The preview leaves the game and its slider unchanged.

After pausing/completing analysis, **Save move to study** adds only the chosen
next move as one undoable edit. It follows
an existing matching move rather than duplicating it and preserves existing
comments and sibling variations. The normal Study Library copy-on-write path
protects imported games and external SGFs.

Use **Explore KataGo’s reply** to show the numbered continuation.
Previous, Next and the slider replay it from the source position, including
captures and passes. Captured stones lose their labels. Passes count as moves.
Candidate letters are hidden throughout a preview. Selecting a different
row restores the board markers until you start the next investigation. **Save engine line to
study** saves the entire suggested line, even if you stopped partway through.

### Play your own continuation in Review

1. Pause analysis or let it finish. Preview a candidate, investigate the played
   move or use **Why not this?** and wait for the trial to appear.
2. Click a legal empty point or choose **Pass** to play directly on the
   displayed board. You can start at the end, step back to any intermediate
   position or use step zero to replace the first move. Colours alternate.
   Numbers mark engine moves and M1, M2… mark your replies. Passes count too.
   **Undo** removes one reply. Undoing all replies restores engine stepping.
3. **Back** discards the trial and restores the same decision. Changing the
   recorded position, replacing the report or leaving Review also discards it.
4. To keep the line instead, play at least one manual move and choose
   **Save variation to Study**. This opens Study with the displayed suggestion
   up to your starting step followed by your remaining moves. A failed save
   leaves the experiment open for retry.
5. After saving a move, engine line or variation, choose **Continue playing**
   in [Study](study-and-my-games.md#bring-a-review-experiment-into-study) to
   play from the end. **Back** now returns to the decision and keeps the line.

The graph, estimates and decision still refer to the recorded game. Deeper
search and **Why not this?** are available again after returning. To analyse
the experimental position, save it to Study and analyse that position there.

**Bermuda organises evidence; KataGo evaluates; the player investigates.**

### Candidate ordering

Review, quick suggestions, Chamber of Horrors and Move Map share one
recommendation. For new searches this is the [validated candidate](katago-integration.md#candidate-evidence)
with KataGo's unique `order: 0`. Review reserves A for this move, even if
it received fewer visits. B–E follow original candidate visits in descending
order, breaking ties in response order. Selection and deeper searches leave
these letters unchanged. The report retains all other candidates. Investigating
a played move or trying a move can reuse evidence outside the table.
A focused search uses its own preferred reply to extend the investigated
move. Its estimates and visits never change the original recommendation.

Without a confirmed preference, Review leaves A vacant. Select a valid
alternative from B–E to enable the investigation button.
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

**Deeper search budget** starts at 1,000 visits. Set it explicitly between
10 and 100,000. Review remembers your choice across sessions, independently
of standard, batch and whole-game budgets. Selecting moves, receiving results,
navigating and reopening games leave it unchanged.

**Investigate highlighted move** previews the saved line. **Investigate played
move** and **Why not this?** reuse matching evidence at or above the budget,
otherwise they request exactly the displayed number of visits. For an explicit
search, select a candidate and choose **Analyse this candidate more deeply**.
When the button reads **Saved visits meet this budget**, the existing evidence
is sufficient and no search starts. Pause whole-game analysis first. **Stop**
cancels the focused search and retains previous results.

The request includes the original game history followed by the selected move.
KataGo therefore searches the replies to that move, even if it originally gave
the move little attention. Completed results update that candidate's estimate
and graphical continuation. The table keeps the original candidate visits.
The selected move’s details show the deeper search’s root visits after the
move separately. A trial outside the saved list has no original count.
The focused request budget cannot be inferred from the result. Letters,
whole-game totals, the score graph and the decisions list stay unchanged.

Completed refinements are stored alongside the matching game analysis and
restored with it. Engine/network/configuration hashes must match the original
run. Saving a move or line leaves SGF comments untouched. Estimates and
provenance remain in the saved analysis. The technical **Analysis details** dialog is no longer shown.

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

**Analyse this position** opens the shared candidate panel for the displayed
position. Whole-game analysis remains a separate action.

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
legal move, or choose **Pass**, for investigation at the deeper-search visit
budget. Occupied points, suicide and ko are rejected before starting the worker.
No study move is inserted. On completion, an additional move not in the original
candidate list is automatically previewed as **Your idea**
outside the table. It supports the same graphical continuation, deeper analysis and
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
the record, and when no matching move metadata is available. It uses the same coordinate
transform as the stones, including board rotations/reflections.

Verification: core rank import/recovery/export and additive-column migration tests,
plus offscreen QML checks for recommended/alternative/non-candidate moves, passes,
preview hiding and SGF-to-board coordinates. The full Rust/Qt application build
and interactive acceptance must be checked on the maintainer's Qt toolchain.

## Review entry and status clarity (14 November 2026)

Study’s **KataGo** control opens **Whole-game analysis** or **Position
analysis**. The latter starts with the displayed board and the visit budget
from **Analysis settings**. Confirm with **Analyse position** to run it.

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
