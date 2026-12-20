# Bermuda KataGo Integration

## Status

Design and implementation guide.

The initial interactive-analysis milestone is implemented. Current project
ordering is maintained in `bermuda-workplan.md`.

## Purpose

KataGo should provide AI analysis to Bermuda without becoming part of Bermuda's core database engine.

The primary use is analysis of personal games and positions, particularly to support discovery of recurring strengths and weaknesses across a personal corpus.

Secondary uses include interactive analysis of any position being viewed in Bermuda, including positions from professional games.

## Architectural boundary

Bermuda should run KataGo as a separate process and communicate with it through KataGo's supported analysis interface.

Conceptually:

    Bermuda
       |
       v
    KataGo adapter
       |
       v
    KataGo process
       |
       +-- configuration
       +-- neural-network model

KataGo should not be linked directly into the Bermuda executable.

This boundary provides several advantages:

- KataGo can be upgraded independently.
- Neural-network models can be changed independently.
- Bermuda remains insulated from KataGo's implementation language and build system.
- failures or termination of KataGo need not corrupt Bermuda;
- analysis can eventually be queued and performed asynchronously;
- advanced users can choose their own KataGo installation and model.

## Bermuda KataGo adapter

A reusable Rust component should own communication with KataGo.

The GUI should not parse KataGo output directly.

The adapter should eventually provide operations resembling:

- start engine;
- stop engine;
- report engine availability;
- analyse position;
- analyse game;
- cancel analysis;
- report progress;
- return structured analysis results.

Both command-line tools and `bermuda-qt` should be able to use the same adapter.

## Discovery and configuration

Bermuda should not assume one fixed KataGo installation path.

The application should eventually support:

1. automatic discovery where practical;
2. an explicitly configured KataGo executable;
3. an explicitly configured neural-network model;
4. an explicitly configured KataGo configuration file.

Bermuda packaging and KataGo packaging should remain separable.

If a distribution supplies KataGo, Bermuda should be able to use it. If not, the user should be able to point Bermuda at another installation.

The first implementation need not download KataGo automatically.

## Analysis modes

Bermuda will need at least two broad analysis modes.

### Interactive analysis

Used while looking at a particular position.

The priorities are:

- responsiveness;
- candidate moves;
- variations;
- score/win estimates;
- the ability to stop and move elsewhere quickly.

### Corpus analysis

Used to analyse many positions or complete personal games.

The priorities are:

- throughput;
- resumability;
- predictable analysis effort;
- persistent results;
- progress reporting;
- avoiding repeated work.

The adapter may use the same KataGo protocol for both, but Bermuda should treat the workflows differently.

## Analysis levels

Not every position needs expensive analysis.

A useful future strategy is staged analysis:

1. a relatively inexpensive pass over a complete personal game;
2. identification of potentially interesting moves;
3. deeper analysis of those moves;
4. still deeper analysis when explicitly requested by the user.

This can make analysis of hundreds or thousands of personal games practical.

The precise visit counts or time limits should be determined experimentally rather than embedded in this design document.

## Stored analysis

Analysis results should be stored rather than recalculated every time a game is opened.

Stored results need sufficient provenance to determine whether they are comparable.

Relevant provenance includes:

- KataGo version;
- model/network identity;
- rules;
- komi;
- board size;
- analysis parameters;
- visit count or equivalent effort;
- any Bermuda analysis-policy version.

An analysis result should be associated with a stable position/game identity.

## Reanalysis and invalidation

Installing a newer KataGo model must not silently reinterpret old numbers as though they came from the new model.

Bermuda should be able to distinguish:

- analysis available with the current configuration;
- analysis available from an older/different configuration;
- analysis not yet performed.

Old analysis need not automatically be deleted. It may be useful historically and reanalysis of a large corpus may be expensive.

## Remote engines and engine identity

Implemented. Every engine is asked for its version with KataGo's own
`query_version` action when it starts, and the reported KataGo version is
recorded with the analysis. An engine that does not answer still works, with no
version recorded.

