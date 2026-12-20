# Chamber of Horrors

Open **My games → Report card → Chamber of Horrors**. Choose All games, last 30/90 days or
custom inclusive dates, then Update collection. Choose 1–200 positions,
estimated points lost or win-chance drop, and optionally one position per game.
Minimum loss (points) defaults to 10 and keeps your existing saved choice.
It also sets the threshold for [Lapses](my-games-report-card.md#lapses)
in Report Card and live Trends. It applies to both
sort orders. A move exactly at the threshold qualifies. If fewer positions qualify,
the collection shows fewer; it never fills the list with smaller losses.
The threshold is your study preference, not a rank category.

The collection uses complete [saved analyses](whole-game-analysis.md#standard-whole-game-analysis)
for canonical personal games. Only your moves with consecutive before/after
estimates enter the list. Coverage separately counts partial games, games
with other settings and games awaiting analysis. Each card shows the requested visit budget, actual root visits before
the move, rules and komi. Hover over the counts to see candidate visits for
the recommendation and the played move from that same search. The printable
copy includes both counts. Missing evidence is marked unavailable. Expand **Mixed analysis settings** for details
about the displayed games. **Matching settings only** follows Report Card.

The board is immediately before the move: a red square marks your recorded
move and A marks the [saved recommendation](whole-game-analysis.md#candidate-ordering). Both remain visible if
they coincide. Pass and missing recommendations are stated in text.
Investigate opens that saved run at the position, with the usual continuation,
deeper-analysis and save-to-study controls. Return to Chamber of Horrors
reopens the collection at your previous scroll position without rebuilding it.

Reviewed is a personal flag, stored separately from the analyses in moyodb.ini.
Each marker uses the personal project path, canonical game hash and move number.
The hash covers board size, starting position and the full move sequence.
Reanalysis and reimporting the same history under a new database ID keep
the marker. A different game that reuses the ID starts unreviewed.

Older markers recorded only the project path, database ID and move number.
They remain in moyodb.ini but cannot reliably identify the original game.
Mark those moves again to include them in Hide reviewed.

Uncheck Reviewed to undo it. Hide reviewed takes effect on
Update collection and on reopening. Moving a project to a different path does
not carry these markers automatically.

Print / save PDF opens a generated HTML copy of the displayed collection in the
browser; use its Print / Save as PDF control. It does not add a weekly snapshot.
Before sharing a PDF, check the browser print preview for headers or footers
containing the local file URL and disable them if present. Player names remain visible.
These exports remain in the personal project's cache/chamber-of-horrors folder.

The Report card is a compact summary: scope, analysis coverage and loss-category bars.
Individual decision lists live in Chamber of Horrors. About these figures and Games
expand on demand; analysis settings and checkpoint details stay under Batch settings.

Report card now places the summary bars beside live Trends, with a draggable
divider; narrow windows stack them vertically. Bars combine complete
analyses for the selected games. Trends cover all My games
with their own period selector and default to all analysis and all categories.
Reports retains saved reports, weekly reports and saved comparisons; the live
Trends tab has moved to Report card. No new engine run is started by either chart.
