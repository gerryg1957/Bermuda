# Study and My Games

<a id="study-and-review-workspace"></a>
## Study workspace

Professional Games, My Games and Saved Studies open in Study. Saved Studies
holds work you’ve kept. The heading beside **Home** and **Back** stays on
Study while you review a game. Review shortcuts in the Library, reports,
Move Map and Chamber of Horrors open the analysis panel directly.

Choose **KataGo** in the left column. **Open saved analysis** opens the
preferred whole-game report. **Open saved position analysis** opens a saved
estimate for this turn. Each appears when matching results are available.
Neither needs a running engine.

**Analyse this position** and **Analyse whole game** let you check visits,
komi and rules before explicitly starting or resuming a search. **Analysis
settings** shows the position defaults. **Set up KataGo** opens engine setup.
Use **Back** to discard a temporary investigation and restore the recorded
position. **Study tools** leaves analysis at that position and keeps the
return route to your source.

Study tools occupy the left column. **Game / notes** includes personal-game
identification. The centre shows the game tree above the selected node’s SGF
comment. Use **Add comment** or **Edit comment** in Study. Review displays
the same text read-only. The board and move controls stay on the right.

Drag either column divider or the divider above the comment. Bermuda remembers
the proportions and limits them when space is tight. Scroll the tools pane
to reach controls at larger font sizes.

## Try a variation

1. Open a game and go to the position **before** the move you want to change.
2. Choose **Play variation**. **Playing variation** means the board accepts
   moves. The same button now says **Done**.
3. Click a legal point to play the next move. An existing continuation is
   followed; a different move creates a new variation and preserves the old one.
4. Keep clicking to play out the variation. Colours alternate normally and
   the tree follows the position being displayed. **Pass** also adds or follows
   a continuation.
5. Click another node in the game tree to return to the original line or
   another variation. While playing, you can continue from that node.
6. Choose **Done** to stop at the current position, or **Back** beside
   **Home** to return to where you started. Both keep the variation and edits.

**Back** still works after **Done**. Starting another variation sets a new
return point. Once you have returned, **Back** goes to the source workspace
when available, otherwise Home. Opening another document, undoing the creation
of the starting node or restructuring the tree clears the return point.
This includes deleting a branch, promoting a line or inserting an empty node.

**Save study** sits beside **Undo** and **Redo**. Use it to keep a game
before making any edits. Undo and Redo apply to Study edits. Study changes are saved to the Study Library;
they do not overwrite the original professional or personal database game.
Tree editing commands remain under **Game / notes → Edit → Tree**.

## Bring a Review experiment into Study

In [Review](whole-game-analysis.md#play-your-own-continuation-in-review),
click an empty point or choose **Pass** from any displayed trial step to try
replies without creating a study. **Undo** removes the last reply.
**Save variation to Study** adds the displayed part of the suggestion and
your subsequent moves as one undoable Study edit. Matching moves are reused,
and existing branches and comments are kept. The imported game or external
SGF stays unchanged. In Review, **Back** discards an unsaved trial.

After saving a move, engine line or manual variation, Study displays its last
position. Choose **Continue playing** to extend it. **Back** returns to the
original decision and keeps the saved line and any extra moves. If you select
a different position first, **Play variation** starts there instead.

## Remove a game from My Games

A single click still opens a My Games row for Study. Under the **Study** controls,
choose **Remove from My Games…**. The confirmation names the game being removed.
Cancel leaves the collection unchanged; confirming returns to the refreshed list.

You can also return to the My Games list and use **Remove selected game…**.
That selection is retained separately from the board. Filtering or reloading
clears it so removal cannot act on an old, hidden selection. No double-click is
required. The Database menu provides the same removal action.

Removal affects the selected My Games occurrence. Separately saved SGFs and
saved studies are retained. An open Study copy is also retained for review.
Professional database games are not targets of this action.

## Startup and KataGo

When an existing database opens quickly, the startup screen remains for about
1.8 seconds. **Continue** can dismiss it earlier once the database is ready.
Slow loading is not cut short, and first-time database setup still waits for
your choice.

KataGo results belong to the position being analysed. Loading, navigating or
editing a position clears the previous results and cancels obsolete work.
Returning to a previously analysed position requires a new analysis; persistent
analysis storage is a separate future feature.

## Inserted SGF nodes

### Opening a game for study (15 November 2026)

Library games now initialise the replay tree alongside the displayed SGF tree.
Previously the tree could be visible without a current-move highlight, and
selecting a node failed with "the Study document has no SGF game tree" until
another operation rebuilt it. Navigation must not require adding a game to
My Games or saving a study first.

Regression tests cover library-game navigation and direct external SGF loading,
including switching variations, highlighting the selected move, and leaving
the external file unchanged. Rust/Qt execution and desktop acceptance remain
to be checked on the development machine.

Insert node creates a selectable empty node. Select it and use Add/Edit comment
in the SGF comment panel to annotate that exact node; neighbouring comments stay
on their own nodes. Choose **Play variation** and optionally
Next: Black or Next: White. The choice applies to the next move or pass, then
returns to automatic alternation. A new continuation branches immediately after
the selected node and preserves the previous continuation. Undo/Redo and Study
saving apply to these edits as usual.
