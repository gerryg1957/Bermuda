# My games report card

Open **Library → My games → Report card**. Choose **Manage my names…** first if
Bermuda does not yet know who you are. After changing names, press **Refresh**.

The report defaults to the most recent 20 canonical games by descending game
date, then game ID. Set **Games in live report** to zero for all games. Undated games come last. Duplicate imports count once. Games with neither
colour mapped to Me, or both colours mapped to Me across their sources, are
excluded and counted separately.

A personal import and its OGS copy contribute at most one game. The report
uses canonical IDs throughout, so even distinct plays with identical canonical
histories can count once where [My Games](my-games-names.md) shows separate
rows. Report metadata still comes from the canonical catalogue selection.

Coverage distinguishes awaiting analysis, partially analysed, complete and
analysed with different settings (including unverified provenance). My Games,
Report Card, live Trends, Chamber and new snapshots share the
[standard selection](whole-game-analysis.md#standard-whole-game-analysis).
Focused results never count. Partial runs remain reviewable and contribute
coverage only. Refresh reads existing evidence without starting the engine.

Report settings, trends and snapshot exports show the requested visit budget
per position. The saved group field `visits` records that setting. It cannot
establish actual root or candidate visits for a move. Open the saved analysis
in Review for position evidence.

Consistency counts the player's assessed moves in four estimated-loss bands:
less than 1, 1 to below 3, 3 to below 5, and 5 or more points. Estimated gains
remain in the first band. Loss is the change between consecutive position
estimates, signed for the mover. The bars count assessed personal moves from
complete games. Komi may vary by game. Expand **Mixed analysis settings**
for details. To restrict reports to compatible runs, use **Use saved run
as standard** in Review, then **Matching settings only** on Report Card.

**Worth revisiting** lists up to 20 highest-loss decisions per set. Click one to
open its exact saved run just before that move, with candidates and **Why not
this?** available. Existing study replacement and copy-on-write behaviour applies.
**Return to report card** refreshes the report. **Analysed games** includes partial
runs; **Without matching analysis** opens a game in the existing whole-game review.
Analysis starts explicitly there or through **Analyse pending games**.

## Lapses

Lapses shows how often a game contains at least one move of yours costing
the [Chamber of Horrors](chamber-of-horrors.md) minimum estimated loss or
more. The default is 10 points. Change **Minimum loss (points)** in the
Chamber to update both the card and live Trends when you close the Chamber.

Each game counts once, even with several qualifying moves. Only completed
analyses with at least one assessed move of yours count. For example, if
16 of the last 20 games qualify for analysis and four of those contain a
lapse, the rate is 25%. The other four games stay outside the denominator.
A zero rate means there were eligible games and none contained a lapse.

The previous period covers the same number of games immediately before
the current selection. Each period shows its own coverage. Missing analyses
do not move the boundary. The comparison is omitted for all games, explicit
import selections and shorter histories.

**View in Chamber…** opens the current games with lapses, including reviewed
moves. The Chamber position limit still applies to the list. Changing the
limit, review flags, sorting or one-per-game option leaves the rate unchanged.

In live **Trends**, choose **Lapses (%)**. Lower is better. The chart uses
dated games and calculates the rate separately for each week, month or block
of games. Each eligible game on its own scores 0% or 100%. Missing evidence
leaves a gap. Saved reports and exports are unchanged.

## Validation

Added Rust tests cover duplicate imports, pending/partial/complete coverage,
player-colour filtering, White's loss sign, future imports, ambiguous self-play,
settings separation and whole-game discovery excluding focused runs. Run:

```sh
cargo test --release --workspace personal_report::tests
cargo test --release --workspace game_analysis::tests
```

Local checks cover Rust syntax, QML parsing and an offscreen fixture for rendering,
decision signals, empty results and missing identity. Full Rust compilation and
real-collection acceptance remain to be done on the user's machine.

Manually check coverage, open an example, verify the board is just before your
move, explore a candidate and return. Open a partial game and verify new imports
appear after Refresh. Opening the report must not launch KataGo.

## Batch analysis

**Batch settings** sets the requested visits, rules and fallback komi.
**Save as standard** changes the comparison preference without starting a job.
**Analyse pending games** queues missing and partial games, skipping every
completed game even in strict reporting mode. To request another budget,
check **Include completed games with other settings** in Batch settings.
**Analyse missing at batch settings** then checks the full identified selection
against the requested engine and settings. Completed matches are skipped.
A completed 200-visit game remains eligible when requesting 1024. Matching
partial checkpoints resume only under the same exact execution identity.
An explicit batch may query the engine version to identify a rebuild.

After import, choose all identified games or just this import. Counts describe
the scope checked before matching. Duplicate catalogue occurrences count once.
The all-games choice ignores the report's recent-game limit. A saved queue
keeps its original requests and takes precedence until resumed or cleared.

The game list and requests are snapshotted before analysis into a separate
SQLite queue under the personal project's cache directory. New imports do not
silently join a running batch. One game is analysed at a time, with existing
per-position durable checkpoints. Progress shows games completed, current-game
positions, processing rate and estimated time left in the current game.

**Pause batch** finishes stopping the worker, then returns to the report.
**Resume batch** uses the saved queue and its original settings, including after
restarting Bermuda. Opening the report never automatically starts analysis.
Engine file contents are checked before resuming; changed files stop the batch
rather than mixing results. **Clear paused queue** removes only the queue, never
saved analysis, and allows a fresh selection/settings snapshot. Errors stop the
queue and preserve completed positions for retry. Closing Bermuda also leaves
committed checkpoints and the queue available on restart.

A modal progress panel prevents starting competing engine work or replacing the
active workspace while the batch runs. Pause before returning to other tasks.
The batch itself does not load games into or modify the current Study document.
**Back to Home** explicitly returns to the My games home view.

Additional test:

```sh
cargo test --release --workspace personal_batch::tests
```

The test covers queue persistence, source/fallback komi, pause, changed engine
files, a crash between analysis and queue commits, completed-game skipping and
clearing a queue without deleting analysis. It uses saved results and never
launches a real engine. Local QML fixture checks exercise start, modal progress,
pause/resume and a review panel with no controller; no warnings were emitted.
Rust tests and actual engine execution still require the user's build.

## Decision context (29 October follow-up)

Saved analysis is unchanged: new context is derived from existing consecutive
position estimates when the report opens. No repeat batch is required.

The report separates **Changes in winning chances** (drops of at least five
percentage points, ranked by that drop) from **Large point losses** (at least
one point, ranked by estimated score loss). Each list is capped at 20 per analysis
set. All values use the mover's perspective. Point losses made with a pre-move
win estimate at or below 5% are explicitly labelled; this is a display threshold,
not a proof that a human game was lost. There is no automatic monotonicity-based
cutoff and no claim to model the actual opponent's strength.

Review opened from a report identifies your colour, side to move, the recorded
result (when present), the actual played move, and before/after score and win
estimates. It distinguishes the recorded move from the current recommendation.
**Investigate played move** explicitly runs the existing deeper-search workflow
for the recorded move; this does not overwrite the original score graph.

Report move N is translated to position N-1 once. Navigation suppresses
intermediate controller notifications, checks the final board position, and
reports a mismatch instead of silently showing it as the selected decision.
The source entry's move number remains visible with **Return to this decision**.
The screenshot of After 170 does not establish how that position was reached;
the new UI makes both the entry and current position explicit.

The graph has intermediate move-number ticks, shades unanalysed positions and
states the last analysed move. Score remains explicitly Black-positive, while
the decision context uses the mover's perspective. In Review, **Find significant moves** has
separate win-chance and point-loss filters and defaults to your colour when known.

Validation: added Rust assertions for White score/win sign, actual move,
already-low win chances, separate report rankings and colour propagation. An
offscreen QML regression opens move 172 at position 171 with White to play,
exercises intermediate move notifications and return navigation, and checks the
played-move coordinate conversion. Rust compilation remains a user-side check.

## Review navigation and temporary trials (29 October 2026)

On first entry, the report loads the most recent analysed game and, when
available, a decision with a large winning-chance drop. Within the session it
can return to the last reviewed game and position. The board context identifies
the game, date and your colour; the report remains a collection-wide summary.
Continue reviewing opens that game's analysis. If no analysed game is available,
the report does not invent a default analysis.

Why not this shows the accepted trial move immediately. Back to game position
clears the trial preview without leaving review and requests a stop if candidate
analysis is still running. Return to report card and Continue reviewing provide
the route between collection and game review.

Saved user trials are hidden by default. Only the active trial is displayed,
labelled Your trial rather than assigned an engine-candidate letter. Leaving it
removes it from the display, not from saved evidence. Repeating a trial reuses
saved analysis when its visits meet the requested budget.

The user accepted the revised workflow at the end of the session. Offscreen
checks covered trial visibility, cancellation, coordinate conversion, reuse and
default game selection. Full overnight batch completion remains pending.
New imports do not join an existing queue: finish that queue, refresh the report,
then start Analyse pending games for newly added games.

## Removing a game from My Games

Live reports reflect the remaining collection. Removal preserves saved reports
and KataGo results, including partial analysis. Reimporting the same move
history can reuse those results. Removing a game does not reset analysis.
