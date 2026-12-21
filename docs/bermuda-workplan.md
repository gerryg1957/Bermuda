# Bermuda Workplan

**Status:** Canonical project-wide work plan.

**Last updated:** 21 December 2026.

## 17 December 2026 — Consolidation review

The [technical assessment](bermuda-assessment-2026-12-17.md) records a static
review of commit `865a6c0`. Keep it as a historical reference. Record decisions
here with the finding ID or section, date, rationale and verification evidence.
Use **Open**, **Accepted**, **Deferred**, **Declined** or **Verified**.
An open finding is not an approved change or evidence of actual data loss.

| Proposed review order | Assessment references | Status |
| --- | --- | --- |
| Keep saved analysis when removing games | P0-01 | Accepted |
| Protect Study Library saves | P0-02 | Accepted |
| Recover interrupted game removal | P0-03 | Open |
| Check managed move-file paths | P0-04 | Open |
| Review atomic import publication | P0-05 | Accepted |
| Select standard evidence and check requested batch settings | P1-04, P1-05 | Accepted |
| Check thresholds and interpretation | P1-01, P1-02, P1-13 | Open |
| Identify KataGo’s preferred move consistently | P1-03 | Accepted |
| Distinguish requested, root and candidate visits | P1-06 | Accepted |
| Validate individual candidate evidence | P1-14 | Accepted |
| Detect changed content at an existing source locator | P1-07 | Open |
| Reject main-line setup edits in catalogue imports | P1-09 | Accepted |
| Reject multi-game SGF collections in catalogue imports | P1-10 | Accepted |
| Keep Chamber review markers with the original game history | P1-11 | Accepted |
| Review export privacy | P1-15 | Accepted |
| Identify remote KataGo analysis reliably | P1-16 | Accepted |
| Allow startup after a database open failure | P1-12 | Accepted |
| Retire OGS receipts on occurrence removal | P1-08 | Verified |
| Decide what each report contributes and what to retain | Parts 4–5, 15 | Open |
| Review pattern search, joseki, studies, engine workflows and usability | Parts 7–9 | Open |
| Review test gaps, maintenance and obsolete experiments | Parts 12–15 | Open |
| Check platform support and upgrade readiness | Part 10 | Open |

Keep BQI research separate. No replacement calculation or retrospective
rescoring has been approved. The existing packaging hold remains in force.

## Latest workflow update