A local engine's analysis is identified, as before, by the SHA-256 of the
engine, network and analysis configuration files.

A **remote engine** (`KataGoEngine::Remote`) is a program that runs KataGo
elsewhere and speaks its analysis protocol on standard input and output: an SSH
wrapper, or a forwarder to a cloud GPU. Bermuda starts it with
`analysis -override-config reportAnalysisWinratesAs=BLACK`, without `-model` or
`-config`, and identifies it by what it reports, as its files are elsewhere.

### The identity convention

A program that knows which engine it reaches may add an `identity` section to
KataGo's answer to `query_version`:

```json
{"id":"bermuda-identify","action":"query_version","version":"1.18.1","git_hash":"…",
 "identity":{
   "network":"kata1-b18c384nbt-s9996604416-d4316597426",
   "network_sha256":"…",
   "analysis_config_sha256":"…",
   "forwarder":"katago-remote 0.2.0",
   "server_revision":"0a9470bd25bc"}}
```

- `network` and `network_sha256` are required for the section to be used:
  the network's name and the SHA-256 of its file. Without them the section is
  ignored.
- `analysis_config_sha256` is recommended: the SHA-256 of the analysis
  configuration KataGo was started with.
- `forwarder` is optional: the forwarding program's name and version.
- Any other fields are kept as reported, for display.

A plain SSH wrapper passes KataGo's answer through unchanged, without the
section. Applications that do not know the section ignore it.

### What identifies remote analysis

For automatic reuse, Bermuda requires a nonblank KataGo version and both
`network_sha256` and `analysis_config_sha256` in an accepted identity section.
It compares these reported strings exactly after trimming. It trusts the
engine's claims and cannot inspect the remote files. The program path,
forwarder revision, network label and user-assigned name do not prove a match.
Fully identified runs retain their existing keys across forwarder moves.

A plain wrapper, an older engine returning an error for `query_version`, or
an engine omitting the configuration hash can still analyse. Each such run
gets a fresh random ID bound to the process that answered the query. A new
session cannot reuse its positions, including replies saved ahead of a gap,
or deepen its candidates. Review can still open old and new runs by ID.

For each queued game Bermuda checks the selected remote engine again. An
unstarted job with incomplete identity can start fresh if the name and known
details remain consistent. Bermuda records the actual session in the queue
before saving positions. If that job already has a saved run, clear the
queue and start again. Clearing the queue leaves saved analysis intact.
A fully identified queue requires a complete match throughout.

An engine is identified once per process. A forwarder that reconnects by itself
must not silently reach a different engine: it should fail the session instead,
so that Bermuda reports an error and the next analysis is identified afresh.

### One analysis at a time

Some remote engines serve one analysis session at a time. Bermuda runs at most
one analysis at a time: analysis controls are disabled while the active
controller is busy, the My Games batch runs under a modal dialog and releases
other engines first, and the modal KataGo setup dialog closes its own engine.
A future background-analysis feature should keep this.

## Metrics

Bermuda should retain KataGo's underlying numerical information where useful rather than storing only labels such as "mistake".

Important candidates include:

- score estimate;
- score change;
- win probability;
- candidate moves;
- visits;
- policy;
- principal variations.

For personal behavioural analysis, estimated score loss is expected to be the primary measure.

Move categories displayed to users should be derived by Bermuda from stored numerical results. This allows thresholds and terminology to change without rerunning KataGo.

### Candidate evidence

Bermuda decodes each move independently. A retained candidate needs a point
on the board or a pass, positive integer visits, a finite Black score and a
Black win probability in [0, 1]. One visit is enough. There is no score
cutoff or comparison with the root estimate. The first valid entry for a
vertex survives in source order.

When the request history can be replayed, Bermuda checks the move and its
alternating continuation with the same board rules used for preview, including
simple ko. This does not enforce ruleset-specific superko. A missing or
malformed line, a different starting move or an illegal suffix leaves the
candidate available as a single move.

Saved positions, pending replies, focused investigations and snapshot runs
are checked in memory. A focused record must match its stored turn and vertex
and have a corresponding position. Loading leaves the source rows unchanged.

