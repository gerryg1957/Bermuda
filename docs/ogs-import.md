# Getting your games from OGS

Open **My games → Add games ▾ → From OGS…**. Enter your OGS username or
`https://online-go.com/player/…` profile URL, then choose **Find account**.
Check the returned name and player ID, and confirm **This is my account**.
This links your colour to Bermuda's existing **Me** identity.

Choose the completion-date range and press **Get games**. Dates are inclusive
and use UTC. The first range covers the last 90 days. This date is the date a
game finished, which can differ from its SGF date, especially for correspondence
games. OGS import does not change how My games displays the SGF date.

The first version supports public, completed, non-annulled, individual 19×19
games. No login, password or API token is needed. Unfinished/private games,
Rengo/team games and other board sizes are excluded. Downloads use the public
[OGS API](https://docs.online-go.com/), with one request at a time and a pause
between requests. Large imports can take several minutes.

The result lists how many games were added, already present, skipped or failed.
Newly processed games are highlighted in My games. Existing analyses are kept,
and importing does not start KataGo. Use **Analysis options…** when ready to
analyse the imported games, or **Done** to return to the library.

For later games, reopen **From OGS…**. The account and starting date are
remembered; the end date becomes today. Fetching again skips successfully
imported OGS game IDs and retries failures. A game previously imported from an
SGF is recognised by its moves, keeping the same Bermuda game and analysis.
The original downloaded SGF and remote game ID stay inside the personal
project's database; nothing is added to Downloads.

**Stop** keeps games already saved. An outstanding request may take up to
25 seconds to finish. You can fetch the same range again after stopping or a
network failure. If OGS asks for a long cooldown, wait and try again later.
Deleting a game from My games allows a later fetch to import it again.

Fetching is manual in this first version. Bermuda does not contact OGS at
startup or on a schedule. **From files…** remains available for downloaded SGFs
from OGS, PandaNet or other servers.

## Development checks

```sh
cargo test -p bermuda --lib
QT_QPA_PLATFORM=offscreen python3 tests/ogs-import-dialog.py
```

The dialog check requires PySide6 and uses a stand-in model without network
access. Core OGS tests use temporary projects and a local HTTP fixture. No
developer credentials, live-user SGFs or account settings are included.