21 December 2026 — [Single Study workspace](study-and-my-games.md#study-workspace)
(Parts 7–9, implemented for review). Interactive testing favoured keeping
review within Study. This supersedes the tab design below. Keep the three
columns, adjustable dividers, tree, comments and board. Review shortcuts
open analysis in the left column with contextual Back. **Study tools**
restores ordinary tools. Saved Studies remains the collection of retained work.

KataGo separates opening saved evidence from preparing a position or
whole-game search. Discovery runs in the background and ignores late replies
after navigation. Starting a search requires an explicit action. Candidates
and Summary share the existing review panel. Preserve the original assessment.
**Save up to here** and save-control consolidation remain deferred.

Disposable checks passed for entry, Back, saved scopes, branch compatibility,
temporary play, explicit saving and independent deeper visits. Qt offscreen
checks covered 1500 × 850, 900 × 600 and 1024 × 700 with enlarged type.
PySide6 was unavailable, so both embedded QML suites ran directly with Qt 6.
17 desktop tests, 51 core Study tests, two integration tests and saved-report
discovery passed. qmllint6, diff checking and the release desktop build passed
with existing QML import and unused Rust import warnings. Interactive
acceptance of the revised controls remains open.

21 December 2026 — [Study and Review tabs](study-and-my-games.md#study-and-review-workspace)
(Parts 7–9, implemented for review). Review asks what happened. Study asks
what might have happened. Both can ask KataGo for help. Selecting Review
opens available whole-game analysis without starting a search. Study keeps
its identity during position analysis. The shared tree, SGF comments and
contextual Back remain in place.

The graph and board handle replay navigation. Review wraps controls and
fits candidate visits within the column. Missing estimates break the graph
line. Save study sits beside Undo and Redo. Return to joseki appears only
when available. Preserve the original assessment. **Save up to here** and
save-control consolidation remain deferred.

Disposable checks covered tab switching, tree scroll, Back, saved analysis,
partial reports, narrow candidate rows with enlarged type, Study controls
and Review budgets. The embedded QML tests ran directly with Qt 6 because
PySide6 was unavailable. 17 focused desktop tests, 51 core Study tests and
two integration tests passed. qmllint6 and the release desktop build passed
with existing application import and unused Rust import warnings. Interactive
acceptance remains open.

21 December 2026 — [Study and Review workspace](study-and-my-games.md#study-and-review-workspace)
(Parts 7–9, implemented for review). The top bar identifies the workspace
and game. Study tools or Review occupy the left column. The same tree and
SGF comments stay beside the board. Dividers remember proportions. Personal
identification and import feedback live in **Game / notes**.

Tree navigation ends temporary investigations. Review follows the analysed
path through shared ancestors. Selecting another branch opens Study at the
chosen node, including siblings with identical moves. Position-only estimates
require the selected turn and node. Contextual Back and the Study variation
return point remain separate. Preserve the original assessment. **Save up to
here** and save-control consolidation remain deferred.

Disposable checks covered the real Qt workspace at 1500 × 850, 900 × 600
and 1024 × 700 with enlarged type (`bash tests/workspace-layout.sh`), along
with the entry and Back script, Study toolbar, Review budget and both embedded
Review QML fixtures. PySide6 was unavailable for the full Python harnesses.
54 desktop tests passed with one ignored, alongside 51 core Study unit tests
and two matching integration tests. qmllint6, diff check and release desktop
build passed with existing application import and unused Rust import warnings.
Interactive acceptance remains open, including splitter drags and relaunch.

21 December 2026 — [Study workflow, first pass](study-and-my-games.md#try-a-variation)
(Parts 7–9, implemented for review). Preserve the game that was played.
Explore the game that might have been played. **Play variation** changes to
**Done** while **Playing variation** shows the board accepts moves. **Back**
beside Home returns to the starting node and keeps edits. A subsequent Back
uses the available source workspace or Home. Explicit Review saves offer
**Continue playing** at the saved end, with Back returning to the decision.
Manual play from any displayed Review step still needs no save.

The return point belongs to the open document. Branch additions preserve it.
Undoing its creation or restructuring the tree clears it to prevent a return
to a different node. The original assessment, analysis, budgets, BQI and
schema are unchanged. Defer **Save up to here**, save-control consolidation
and automatic-save feedback to the second pass.

Disposable checks passed for 10 desktop Study tests, six candidate tests and
51 core Study tests. Offscreen Qt 6 covered the Study toolbar, both embedded
Review fixtures, Review budget and release startup. PySide6 was unavailable
for the full Python harnesses. The entry and Back script, qmllint6, diff
check and release desktop build passed with existing QML application import
and unused Rust import warnings. Interactive acceptance remains open.

21 December 2026 — Review search budget (Parts 7–9 and P1-06, implemented
for review). Multiplying saved visits by five caused unintended requests of
63,905 and 100,000 visits. The deeper budget now starts at 1,000 and only
explicit edits change the saved preference. Standard, batch and whole-game
settings remain separate. Review reuses sufficient evidence or explains why
the search is disabled. Remote safeguards, historical evidence, scoring,
ranking and the original assessment are unchanged.

Disposable offscreen checks passed for repeated investigation, exact requests
and preference persistence across two processes (`bash tests/review-budget.sh`).
Both existing embedded QML fixtures and the Review entry script passed.
PySide6 was unavailable for the full Python harnesses. Seven desktop, 32 game
analysis and three batch tests passed. The Review panel passed qmllint6.
The release desktop build passed with the existing unused Rust import warning.
Interactive acceptance remains open.

21 December 2026 — Whole-game Review simplification (Parts 7–9, implemented
for review). Review opens with the graph and compact A–E table. Summary
remains the second tab. **Find significant moves** opens the existing ranked
list and collapses after navigation, retaining filters and scroll position.
**Investigate highlighted move** follows the table selection, initially A
when available. Board marker guidance moved to tooltips. The earlier
candidate ordering, safeguards, analysis and original assessment are unchanged.

Six desktop candidate tests, 32 core analysis tests and the Review entry
script passed. Disposable offscreen qml6 checks covered both embedded QML
fixtures, decision navigation, filter and scroll retention and five visible
rows at 420 × 720 and 640 × 650. PySide6 was unavailable for the Python
harness. qmllint6, diff checks and the release desktop build passed with the
existing unused Rust import warning. Interactive acceptance remains open.

21 December 2026 — [Candidate moves in Review](whole-game-analysis.md#candidate-ordering)
implemented for review (Parts 7–9, P1-03, P1-06 and P1-14). The table and
board share A–E. A stays vacant without a validated recommendation. B–E
follow original candidate visits. Selecting a row changes the list highlight
and names the move on the investigation button. Hidden candidates remain
available for played moves and explicit trials. The Decisions tab, underlying
evidence, BQI and the historical assessment are unchanged.

Six desktop and 32 core tests passed. The real-engine test stayed ignored.
Disposable offscreen qml6 fixtures exercised A–E, missing preferences, pass,
hidden refinements, manual replies, undo and Study saving. The five rows
aligned at 420 pixels. PySide6 was unavailable, so only the embedded QML
ran from the Python fixtures. The Review entry script, qmllint6, diff check
and release desktop build passed with an existing unused Rust import warning.
Interactive acceptance remains open.

21 December 2026 — Review navigation and continuation follow-up (Parts 7–9,
implemented for review). Interactive testing found that investigation controls
moved between tabs or disappeared below the fold. Home and Back now share the
top left. Back restores the recorded decision from a trial, then returns to
the originating activity. Investigation and stepping controls stay above the
graph. A legal click on a preview starts a temporary branch at that step.
Undoing all manual moves restores stepping. The heading follows the trial
while graph and score identify the recorded game. Saving remains explicit.

Disposable verification passed for six desktop candidate tests and 33 core
tests. Offscreen Qt 6 fixtures exercised toolbar actions, candidate and played
move previews, explicit trials, branching, pass, undo, failed and successful
saves and Back. The entry script checked all four return destinations.
PySide6 was unavailable, so the embedded QML ran directly with qml6.
Qt 6 lint, the diff check and the release desktop build passed with existing
application import and unused import warnings. Interactive acceptance and
live engine verification remain open. No change to the historical assessment.

21 December 2026 — [Manual continuations in Review](whole-game-analysis.md#play-your-own-continuation-in-review)
implemented for review (Parts 7–9, workflow only). Players can now try replies
at any displayed step before deciding whether to create a Study variation.
Review replays the suggested prefix and manual moves on a temporary board.
Return or navigation discards them. Explicit saving uses the existing Study
edit and revision checks. A failed save keeps the experiment available.
The original assessment and analysis evidence remain unchanged.

Deferred for separate review — KataGo on an unsaved experiment needs a
temporary request and result path. The existing focused search appends one
move to the recorded history and saves a refinement against that decision.

Eight focused desktop tests and five core tests passed with disposable
fixtures. Offscreen Qt 6 checks covered manual play, undo, navigation,
report replacement, failed saves, button handlers and recorded markers.
The QML fixtures ran directly because PySide6 was unavailable. The Review
entry script, diff check, Qt 6 lint and release desktop build passed with
existing application import and unused import warnings. Interactive acceptance
and live KataGo testing remain outstanding.

20 December 2026 — P1-03 accepted and implemented for review. Review and
focused replies used visit counts with different tie rules while other views
used array order. [Recommendation selection](whole-game-analysis.md#candidate-ordering)
now uses the unique validated `moveInfos.order` zero. Missing or ambiguous
leaders stay unavailable across reloads. Historical unranked arrays preserved
engine order, so only an intact original first entry serves as a fallback.
Refinements leave the original preference and candidate visits intact.
No migration, scoring, run selection or budget changes.

56 focused library tests and the Qt remote-forwarder test passed with
disposable fixtures. A JavaScript check covered Review’s top-five boundary,
missing recommendations, refinements and trials. Qt 6 lint, release desktop
build and diff checks passed with application import and unused import
warnings. No live engine or interactive acceptance test was run.

20 December 2026 — P1-15 accepted and implemented for review.
[Snapshot reports](my-games-snapshots.md#sharing-reports) previously embedded
whole saved runs, including source paths and nested provenance. The visible
engine record could disclose remote names. HTML and downloaded JSON now
select analytical fields for both original searches and refinements. Native
PDF and Chamber exports already select presentation fields. Stored evidence
and previously exported copies remain unchanged.

All 15 focused snapshot, HTML and Chamber tests passed, including disposable
privacy fixtures and decoded SGF and JSON checks. An offscreen native PDF
check covered text, metadata and attachments. Qt 6 lint, release desktop
build and diff checks passed with existing lint and unused import warnings.
Browser print headers and footers remain under browser control.

20 December 2026 — P1-11 accepted and implemented for review.
[Chamber of Horrors](chamber-of-horrors.md) now identifies reviewed moves
by project path, canonical hash of the saved game history and move number.
SQLite can reuse a deleted game's ID. Older settings contain no independent
record of the original history, so those markers remain stored but inactive.

Disposable Chamber tests passed for ID reuse, reimport, legacy keys and
hiding or restoring individual moves. An offscreen Qt test with a stub model
checked marking, unmarking and Hide reviewed. Qt 6 lint, the release desktop
build and diff checks passed. Lint reported unresolved application imports
and unqualified access. The build warned about an unused import.

20 December 2026 — P1-16 accepted and implemented for review. A forwarder
name could survive a network change, and two missing configuration hashes
could match. [Remote reuse](katago-integration.md#what-identifies-remote-analysis)
now requires the version and both hashes. Incomplete replies allow fresh
analysis in one session. Saved runs remain readable. A paused weak run
cannot resume or gain new candidate results. Local keys, fully identified
remote keys and P1-04/05 inclusive reporting eligibility remain unchanged.

Disposable tests covered absent, partial, changed and matching replies,
queue pauses, checkpoint restoration, candidate analysis and historical
reports. 47 focused library tests, the Qt remote candidate test, the engine
setup script, Qt 6 lint, release build and diff checks passed. Lint warned
about application imports and the build reported an unused import.
No live remote analysis or interactive acceptance testing was performed.

17 December 2026 — P1-06 accepted and implemented for review. Chamber and
Move Map labelled the request as visits even when a search finished short.
Both now show the budget and pre-move root count, with candidate counts in
tooltips and the Chamber printout. [Review](whole-game-analysis.md) identifies
separate post-move root visits. Reports and exports label settings as budgets.
Missing evidence stays unavailable. Storage, snapshots, ranking, selection,
scoring and engine requests are unchanged.

All 17 focused library tests passed using disposable evidence, including a
200 budget, 143 root visits and 89 and 7 candidate visits. Move Map and both
trend JavaScript suites passed. A temporary Qt 6 offscreen test with stub
data covered both dialogs and Review because PySide6 was unavailable.
Qt 6 lint exited successfully with import and unqualified-access warnings.
The release desktop build and `git diff --check` passed. No engine was run.

17 December 2026 — P1-14 accepted and implemented for review. One malformed
candidate could block a position or supply an invalid comparison.
[Individual checks](katago-integration.md#candidate-evidence) now isolate
damaged moves and lines on receipt and when reading historical evidence.
[Existing rankings](whole-game-analysis.md#candidate-ordering) remain distinct.
A missing leader leaves the corresponding preference unavailable. Checkpoint
promotion preserves the original payload. Root checks, scoring, selection,
budgets and schema are unchanged.

Disposable tests covered mixed candidates, invalid lines, ranking ties,
historical rows, focused results, reports and checkpoint recovery. The
focused core run passed 71 tests with one real-engine test ignored. Three
Qt coordinate and continuation tests passed. Qt 6
lint, the release desktop build and diff checks passed. The build reported
an unrelated unused import in `joseki_model.rs`.

17 December 2026 — P1-04 and P1-05 revised for review. Acceptance testing
found strict matching excluded 82 of 132 games from Trends and all 20 recent
games from Report Card. [Selection](whole-game-analysis.md#standard-whole-game-analysis)
now prefers completed standard evidence and accepts suitable completed
alternatives. Review ✓ remains available. Strict reporting requires a
user-selected reference. Mixed settings have expandable details. New
snapshots record the policy. The factory budget remains 200 and existing
preferences carry forward. Pending batches skip completed games. Explicit
requests at other settings check compatibility before queuing. Execution,
checkpoints and saved queues keep their original identities.
This supersedes the 16 December post-import eligibility description below.

Disposable regressions cover mixed builds and budgets, partial investigations,
consistent selection, strict snapshots, historical exports and explicit higher
budgets. Rust regressions, live and saved Trends and Review entry scripts,
Qt 6 lint, release build and diff checks passed with warnings from lint and
the build. Repeat interactive acceptance remains open. The assessment and
packaging hold are unchanged.

17 December 2026 — P1-12 implemented for review. A failed professional
catalogue load now ends the startup wait and shows the path and error.
Users can open the existing chooser or continue without a database.
If neither default validates, a present or previously opened managed path
still gets an open attempt so a missing or damaged database is distinguishable
from first run. Default precedence and settings are unchanged.
Disposable catalogue and startup handler tests passed. The Qt release build
passed and an isolated launch showed the failure screen for corrupt SQLite.

17 December 2026 — P1-10 implemented for review. Catalogue imports now share
the My Games single-game check to avoid silently dropping later games.
Rejections report the top-level game count and batches continue. Side
variations and Studies are unchanged. Six focused tests passed using
disposable data, including both catalogue batches. The Qt release build passed.

17 December 2026 — P1-09 implemented for review. Professional Games and My
Games catalogue played games. Flattening later setup into the initial board
changes the evidence. Professional imports, manual files, OGS downloads and
Add from Study now check [setup timing](database-design.md#catalogue-sgf-setup)
before extraction. Rejections suggest opening a Study and leave the rest of
the batch running. Studies, existing records and first-tree selection are
unchanged.

Verification used disposable projects and mocked downloads. 58 focused
tests passed, covering initial and handicap setup, passes, mixed nodes,
annotations, side variations, Study loading, batch publication and OGS
retry. The sandbox blocked a separate HTTP test from binding a loopback
listener. The Qt release build and git diff --check passed.

17 December 2026 — P1-07 implemented for review. Professional files and
directories and direct records such as played games could reuse a locator
with different moves. The importer now rejects a changed canonical history
or conflicting source metadata before publication. Matching reimports
still allow missing rank recovery. Catalogue recovery checks the same
metadata. Batch imports continue and report conflicts through existing
error summaries and logs.

Manual personal files and studies use history hashes, so changed moves get
a new locator. The study shortcut now checks matching manual metadata.
OGS already checked downloaded histories and still skips valid receipts.
No schema change, replacement or merge workflow. See [database design](database-design.md#reimporting-an-occurrence)
and [personal corpus](personal-corpus.md) for scope.

Verification used disposable data and mocked OGS responses. All 74 focused
tests passed, including mixed batches, formatting, metadata corrections,
history conflicts, grouping, receipts, removal recovery and publication.
The Qt release build and git diff --check passed. No live OGS or personal
data checks were run.

17 December 2026 — P1-08 implemented for review. P0-03 already archived
downloads when the last source disappeared, including confirmed pairs.
Partial removal left the receipt active because fetch checked only the
canonical game. Partial removal now archives and retires receipts for the
removed OGS URL across accounts in the same transaction. Other URLs sharing
the moves remain active. Grouping, managed files, publication and pending
removal recovery are unchanged.

Fetch skips a receipt only when its OGS occurrence still belongs to that
game. No migration or startup cleanup runs. On a requested fetch, after
parsing the replacement and checking its history, archive a stale receipt
before restoring the occurrence so an interrupted retry cannot hide missing
indexing. Recheck the occurrence and canonical hash under the writer lock
before recording success after indexing.

Verification used disposable projects and mocked OGS responses. All 32
focused tests passed, including partial and paired removal, multiple
accounts, repeat fetch, retained analysis and SGFs, cancellation, forced
transaction failures, retry and removal recovery. The Qt release build and
git diff --check passed. No live OGS or personal data checks were run.

17 December 2026 — My Games cross-source copies implemented for review.
The [repeated-import follow-up](#repeated-imports-in-my-games) records the
scope and evidence. The catalogue now groups confirmed pairs before all
filters, counts, sorting and paging. The assessment remains unchanged.

17 December 2026 — My Games tester requests implemented for review.
The catalogue highlights the winning name while keeping ranks in regular
type. A result dropdown filters source occurrences before paging and
shows the full matching count. Personal wins and losses require exactly
one side linked to Me. See [My Games names and results](my-games-names.md).
The assessment and its review decisions are unchanged.

Verification used disposable fixtures. All 55 catalogue, game-list and
player-directory tests passed. An offscreen Qt 6 delegate check covered
winner styling, selection, column swapping and escaped names. A second
offscreen check covered the dropdown and reset action. Qt 6 lint completed
with warnings. PySide6 was unavailable for the full Python UI scripts.

17 December 2026 — P0-05 implemented for review. New games now finish
their catalogue changes inside the transaction before publishing a move file.
Under the existing writer lock, reuse a P0-04 verified file or flush and sync
a same-directory temporary file, publish without overwriting, then sync the
directory chain on Unix before SQLite commit. Duplicate and added-source
imports skip publication. No schema change or startup scan is required.

A process interruption can leave a staging file, or a complete unreferenced
file if SQLite did not commit. Retry the original import to reuse a matching
complete file. A conflicting file blocks publication. No automatic repair
or removal of existing data was added. P0-03 recovery remains separate.

With writers stopped, run `bermuda audit-moves <project>`. The read-only
audit reports missing, corrupt, mismatched and unreferenced files, invalid
references, staging files and pending removals. It checks both supported
layouts and exits nonzero on findings. It bypasses migrations and recovery.
A nonempty WAL requires temporary space for a private catalogue and WAL copy.
Canonical identity excludes source metadata. External path replacement races
remain possible. Sync cost and power-loss durability depend on storage.

Linux verification used disposable databases. A killed 1,000-game synthetic
import left 346 committed games with a clean audit. Retry recognised 346
duplicates, imported 654 and audited cleanly. Regression tests cover staging,
publication collisions, metadata and commit failures, retry, read-only
inspection and removal recovery. 371 Rust tests passed, three real-KataGo
tests were ignored and the unrelated OGS loopback test was excluded.
The Qt release build and `git diff --check` passed.

17 December 2026 — P0-04 implemented for review. P0-03 already derived
deletion targets from the canonical hash, checked links and game identity,
and protected reimports under the catalogue writer lock. Catalogue reads,
index builders and pattern searches still trusted stored paths. New imports
could follow links or truncate an existing file.

These operations now share the managed move-file checks. Only exact hash
paths with Unix or Windows separators are accepted. Bermuda constructs the
native path from the hash, rejects links and Windows reparse points below
the database root, and checks the decoded game's canonical identity. The
original schema-2 layout from `3a590ef` (`games/<hash>.moves`) remains
readable. As in P0-03, removal requires the hash subdirectories because
the recovery record contains only a hash. No migration is needed.

Imports create files exclusively and reuse an existing matching file
without changing its bytes, including embedded metadata. Import, removal
and recovery check both separator spellings for conflicting catalogue
claims. Explicit CLI file conversion, inspection and replay use user-supplied
paths and remain separate. Original SGFs, studies and analysis are outside
managed move-file cleanup.

Verification used disposable Linux projects. Eight new tests cover corrupt
paths and hashes, links at each level, collisions, wrong games, indexing,
search, recovery and compatible layouts. The Rust package passed 366 tests
with three real-KataGo tests ignored and the unrelated OGS loopback test
excluded. The Qt release build and `git diff --check` passed.

The caller chooses the trusted database root. An external process changing
directories or files between checks and filesystem calls can still race
access. Native Windows junction handling remains untested. P0-05 remains
open for atomic publication and consistency checks. Interrupted imports
can still leave partial or orphaned files. A conflicting or unreadable file
now blocks reuse and requires investigation.

17 December 2026 — P0-03 implemented for review. The previous My Games
removal committed before pruning the paused queue and replayed every retained
game. One unreadable game could interrupt cleanup. P0-01 remains in force.
Removal never opens the analysis store. Original SGF files, studies and
historical reports stay in place. The last source used to cascade-delete
downloaded OGS SGFs. The removal transaction now retains the original bytes
and remote identifiers in `retained_ogs_downloads` while allowing refetch.
There is no new archive UI. See the P1-08 update above for receipts when
another source survives.

Removing one of several occurrences retains the game, indexes, move file and
queue. For the last occurrence, check the managed file and paused manifest
before commit. Record the canonical hash and whether queue work is needed in
`pending_game_removals` in the same transaction as catalogue deletion. Retry
by hash under the catalogue write lock. Skip a reimported game, prune matching
whole-game jobs, adjust the checkpoint, then remove the verified file. A file
already absent during recovery is safe. Clear the record only after success.

The desktop distinguishes cancellation before commit from a removed entry
with cleanup pending. My Games reload, queue load and further removals retry
cleanup. A persistent error leaves the catalogue browsable but blocks queue
resume and further removals until resolved. Older unrecorded failures cannot
be reconstructed automatically. This assumes the existing active-analysis
guards. Concurrent analysis in another application instance is untested.

P0-04 overlaps because deferred deletion must derive its path from the hash,
reject symlinks and check file identity. Races with external path replacement
remain open. P0-05 overlaps because an importer can reuse a path. Recovery
rechecks ownership under the writer lock. Import publication and an audit of
existing files remain separate work.

Verification used disposable Linux projects and simulated catalogue and queue
errors, missing and replaced files, interruption before and after unlink,
repeated recovery, reimport and retained analysis. The library suite passed
341 tests with one existing ignored test and the sandbox-blocked OGS loopback
test excluded. Qt 6 offscreen checks of the removal dialogs with a fake
controller passed. PySide6 was unavailable for the full menu script. The
release desktop build and git diff --check passed. Actual power loss and
interactive desktop testing remain unverified.

17 December 2026 — P0-02 accepted. The proposed implementation protects the
previous SGF during explicit saves and automatic saves of comments, annotations,
variations, history and engine lines. It writes a private temporary file in the
same directory, flushes and syncs the complete SGF, then publishes it atomically.
New studies cannot overwrite a name collision. Existing studies must match the
bytes last loaded or saved. Linux uses an advisory directory lock and directory
sync. Windows uses file sharing restrictions, tempfile's replacement operation
and a second file flush. A sync failure after replacement is reported separately
so the editor retains the published revision. An external editor that renames
a file during the final comparison can still race the save.

Verification in an isolated Linux copy of 4445379 passed 51 core study tests,
9 Qt study and candidate-save tests, the release desktop build, offscreen
startup and git diff --check. Disposable tests cover partial writes, cleanup,
stale edits, collisions, deletion, lock contention, annotation and comment
persistence, variations and undo/redo. Native Windows replacement and sharing
tests, actual power interruption and interactive warning checks remain pending.
The source checkout was read-only during this work.

16 December 2026: each newly created saved KataGo run now records Bermuda's
canonical game hash and whole-game/focused-position scope. GUI review runs also
retain catalogue, Study Library and original SGF references where available;
Report Card batch jobs retain their project/game reference. This extends the
existing JSON run header without a database migration. Legacy headers still
load with unknown provenance, and ambiguous historical runs are not backfilled.
Tests cover canonical identity, creation/reopen, legacy decoding and batch
references. Report HTML inspection found its embedded percent-encoded analysis
downloads account for nearly all exported HTML size; storage changes remain a
separate decision.

16 December 2026: after either local SGF or OGS import, Analysis options offers
the full identified pending/partial My Games set, independent of the Report
Card's recent-game limit, plus a this-import selection when it differs. Both
choices deduplicate canonical games and omit completed runs. Existing analysis
settings and explicit start remain in the Report Card; a saved paused queue is
preserved and Resume remains separate. Regression coverage checks successive
imports and games older than the recent-game limit.

17 December 2026 — P0-01 accepted. Removing a My Games entry must never
delete saved analysis. Identical histories can be used by other projects
and studies. Removal no longer takes an analysis database path or deletion
flag. Preserve active-analysis guards and paused queue handling. Verify
removal of the last source and retrieval on reimport using disposable data.
See the P0-03 update above for recovery after partial removal failures.

9 December 2026 close-out: Gerry accepted the analysis workflow and UI polish,
including catalogue density, decision columns, graph marker labels and concise
analysis status messages. About now credits Gerry for project creation,
direction, interface design and testing; Matt Marsh for remote KataGo integration
and cloud testing; and ChatGPT/Codex and Claude for development assistance.
The dialog scrolls on smaller screens and its project links wrap.

**Packaging hold:** do not prepare new release packages, including Windows,
until Matt is happier with the cloud option. This does not block source fixes.
Windows packaging is manual during this hold: use Actions → Windows package →
Run workflow only when packaging resumes. Source pushes do not start it.
Next polish follow-up: reproduce and fix the reported PDF header problem,
using an affected export to identify which export route needs correction.
Review follow-ups to assess separately: Candidate moves retaining an old scroll
position, and showing a full continuation automatically after investigation.

OGS import, 11 December 2026: Gerry confirmed the first implementation works
on the desktop. My games → Add games now offers From files and From OGS. The OGS
dialog resolves a username/profile URL to a stable player ID, asks the user to
confirm it is their account, and remembers that account and the starting date.
The initial range is the last 90 days; it uses UTC completion dates, including
both endpoints, so older correspondence games completed recently are included.
Reopening the dialog extends the end date to today. Get games/Fetch again checks
the chosen range and downloads only records not successfully imported before.

This first version imports public, completed, non-annulled individual 19×19
games. No login is required. Private games, ongoing games, team games and other
board sizes are excluded. There is no automatic background/startup fetching in
this increment; a user starts each fetch. Importing does not start analysis or
replace the current study. Existing canonical games and analysis are preserved;
the OGS player ID identifies the user's colour even after a username change,
and attaches it to the existing Me identity. Successful remote IDs and original
downloaded SGFs are retained inside the personal project's database.

Downloads are serial, paced and bounded, with limited retries for rate limits
and server errors. Stop retains completed imports. A repeat checks the full
selected range, retries failures and repairs interrupted indexing without
advancing past missing games. Removing a game also removes its import-history
entry, so it can be fetched again deliberately. The result shows added,
already-present, skipped and failed counts, with an optional Analysis options
route. There are no automatic requests when Bermuda starts.

Validation: 323 core unit tests pass (one pre-existing ignored test), including
OGS pagination, duplicate recognition, unchanged saved analysis and Me identity,
completion-date filtering, retry, cancellation, HTTP rate-limit handling and
redirect rejection. The actual QML dialog is exercised with a stand-in model
at several window/font sizes; existing catalogue and review-entry checks pass.
A native Rust/Qt compile check also passes. A live isolated-library check
resolved Gerry's account, fetched the December
AciuZG game and recognised it on the next fetch without duplication. Gerry's
own library was not accessed during development. Packaging remains on hold.

Dialog polish follow-up: all Bermuda-owned dialogs now explicitly use 16 logical
pixels of left/right content padding, including nested confirmations, About,
OGS import and KataGo setup. This avoids relying on desktop styles that leave
the content flush against the frame. The About-only inner inset is removed,
and custom OGS/setup button rows align with the content. Native file/folder
choosers keep their system-provided appearance.

My games removal follow-up: each catalogue row has one compact game-actions
menu beside Analyse/Resume/Review, also available with a right-click. The menu
selects that row without opening Study; Remove from My games opens a confirmation
showing the players and date, with explicit Remove and Cancel buttons. The
confirmation keeps its original target if the selection changes. The separate
Remove selected game toolbar button is removed. Partial analysis retains
Review saved positions in the same menu; normal row/analysis clicks keep their
existing routes. Removal in the row menu is unavailable during analysis.
Offscreen interaction and layout checks use a fake store, including cancellation
and preserving an unrelated open Study. Gerry subsequently accepted the
clearer joined-button version described below on the desktop.

Discoverability follow-up: Gerry found the ellipsis too easy to miss. Replaced
it with a bordered dropdown arrow adjoining the main action at the same height;
the column is now Actions. The shared dropdown/right-click menu contains Open
in Study, Review saved analysis when available, Analyse/Resume/View progress
as appropriate, and a separated Remove from My games. The main button still
performs its existing one-click action. Offscreen checks cover these routes,
unknown/busy states and joined-button geometry at enlarged font sizes.

11 December 2026 close-out: Gerry confirmed OGS import works, accepted the
dialog padding and described the final joined game-action buttons as much
better. These changes are accepted for the development source and committed
together. Release packaging, including Windows, remains on hold.

PandaNet integration is deferred; downloaded SGFs continue through From files.
Scheduled fetching and any private-account access are future increments, not
part of this initial public-game import. The small About-dialog side-padding
request is also included in this source update.

9 December 2026: Analysis workflow polish is prepared separately on top of
cloud PR #2 (`f58341c`); Gerry has built and checked the workflow and row-height
correction on the desktop. My games now shows the
latest saved whole-game coverage and offers Analyse game, Resume analysis or
Review analysis. Partial games also offer Review saved positions; an active
review run offers View progress. Ordinary row clicks still open Study. First
analysis opens the review settings for checking; Resume restores saved rules,
komi and visits before starting. Status lookup is asynchronous, read-only and
independent of player-name identification or the current engine. It is limited
to loaded My games rows and never scans the professional catalogue.

Review keeps saved results visible during engine identification, reports when
the current engine/settings select a different run, and retains previous
results after a startup failure. The graph, progress, Pause, tabs and decision
filters remain above the scrolling details. Decisions use compact columns;
before/after figures appear only for the selected move. General explanation
and saved analysis settings are available under About these estimates.

Validation: core/integration tests, catalogue coverage tests (absent database,
complete/partial/latest runs, history and scope, removed engine files), actual
Qt 6 review/cell tests at 1000×850 and 640×650, navigation-route tests and QML
parsing pass. Full Rust/Qt compilation is not available in the test environment
because the Qt development installation is missing. Gerry subsequently checked
the native build and workflow. No engine defaults, run identities,
analysis concurrency or saved analyses are changed by this patch.

Desktop follow-up: catalogue and search-result rows now honour their native
content height and padding. Fixed row heights clipped analysis buttons and
text with the desktop style. A Qt test of the actual catalogue delegate
reproduces the clipping before the correction and passes afterwards for
pending, partial and complete states at 10, 14, 20 and 28 point fonts.

Compact follow-up, accepted on desktop: My games combines coverage
and action into one button (Analyse, Resume with saved-position count, or
Review with a completion tick). Partial games retain their saved-review menu.
The narrower analysis column follows the font size. Review combines its move
heading, groups settings/saved results/reanalysis/help under Analysis, and hides
the completed progress bar and idle Pause. Start, Resume and active Pause stay
directly available. Graph measure, estimate, navigation and suggestions share
a wrapping strip, leaving more room for decisions without reducing font size.
Errors and partial progress remain explicit. Qt interaction/layout checks cover
the menu actions, complete/partial/busy/error states, narrow windows and enlarged
fonts; QML parsing passes. No analysis or storage behaviour changes.

Row-spacing follow-up: catalogue rows now use two-pixel vertical padding and
analysis buttons size to their text, avoiding the theme's dialog-button minimum
height. Fonts and horizontal layout are unchanged. The actual delegate passes
the existing 10/14/20/28-point clipping checks; the 10-point test row falls from
40 to 28 pixels. Superseded by the catalogue density follow-up below after
comparison with Saved studies on Gerry's desktop.

Decision-table follow-up: headings and rows share column widths and padding,
including the scrollbar allowance. Numeric values stay right-aligned even when
their digit counts differ. Qt checks compare every column against its heading
at narrow/wide sizes and enlarged fonts; Gerry accepted the desktop layout.

Catalogue density follow-up: match Saved studies' 38-pixel starting row height,
remove the outer vertical gap and grow rows only for their actual content.
This replaces the theme-scaled grid-unit minimum. Native analysis buttons keep
their natural height, including styles that draw text in the background.
Horizontal columns and font sizes stay unchanged. Layout checks cover standard
and enlarged theme grid units and fonts. Gerry confirmed the home layout on KDE.

Graph marker legend: a short label beside the graph controls identifies the
largest win-chance drops or point losses, following the Decisions ranking and
colour filters. Its tooltip explains the eight-move limit and how to investigate.
The legend wraps in narrow panels and hides when there are no matching decisions.

Investigation status follow-up: review shows a short task message while a move
is investigated, rather than engine startup/backend/model diagnostics. Whole-game
engine wait messages are similarly kept out of the reading flow; saved-position
progress and errors remain visible. Raw status stays available in the tooltip.
Qt checks cover changing local/remote diagnostics without moving the graph,
stopping, completion, errors and whole-game progress. Gerry accepted the result.
The same presentation now covers Report card batch startup and reconnects, both
on the report and in its progress dialog. Game counts/rates and failures stay
visible; setup/test diagnostics remain available in their existing screen.


9 December 2026: Pattern search gains **Search this position** and
**Find previous match**. Repeating a search uses the displayed board and keeps
its selected rectangle and database. Finding a previous match walks backwards
along the active game line and stops at the nearest earlier position with any
match; it does not rank earlier positions or require a minimum match count.
Only one database scan runs at a time. Positions whose selected area is
unchanged since a confirmed miss are skipped. Cancel, failure or reaching the
start without a match restores the starting position; after a match, Return to
move restores that position even after opening a result game.

Results identify their source move and database, and indicate when the board
has changed. Adjust area and Choose new area work on the displayed position
without restoring an old search source. Return to source remains explicit.
The embedded results table now follows its Study host rather than the hidden
catalogue tab, and completed empty searches show a placeholder. Study and
Report card each show a single Home button at the upper left.

Validation: asynchronous search tests and a Qt 6 workflow/control harness cover
first-match stopping, unchanged areas, cancellation and late callbacks, errors,
start-of-game exhaustion, exact starting-node return, repeat-search inputs and
wrapping controls. Qt 6 parses all three changed QML files. Gerry confirmed the desktop build
and workflow checks on 9 December 2026. GPU database
search remains a separate future investigation.


8 December 2026: ROCm accepted for Gerry's native RX 9070 XT development setup.
KataGo 1.18.1 (revision 92ee95c0a4b25fec214da00951ab69e97e207729), built
with HIP 7.2.53211 for gfx1201 using Tumbleweed's ROCm packages, passed
testgpuerror on 2,247 positions with FP16 and batch limit 64 (exit status 0).
Direct analysis of the same 266-position game took 169.88 s sequentially and
142.99 s queued, or 93.95 and 111.62 positions/minute. Bermuda's full desktop
run then displayed 109.3 positions/minute, versus the accepted OpenCL 40.6:
about 2.69 times the throughput. No separate desktop stopwatch time was recorded.
The network, 1,000-visit budget, Japanese rules, komi 0.5, two analysis threads,
32 search threads per position and batch limit 64 were retained.

This is a validated local backend choice, not a change to Bermuda's generated
defaults or a claim that ROCm wins on every AMD card. Preserve the patched
OpenCL executable, configuration and tuning file as the fallback. Local
promotion uses a byte-identical dedicated ROCm configuration and a backed-up
Development launcher; saved analysis identities remain valid. Build commands,
numerical results, timings, comparison limits and rollback details are in
[the RX 9070 XT ROCm record](katago-rocm-rx9070xt.md).

6 December 2026: Whole-game analysis now keeps at most two positions outstanding,
with immediate reply notification instead of fixed 50 ms polling. Replies are
matched to their requests and committed even when they arrive out of order;
the graph retains move order, and Pause/resume reuses completed replies beyond
a gap. Position-only and interactive analysis retain their existing roles.
Engine configuration and saved-run identities are unchanged. Synthetic engine
tests cover concurrent dispatch, out-of-order replies, cancellation, restart,
engine errors and reuse of saved results. All 312 core and integration tests
pass; three tests needing real KataGo remain ignored in the automated suite.

Desktop acceptance confirmed by Gerry on 6 December: the same 266-position
game completed at a displayed 40.6 positions/minute, compared with the earlier
Bermuda baseline of 26.7 (about 52% higher throughput). No separate stopwatch
time was recorded for this run. Pause followed by Resume also completed
successfully. Accepted local settings: two analysis threads, 32 search threads
per position, batch limit 64, the existing patched OpenCL engine, FP16 storage
with FP32 computation, and the existing b18 network. Batch 64 is specific to
this tested setup, not a new default for other hardware.

Investigation identified at this checkpoint (ROCm outcome recorded above): the remaining RX 9070 XT /
NVIDIA L4 performance gap. Local direct queued analysis reached 43.10 positions
per minute versus Matt's reported 125; these single local runs and different
network weights/backends do not establish Rusticl as the cause. Investigate
backend/precision, driver/libclc, tuning and CPU/GPU workload with controlled
comparisons. Preserve this accepted working baseline and compare numerical
results as well as speed before adopting further engine changes.

4 December 2026: My games now has Add games, Report card and an Options menu
containing Manage names. Report card opens a full-width Overview without
automatically loading a game, with routes to Progress & reports and Chamber
of Horrors. Returning from a chamber investigation preserves its filters,
loaded collection and scroll position. Duplicate-date game records and the
chamber's detailed control layout remain follow-ups.


4 December 2026: Chamber of Horrors now has a remembered minimum estimated
point-loss threshold (default 3), applied before ranking and the position limit.
No filler positions are added when fewer qualify. Later: costly passages,
showing stretches of accumulated estimated loss without claiming that score
changes alone establish lost sente as their cause.


4 December 2026: Chamber of Horrors is available beside Report card in My games.
It reads the latest saved whole-game run per canonical personal game, ranks
only the user's assessed moves by estimated points lost or win-chance drop,
and offers all/30-day/90-day/custom periods, 1–200 positions, one per game,
persistent Reviewed markers and Hide reviewed. Unknown dates appear only in
All games. Cards show the pre-move board, played square and recommended A,
date, ranks and saved settings. Investigate opens the exact saved run and move;
Return to Chamber of Horrors restores the collection. Printable HTML provides
browser Print / Save as PDF. No new engine analysis is started by the collection.
Recurring themes and a hidden-answer quiz remain later work.
Core selection and QML smoke tests pass; full desktop acceptance is pending.


4 December 2026: Opening whole-game review automatically loads the latest saved
run for the loaded game/line, regardless of current engine/configuration.
Its saved settings remain visible. Active analyses are left alone, explicit
report/snapshot selection is unchanged, and starting/resuming still uses strict
run identity. Games without saved results open normally.

4 December 2026: Review headings now include the loaded SGF/catalogue game date.
A setup performance sample preserves an already passed setup test for unchanged
paths; report game-limit preferences use moyodb.ini; the batch controls explain
missing player names. --version and --help exit before Qt starts.
Follow-up from Matt's testing: reuse the engine between related analyses,
offer earlier results when engine/config identity changes, clarify batches that
skip games analysed at other budgets, and ignore/clean empty interrupted runs.
Also retain elapsed analysis time after completion. Chamber of Horrors follows.

3 December 2026: My games catalogue searches now accept a case-insensitive part
of a player or opponent name (no wildcard syntax required). Exact professional
catalogue searches and identity assignment remain unchanged. Show all games
resets the search, empty results offer the same action, and applied criteria
remain visible while editing fields.

3 December 2026: My games now offers Clear import highlights above the list.
Recent imports use a light tint and outline, separate from the solid selected
row. Clearing the markers preserves the current selection and all game data.

23 November 2026: Study → My games now checks the existing player-name aliases.
Recognised personal games offer Add to My games; existing entries show In My
games. This is my game… lets the user choose Black/White for one game, with an
optional remembered alias for future imports. Game-local links and remembered
names are saved atomically with the imported metadata; source SGF data and the
open study are preserved. Core identity/import regression tests pass; full
Rust/Qt desktop build and interactive acceptance remain to be checked.

QML parsing and an isolated dialog interaction check also pass.

Saved-study deletion follow-up: deleting an open saved copy now keeps the board,
notes and variations in memory as an unsaved study. Active, parked, search-source
and retained played-game references are detached only after the file is removed
successfully. Save study then creates a new file. Confirmation explains this;
success and errors are visible in a dialog. Original SGFs, My games and KataGo
analysis are untouched. Desktop acceptance remains pending.

## Purpose

This document records Bermuda's current development order.

The other documents under `docs/` describe architecture, strategy or individual
subsystems. They may discuss future possibilities, but this workplan is the
source of truth for project-wide priorities.

Bermuda is now well beyond the original sequence of database core, importer,
position index, pattern search and future graphical interface. Those pieces
exist together in a substantial desktop application, alongside My Games,
local play and working KataGo analysis.

The question is therefore no longer simply which isolated feature comes next.
The task is to make these parts form one coherent study workflow.

## Played-move visibility — 24 November 2026

Implemented: single-position review now shows the recorded next move with the
same square outline as whole-game review, including when it coincides with a
KataGo candidate. The played move's colour, coordinate and move number stay in
the fixed heading. Removed the redundant “differs from recommendation” warning;
a matching best move still has a short confirmation. Passes remain textual, and
trial variations do not display a misleading recorded-move marker.

Validation: the actual QML review panel passes an isolated controller test for
single-position and whole-game review, candidate overlap, investigate/return,
preview suppression, stale reports, passes and game end. Full application build
and visual confirmation on Gerry's desktop remain the final local checks.

Next: Chamber of Horrors report design.

## Guiding principle

Bermuda's central question remains:

> **We got here somehow — who has got a map?**

**Bermuda organises evidence; KataGo evaluates; the player investigates.**

Bermuda should expose evidence that the user can investigate rather than
replace that evidence with an unexplained judgement.

Three sources of evidence must remain distinct:

- **Professional evidence:** what strong human players actually played.
- **Personal evidence:** what the user repeatedly does in their own games.
- **KataGo evidence:** what a strong Go model estimates about a position.

They may meet on the same goban, but they do not answer the same question.

## Current baseline

The present application already provides:

### Professional corpus

- large SGF collection import;
- canonicalisation and duplicate detection;
- source provenance;
- replay including setup stones, captures, passes and ko;
- position indexing;
- catalogue browsing and filtering;
- exact-position search;
- rectangular pattern search;
- rotations, reflections and colour reversal;
- distinct occurrence and game counts;
- continuation analysis;
- candidate filtering and comparison;
- navigation into supporting professional games.

Pattern search remains deliberately geometric. It should not acquire hidden
strategic judgement merely to make its results look more plausible.

### Desktop application

The permanent Qt/Kirigami layout separates Library (Professional games / My
Games) from Study (new patterns, SGFs, joseki and saved studies). The old UI
switch has been removed. Pattern controls are grouped below compact SGF
comments; matching games appear directly below the continuation summary and
filter in place. Board orientation controls sit beside Return to joseki above
the move slider. See `navigation-trial.md` for the accepted layout.

Pattern Search and KataGo are peer investigation tools. Influence is an
independent overlay rather than a third evidence source.

### My Games

A separate personal corpus exists and already supports:

- creation on first use;
- catalogue browsing;
- replay;
- pattern search;
- local game play;
- legal moves and captures;
- pass, undo, resign and finish;
- retained review of a finished played game;
- SGF export;
- adding a played game to My Games.

My Games now has personal identity mapping, saved-analysis report cards and
resumable batch analysis. Recurring themes and changes over time remain future work.

### KataGo

The first interactive KataGo milestone is implemented:

- Rust protocol types;
- process adapter;
- deterministic tests;
- optional real-engine integration tests;
- conversion from Bermuda positions to KataGo positions;
- setup stones, passes, history and side-to-move support;
- analysis of the displayed position;
- visit-budget control;
- inline KataGo investigation mode.

Interactive analysis now runs on a background worker and reuses KataGo across
requests. Whole-game analysis, persistent reports and continuation preview/save
are implemented. The user accepted graphical candidate exploration and deeper
candidate analysis on 15 October 2026.

## Agreed development order (updated November 2026)

This order supersedes the September roadmap and the older release sequencing in
`workplan-status.md`.

### 1. Fix Windows startup and memory — awaiting tester information

Investigate excessive memory use after indexing and relaunch. Preserve the
affected database, test with an isolated profile, provide startup without
reopening the database, and detect interrupted indexing with recovery/rebuild.
The issue remains open pending further information from a Windows user.

### 2. Improve long-running tasks — current work complete

The 14 October checkpoint (`1aa24f8`) contains task progress, recovery and
continuation, database identity and selection improvements. The user verified
the final default-database usability changes. See `database-operation-progress.md`
for delivered behaviour and limitations. Continue monitoring rates/ETA,
checkpoints, pause/resume, restart recovery, memory and responsiveness as other
long-running operations are introduced; this is not a claim that every task
already implements every facility.

### 3. Complete KataGo game analysis — current work complete

- Analyse whole games, including individually selected professional games.
- Save results with engine/network details and explicit analysis settings.
- Provide a clickable score graph, significant-decisions list and comparison
  of suggested continuations.
- Allow deeper analysis of selected positions and saving variations/comments
  into a study.

Whole-game analysis, per-position SQLite checkpoints, exact-settings resume,
clickable score/win-rate graphs, ranked estimated score changes and candidate
continuations are implemented. Results retain engine, network and configuration
SHA-256 identities, rules, komi and visits. Deeper single-position analysis is
available after pausing a run.

The completed workflow leads with candidate next moves and their estimates.
Clicking a candidate on the board or in the list previews its stone immediately.
Optional engine continuations are shown as numbered stones, with Previous/Next
and a slider. Return restores the source position. A chosen move or full line
can be saved with comments/provenance as one undoable Study edit.

**Analyse this candidate more deeply** searches the position after the chosen
move with a separate visit budget. Completed refinements persist alongside the
matching game analysis, update the candidate's estimate and continuation, and
retain stable candidate letters. The whole-game score graph remains separate.
Stopping retains previous results. The Analysis details button was removed;
engine/network/configuration provenance is still retained internally.

On 15 October the user confirmed that the graphical continuation and deeper
candidate workflow work, and found the latter useful for investigating “why is
this move bad?”. This is player-led investigation, not automatic verbal Go
coaching. The permanent navigation and inline pattern-results layout are also
accepted. See `whole-game-analysis.md` for implementation and validation scope.

**Accepted checkpoint:** The user completed the item 3 workflow review and
accepted the current-position and whole-game candidate workflow, saved results,
deeper investigation and saving continuations into studies. Item 3 is complete
for the agreed scope. Version 0.8.3 release preparation followed on 26 October.
Presentation improvements continued during the 29 October My Games work.

Items 2 and 3 are complete for their agreed scope. Item 4 is in progress.
Release regression checks remain ongoing maintenance.

### 4. Find recurring strengths and weaknesses in My Games

Use saved analysis to identify decisions worth investigating; find repeated
patterns and behaviours across personal games; connect examples to professional
searches; eventually show changes over time.

**29 October first increment:** My games reuses the existing player-name editor
through **Manage names…**. Explicit source-name links share a preferred display
name without rewriting SGFs; one identity can be marked **Me**. The selection
is stored in the personal database, survives rename/restart, and clears on
identity deletion. This is identity groundwork only, not longitudinal analysis.
The user has accepted the simpler name-selection workflow and the default label
**Me**. See `my-games-names.md` for usage, compatibility and validation.

**29 October report-card increment (built and exercised by the user):**
My games gains a report for the most recent 20 unambiguously identified canonical
games. It reuses saved whole-game results, shows complete/partial/pending coverage,
groups comparable settings, charts estimated loss for the player's moves, and
opens decisions in the existing candidate/Why not this workflow. It does not
launch analysis on import. See `my-games-report-card.md`.

**29 October batch increment (running on the real personal collection):**
**Analyse pending games** snapshots the report's pending/partial selection,
processes games sequentially, saves queue and position checkpoints, and offers
explicit pause/resume across restart. Source komi is used with a visible fallback;
engine/settings identities protect resumed results. The report now says **Back
to Home** and unassigned analysis-controller QML warnings are addressed.

**29 October review usability checkpoint:** Decision review identifies game, date,
player colour, actual move and result; separates winning-chance drops from point
losses; adds graph ticks and already-low-win-chance context. The report opens with
an identified analysed game and provides Continue reviewing. Why not this shows
the trial immediately, provides a prominent return action, and keeps temporary
trials separate from lettered engine candidates. Saved trial results are retained
for reuse. The user reports that the revised flow seems good.

**30 October checkpoint:** The report's analysis controls are grouped together,
with Refresh beside the action and pause available even if the progress dialog
is hidden. These changes were tested, committed and pushed. The historical
29 October overnight test is not treated as proof of every recovery scenario.

**3 November import checkpoint (accepted in use):** **My games → Add games…**
accepts several SGFs without replacing the current study, reports duplicates
and file issues, reuses name mappings, and offers analysis options for the
imported selection, including older games outside the latest-20 report.
The user verified a four-file import with three existing games, then the
analysis-options workflow. The initial Qt Dialog property-name conflict was
corrected before acceptance; committed in `51092cc`.

The latest 20 games is a convenient current view, not a retention limit or an
agreed statistical sample size. Saved per-game analysis is the foundation;
fixed groups and historical comparisons are not yet implemented.

#### 4A. Preserve named game groups and analysis snapshots — implemented and accepted

- Select games explicitly or by a date range, then save a named group with
  fixed membership. Later imports must not change it. Show dates, game count,
  player colour and identity coverage; allow overlapping groups but identify
  overlap when comparing them.
- Keep the group of games distinct from an analysis snapshot. A group may have
  several snapshots; each records the actual analysis runs and their coverage,
  engine/network/configuration identities, visits, rules and komi.
- Freeze the evidence underlying a saved report, not merely a pointer to a
  mutable latest result. Completing partial analysis or analysing more deeply
  creates an explicit new snapshot; it must not silently rewrite the old one.
- Preserve the source game/position references needed to inspect a snapshot.
  Game deletion, identity edits and analysis cleanup must explicitly handle
  these references rather than quietly invalidate history.
- Show complete/partial/pending/excluded coverage and snapshot creation date.
  Saved partial snapshots remain visibly partial.

**First implementation (5 November):** The report card now offers **Groups and
snapshots…**. Select games explicitly or by an inclusive date filter, save a
fixed group, then capture separately named reports. Group membership, names and
your playing colour are fixed at group creation. Main-line SGF copies and full
analysis evidence live in the personal project's `personal-snapshots.sqlite3`,
separate from mutable checkpoints. Source deletion, identity edits and subsequent
analysis do not rewrite a saved report. Unknown/ambiguous identities are retained
as explicitly excluded members; partial and missing analysis remain visible.

**Print / Save as PDF** is included through a self-contained browser report,
with optional individual game pages, score graphs and position diagrams. It
prints the chosen frozen snapshot. This is a read-only archive view; interactive
live review remains unchanged. See `my-games-snapshots.md` for the workflow,
storage/retention policy and checks. Automated preservation tests pass; local
application use and graphical printing were accepted on 5 November 2026. Side-by-side group comparison is 4D.

**Acceptance:** Save an October group and report, import November games, and
reanalyze an October game. After restart, the original membership and report
remain reproducible and the new analysis is separately selectable. Check summary
and individual-game printouts against the preserved evidence.

#### 4B. Collect decisions with the player's interpretation

- Save a decision from review with game, move, player colour, actual move,
  analysis reference, notes and optional variations. Include good decisions
  and uncertain cases as well as estimated mistakes.
- Let the player create and amend labels such as missed threat, unnecessary
  defence or wrong direction. These are interpretations, not engine diagnoses.
- Keep measurable context separate: estimated point loss, change in winning
  chances, already-low winning chances, board region and analysis coverage.
  Phase filters may be useful, but their definition must be visible and
  provisional rather than presented as strategic understanding.
- Reuse the existing candidate, Why not this and save-to-study workflows.

**Acceptance:** A labelled example survives restart and reanalysis, opens at the
correct pre-decision board, and keeps the player's note separate from changes
in engine estimates. Labels and example selection remain editable.

#### 4C. Find recurrence and connect professional evidence

- Group examples by player labels and explicit position/pattern searches.
  Show occurrences, distinct games and the underlying examples.
- Allow related decisions in one fight to be linked as one episode; do not
  count a sequence of consequences as several independent recurrences without
  making that distinction visible. Automatic fight recognition is not required.
- Provide a direct route from a personal example to the existing professional
  pattern search, retaining the chosen area and orientation. Save useful
  professional examples back into the study with provenance.
- Keep professional continuation frequency distinct from KataGo evaluation.
  Geometric similarity is evidence to investigate, not proof of a shared cause.

**Acceptance:** A theme can be inspected across several separate games and
followed into supporting professional positions without losing the original
personal decision or notes.

#### 4D. Compare fixed groups over time

18 November 2026: a first distribution-trend increment is implemented for
acceptance. Reports now has an explicit library, new-report workflow and in-app
Trends tab; the live report count and saved-group recent-game selection are user
selectable. Trends reuse frozen loss-bucket percentages, separate incompatible
settings, show coverage and dates, and flag shared games. Existing reports are
preserved. This brings forward the requested numerical trend view; theme-based
comparisons and interpretation still depend on 4B/4C and remain below.

- Compare two named groups using explicitly selected snapshots. Show changes
  in theme frequency, severity and supported strengths, with clickable examples
  on both sides.
- Display denominators: games, assessed own moves, labelled examples and missing
  analysis. Offer rates per assessed move or distinct game where appropriate;
  hand-labelled counts alone must not be presented as unbiased error rates.
- Keep compatible analysis settings distinguishable. Changed engines, networks,
  budgets or coverage may explain a difference; offer a deliberate matched
  reanalysis rather than silently mixing evidence or replacing the baseline.
- Surface relevant context, including handicap/komi, player colour, known
  opponent ranks and game conditions. Different opponents and game types can
  affect apparent progress. Sparse evidence should be described as insufficient.
- Prefer readable comparisons and example lists initially. A radar chart is
  optional presentation, not a reason to invent skill scores. Final measures,
  minimum sample requirements and group sizes will be chosen using real games.

**Acceptance:** Compare two unequal-sized groups and trace every displayed
change to its games and measurement basis. Missing or incompatible evidence and
shared games are visible. No overall playing-strength grade is inferred.

#### 4E. Turn chosen examples into practice — later within item 4

- Let the player turn a reviewed decision into an exercise, hiding suggestions
  until an attempt and then exploring alternatives and continuations.
- Preserve its source position, acceptable alternatives, evidence depth and
  player notes. Practice history is separate from evidence of improvement in
  subsequently played games.
- Reanalysis may change an answer or show that an exercise is unsuitable.
  Offer revision or retirement while preserving previous attempts and notes.
- Repetition scheduling and export can follow demonstrated need. This does not
  bring forward the separate professional-game next-move quiz proposal.

**Acceptance:** An exercise can be attempted, reviewed in its original game,
revised after deeper analysis and revisited without losing its history.

**Scope and inspiration:** The useful documented SWHub sequence is report →
position → investigation → practice. Its Game Focus features informed this
review; fixed named groups and frozen report evidence are Bermuda's explicit
requirements, not an assertion that SWHub implements them. The 3 November
review used public product documentation, not copied implementation code:

- [WeiqiHub overview](https://github.com/ale64bit/WeiqiHub/blob/main/README.md)
  and [BSD licence](https://github.com/ale64bit/WeiqiHub/blob/main/LICENSE.md).
- [SWHub overview](https://github.com/SoumyaK4/SWHub/blob/SWHub/README.md),
  [Game Focus release notes](https://github.com/SoumyaK4/SWHub/blob/SWHub/CHANGELOG.md)
  and [proprietary licence](https://github.com/SoumyaK4/SWHub/blob/SWHub/LICENSE.md).

HumanSL rank/style estimates, inferred human reading depth, automatic strategic
labels and elaborate skill radars remain exploratory, not agreed features.
No proprietary code, assets or wording are to be incorporated. Any future
reuse of BSD-licensed material requires a separate provenance/licence review.
Item 4 remains in progress. Each increment is to be reviewed with real games
before moving to the next; this is not authorization to build every stage at once.

### 5. Play against KataGo at a chosen strength

Offer tested strength settings, colour, handicap and time controls. Save played
games into My Games for subsequent analysis.

### 6. Later: play other people

Peer-to-peer play and/or Bermuda as an OGS playing client.

For ongoing online games, disable engine analysis, suggestions, pattern/joseki
lookup and other study assistance. Study tools become available after the game
has finished. This is a design requirement for a future playing client; the
current OGS feature only imports completed public games.

Alongside this sequence, continue release maintenance, session continuity,
measured search-speed improvements, search correctness checks and better
presentation of match context.

**Boundary:** Bermuda finds and organises evidence; KataGo evaluates positions;
the player investigates their significance. Move-number filtering and “fuseki
harvesting” are open ideas, not agreed features.

## Parallel maintenance

These activities do not need their own major stage.

### Repeated imports in My Games

17 December 2026 — The reported 135 entries for 132 canonical games included
three manual/OGS pairs with matching histories, players by colour and dates.
The earlier report of a repeated download alone remains unconfirmed. Preserve
separate occurrences for uncertain matches. See [My Games](my-games-names.md)
for the compatibility rule and removal behaviour.

The catalogue projection leaves provenance intact. Confirmed removal rechecks
the displayed source set and removes both members atomically, using existing
last-source recovery and OGS retention. See P1-08 above for individual OGS
removal while another source survives. Report Card already counts canonical
games once. Changing its unit for distinct plays sharing a history would
affect selections and saved reports and needs separate review.

Verification used disposable fixtures only. 78 focused tests passed, including
the three reported patterns, conflicts, result filters, pagination, Report
Card counts, removal, OGS retention and reimport with saved analysis. Both
removal prompts passed a Qt 6 offscreen check. The release desktop build
and git diff --check passed. The sandbox blocked the OGS localhost HTTP test.
PySide6 was unavailable for the full menu and layout scripts.

### Planned: consolidate local files and installation paths

Requested by Gerry on 10 December 2026; deferred housekeeping.

- Establish one organised support location for installed KataGo engines, networks,
  configurations and the preserved fallback. The working engine should have a
  stable installation path independent of disposable source/build directories.
- Group packages, benchmarks, logs and recovery copies in a clear development or
  archive area. Document what is essential, reproducible or safe to remove,
  including signing keys and tuning files; Downloads should not hold required
  runtime files.
- Document the locations of games, studies and saved analyses, and provide an
  **Open data folder** action. Keep the source repository's role distinct.
- Plan a reversible migration: inventory current dependencies, copy and verify
  files, update launchers and saved paths, then test before retiring old locations.
  Preserve saved analyses and their reuse, configuration contents, and the working
  OpenCL fallback.

Acceptance: Bermuda launches and analyses normally from the consolidated setup,
existing studies and saved analyses still open, and the cleanup guide clearly
identifies disposable files. Record the final layout and recovery route. This
entry schedules future work only; it does not move files or change packaging now.

### Real-use testing

Use Bermuda for genuine Go study.

Concrete failures found during normal study take priority over speculative
refinement.

Continue watching for:

- useful precedents hidden by search geometry;
- misleading geometrically valid matches;
- friction in search and continuation investigation;
- confusing provenance or corpus behaviour;
- UI instability during long-running work;
- ambiguity between professional, personal and KataGo evidence.

Do not tune search thresholds merely to imitate another program or obtain a
preferred number of matches.

### Professional data

Bermuda should not ship a professional game database.

Keep the import path robust enough that users can build and maintain their own
professional 19x19 corpus while retaining provenance.

Continue to protect:

- reproducible import;
- duplicate detection;
- metadata integrity;
- source provenance;
- index rebuildability;
- clear reporting of failed SGFs.

### Player catalogue

Continue expanding the supplied player catalogue conservatively.

Preserve:

- source provenance;
- stable Bermuda-owned identities;
- exact conservative mappings;
- local corrections taking precedence;
- deterministic catalogue generation.

Do not infer identity merely because two names look similar.

### Documentation

Keep surviving design documents aligned with the implemented architecture, but
do not duplicate the global schedule in each of them.

## Deliberately deferred

Unless real use supplies a compelling reason, defer:

- a special-purpose fuseki subsystem;
- opaque strategic ranking heuristics;
- automatic natural-language Go coaching;
- machine-learning clustering before existing pattern machinery has been
  exploited;
- routine KataGo analysis of the entire professional corpus;
- cloud accounts or cloud synchronisation;
- training a neural network on the user's games;
- speculative search-threshold tuning;
- decorative animation work;
- macOS packaging.

Bermuda should also resist becoming a general-purpose KataGo GUI. Engine
features belong when they improve investigation of professional precedent,
personal experience or the relationship between them.

## Immediate next task

4A was accepted and committed in `521aa04`: fixed named groups, frozen analysis
snapshots and graphical printable reports. The next main increment is **4B**,
keeping and labelling decisions for study.

The 7 November review polish adds recorded player ranks and a square board marker
for the actual next move, including when it overlaps an engine candidate. Verify
these in use before resuming 4B.

The Windows tester reports that resetting AppData permits startup, but creating
even a 30-game database causes the next launch to freeze/crash on an earlier
build. Obtain the exact version and preserve the failing profile/database; compare
a current-build relaunch with manual database opening. The cause is not yet known.

**8 November Study workflow repair:** keep the strapline in About only; group
Game/notes, Moves/variations, Pattern search, KataGo and Influence below the
comments. Expose branching directly and add explicit Save study with confirmation,
retaining automatic saving after edits and updating an existing saved study.
Interactive acceptance of this repair is pending before resuming 4B.

### Planned: remote/cloud KataGo analysis

Offer **This computer** and **Remote/cloud engine** in KataGo setup, using the
same review, whole-game and personal-batch workflows. This is an agreed work item;
provider selection and implementation are pending the user's service suggestions.
Investigate suitable APIs or a user-controlled remote GPU engine, including any
free/low-cost compute options; do not promise availability or pricing yet.

Before implementation, settle authentication and credential storage, explicit
consent to send game/position data, usage/cost visibility and limits, cancellation,
connection failure and checkpoint recovery. Preserve engine/network/settings and
provider provenance so saved reports remain interpretable and comparable. Remote
compute does not require cloud synchronisation of the user's library.

Keep existing CPU snapshots as a baseline when testing GPU or remote analysis.
A change in analysis quality is not evidence of improvement in the player's past
decisions.

## Documentation map

The surviving documents have distinct responsibilities:

- `bermuda-workplan.md` — project-wide ordering and current priorities;
- `bermuda-strategy.md` — Bermuda's research philosophy and interpretation of
  evidence;
- `application-design.md` — application behaviour and interaction model;
- `architecture.md` — overall software architecture;
- `database-design.md` — database and storage design;
- `pattern-search-design.md` — pattern-search semantics and evolution;
- `katago-integration.md` — KataGo integration architecture;
- `personal-corpus.md` — longitudinal My Games design;
- `player-catalogue-design.md` — player identity/catalogue design;
- `building-on-linux.md` — current build and run instructions;
- `packaging.md` — distribution and packaging strategy.

Git history is the archive for superseded design documents.

## Definition of progress

A Bermuda milestone is useful when it improves one or more of:

- correctness of evidence;
- access to the underlying supporting games;
- understanding of the context around a match;
- comparison of independent evidence sources;
- responsiveness and reliability during genuine study;
- ability for another user to install and understand Bermuda.

Feature count by itself is not progress.


### Reports follow-up — 18 November 2026

Implemented for desktop acceptance: live Trends from all identified games' saved
analysis, selectable periods and weekly/monthly/user-sized game blocks. No
scheduled report creation is required. Preserved report comparisons remain a
separate tab. Added report removal and empty-group removal with confirmation,
clear group/report labels and counts; source games and analysis are retained.
Core and offscreen UI checks pass. Next check: Gerry's real collection, including
removing the unused Q4 2026 group and comparing periods with matching settings.

Reports presentation follow-up: added All categories to live trends and saved
comparisons, with four coloured/styled lines, a legend and per-period percentages.
Offscreen category-switching and existing trend calculation checks pass.

Study import fix: support SGF compressed point lists in triangle, square, circle,
cross and selected-point markup, including variation diagrams. A supplied
commented game reproduced the failure; its full Study tree now loads with 246
main-line positions matching replay. Eight Study-tree tests pass. Opening
failures now show a visible dialog instead of only logging to the terminal.
The supplied commentary file is not included in the repository or patch.

Study comment panel: larger 240-pixel default, draggable lower handle and
remembered height. Double-click the handle to reset. Height is constrained to
the available panel space so Study controls remain accessible.

Live trend usability follow-up: combined komi values automatically, retained
engine/depth/rules separation, replaced numbered sets with analysis labels and
contributing counts, added Each game with date or equal game-order spacing,
and trimmed empty timeline ends. Game blocks use contributing games only.
Preserved report contents and comparisons stay unchanged. Calculation and
offscreen UI checks pass; desktop acceptance pending.

### Item 4A — weekly reports, 20 November 2026

Implemented for desktop acceptance: a preview-and-confirm workflow replaces the
reports library with consecutive seven-day reports anchored to the first dated
My games entry. Empty weeks and the unfinished current period are explicit.
There is no per-report game limit. Source games and KataGo analyses are retained;
no new analysis runs. Replacement is atomic and stale previews are rejected.

The anchor persists; importing older games requires an explicit reset to change
boundaries. Live weekly trends share the anchor. Weekly report charts pool komi
values while retaining other analysis compatibility checks. Individual report
removal and custom reports remain available.

Next acceptance: preview Gerry's collection, confirm expected dates/counts,
replace the library, open/print a weekly report, and compare its boundaries with
Live Trends. The graph uses current analysis; reports are preserved snapshots.

Weekly trends follow-up: saved comparisons use report-period starts, live and
saved graphs have intermediate date ticks, empty weeks break connecting lines,
and unfinished periods have hollow markers and explicit labels. Game counts and
coverage remain visible below each graph. Calculation and offscreen rendering
checks pass; desktop acceptance pending.

Trend overview follow-up: added an optional **All** analysis selection to live
Trends and Saved comparisons, combining visit counts and engine settings while
retaining individual selections. Counts are weighted by assessed moves. No
reanalysis or report rewriting occurs. Label kept simply All at Gerry's request;
calculation and offscreen UI checks pass.

22 November 2026: descriptive exported report titles identify weekly date ranges
(and unfinished periods), or custom group/report names, providing useful
suggested PDF filenames. Reopening a report updates its HTML presentation without
changing preserved evidence. Browser print-dialog acceptance remains pending.

22 November 2026: added **Save PDF…** to each saved report. Native Qt PDF export
retains summary charts and selected board diagrams, suggests a descriptive
filename and writes transactionally. Browser export remains available for
optional detailed tables and individual game pages. Snapshot tests, standalone
Qt PDF rendering (including multiple pages), and QML loading checked; full
Bermuda desktop build remains to be checked on the user's installation.

22 November 2026 follow-up: manual KataGo setup detects Linux AppImages,
including extensionless packages, and offers explicit background preparation.
A private extracted copy avoids FUSE mounting in Flatpak; custom model/config
choices remain unchanged. Test setup and Save are still required. Guided setup
continues to verify and extract its pinned downloads. Custom preparation needs
an interactive Flatpak check on the tester's installation before packaging.

### Report card and trends — 5 December 2026

- Live Trends moved from the reports dialog to a resizable Report card split view, stacked on narrow windows.
- Summary bars combine all latest saved analysis settings for the selected games; Trends uses all My games with its own period controls.
- Reports keeps weekly/saved report creation and saved comparisons.
- Trend calculation tests and offscreen wide/narrow QML smoke checks passed with model stubs; full desktop acceptance remains on the development machine.

### Experimental move map — 5 December 2026

- Added distance-versus-loss quadrant view under Report card, using saved personal moves.
- Adjustable thresholds and dates, selectable dots and return from board investigation.
- Geometric distance is explicitly distinguished from strategic purpose; no conservative/optimistic classification is inferred.
- Evaluate usefulness with real games before expanding the experiment.

## Report Card enhancement — Lapses

Agreed 17 December 2026. Implemented 20 December 2026 for review.

The live card compares adjacent selections of equal size, with eligibility
counted separately inside each. All games and explicit imports have no
previous selection. The Chamber link restricts the list to current games
with lapses. Existing threshold preferences are retained. Live Trends uses
eligible games per interval and leaves gaps for missing evidence. Historical
snapshots and exports remain unchanged.

Checked with disposable Rust fixtures, live Trends JavaScript tests, Qt 6
lint and a release desktop build. See [Lapses](my-games-report-card.md#lapses).

Measure the frequency of games containing at least one exceptionally
costly personal move, independently of general playing quality.

- Use the configurable Chamber of Horrors threshold (initially 10 points).
- Show the number and percentage of eligible analysed games containing
  at least one qualifying personal move.
- Count each game only once for the percentage.
- Compare the current reporting period with the preceding equivalent period.
- Add a Trends measure and direct access to the relevant Chamber positions.
- Calculate from all eligible moves, independently of Chamber display
  limits, reviewed status and the one-per-game display option.
- Make the threshold and analysis coverage clear.
- Use existing saved analysis without additional engine work.

Lapses describes the observed outcome, not its psychological cause.
Keep this measure separate from the experimental Bermuda Quality Index.

## Outstanding presentation improvements

- Apply the Trends convention of suppressing zero-count exceptions to
  Move Map where applicable. Chamber coverage updated 20 December 2026.
- Prefer human-readable visit descriptions, for example:
  "1,029 visits (1,000 requested) · Japanese rules · Komi -5.5".
  Retain individual candidate visit counts in tooltips.