Bermuda retains each valid nonnegative integer `moveInfos.order` in the
candidate's `order` field. It counts zero ranks before filtering so a broken
second zero cannot leave an apparently unique recommendation. A missing,
malformed, duplicated or rejected leader leaves the preference unavailable.
The saved `missing_preferences.unavailable` flag prevents fallback after
reopening, even if no rank survived. Local engines and remote forwarders
use the same rules. Replies without ranks still supply estimates and
investigable moves. See
[Review and candidate ordering](whole-game-analysis.md#candidate-ordering).

## Analysis queue

Corpus analysis should eventually be represented as work items in a persistent queue.

This permits:

- stopping Bermuda and resuming later;
- pausing analysis while the computer is busy;
- avoiding duplicate analysis;
- showing meaningful progress;
- prioritising a game the user is currently viewing.

A crash or forced shutdown should not require starting a large corpus analysis from the beginning.

## Resource management

KataGo can consume substantial CPU/GPU and memory resources.

Bermuda should eventually expose simple controls such as:

- analysis enabled/disabled;
- analysis effort;
- background analysis pause/resume;
- CPU/GPU configuration where appropriate.

Advanced KataGo configuration should remain possible without forcing ordinary users to understand every engine option.

The GUI must remain responsive while KataGo is analysing.

## Failure handling

The adapter should treat KataGo as an external service that can fail.

It should handle:

- executable not found;
- model not found;
- invalid configuration;
- startup failure;
- malformed/unexpected output;
- process termination;
- individual analysis failure;
- user cancellation.

Such failures should not damage the professional or personal databases.

Useful diagnostics should be logged.

Implemented: the engine's standard error is always read, so that a chatty
engine cannot block, and passed on to Bermuda's own standard error. Its latest
line is shown with the time waited while Bermuda waits for the engine to
start, and later only when the engine has said something new during an
unusually long wait (`EngineWait`), so an ordinary long search keeps its
progress display.

## Relationship with the personal corpus

The principal automated flow is:

    personal game
        |
        v
    positions/moves
        |
        v
    KataGo analysis
        |
        v
    interesting decisions
        |
        v
    Bermuda pattern comparison
        |
        +--> recurring personal occurrences
        |
        +--> professional corpus matches

KataGo is therefore a detector and evaluator, not the database itself.

## Relationship with professional games

Bermuda should not routinely analyse the complete professional corpus with KataGo.

The professional corpus is evidence of actual professional play and may contain hundreds of thousands of games. Wholesale AI analysis would be expensive and would blur the distinction between professional evidence and machine evaluation.

Interactive analysis of a selected professional position should, however, be available.

Any KataGo analysis of such a position must be visibly identifiable as AI analysis rather than professional evidence.

## User interface principles

AI information should assist game study without overwhelming the board.

A game-review view may provide:

- evaluation/score graph;
- key moves;
- estimated loss;
- candidate moves;
- variations;
- navigation between significant moments;
- links to similar personal occurrences;
- links to matching professional games.

The board remains the principal visual object.

The interface should make it clear whether a displayed recommendation comes from:

- KataGo;
- the player's own game history;
- professional-game statistics.

## Testing

The KataGo adapter should be testable without requiring every automated test to launch a real neural-network analysis.

Protocol parsing and process management should have deterministic tests using captured or synthetic protocol responses.

A smaller integration-test suite can exercise a real KataGo installation when one is available.

## Initial implementation milestone — implemented

The first useful milestone is intentionally small:

1. locate/configure KataGo;
2. start it from Rust;
3. send one known position for analysis;
4. parse a structured response;
5. display or print the leading candidate and evaluation;
6. terminate cleanly;
7. cover the adapter with tests.

This milestone is now implemented in the Rust adapter and Qt review
interface.

The interactive engine now runs off the GUI thread and reuses a process across
requests. Whole-game analysis builds on that worker with sequential requests
and per-position SQLite checkpoints. See `whole-game-analysis.md` for the first
implementation, explicit analysis assumptions, and acceptance checks.
