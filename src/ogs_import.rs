//! Public, completed OGS games into the personal library. No login or engine use.
use crate::{
    importer::ImportOutcome, indexer::POSITION_INDEX_VERSION, player_directory::PlayerSide,
    project::Project,
};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{Url, blocking::Client, header::RETRY_AFTER};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::Read,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const API: &str = "https://online-go.com/api/v1/";
const GAME_URL: &str = "https://online-go.com/game/";
const SOURCE: &str = "OGS";
const MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: i64,
    pub username: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub account: Account,
    pub since: String,
}

#[derive(Default, Debug, Serialize)]
pub struct Summary {
    pub added: usize,
    pub existing: usize,
    pub skipped: usize,
    pub checked: usize,
    pub cancelled: bool,
    pub finished: bool,
    pub game_ids: Vec<i64>,
    pub errors: Vec<String>,
}

fn occurrence(db: &Connection, locator: &str) -> Result<Option<(i64, Vec<u8>)>> {
    Ok(db
        .query_row(
            "SELECT g.id, g.canonical_hash FROM games g
         JOIN game_sources s ON s.game_id=g.id JOIN sources src ON src.id=s.source_id
         WHERE src.name=?1 AND src.version='1' AND s.original_path=?2",
            params![SOURCE, locator],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn state(project: &Project) -> Result<Connection> {
    let db = crate::database::open(&project.database_root())?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS ogs_account (
        id INTEGER PRIMARY KEY CHECK(id=1), player_id INTEGER NOT NULL,
        username TEXT NOT NULL, since_date TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS ogs_imported_games (
        account_id INTEGER NOT NULL, remote_id INTEGER NOT NULL,
        game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        ended TEXT NOT NULL, sgf BLOB NOT NULL,
        PRIMARY KEY(account_id,remote_id));",
    )?;
    Ok(db)
}

/// A locator is shared by all accounts that fetched this OGS game.
pub(crate) fn removal_locator(
    tx: &rusqlite::Transaction<'_>,
    id: i64,
    paired: Option<i64>,
) -> Result<Option<String>> {
    Ok(tx
        .query_row(
            "SELECT s.original_path FROM game_sources s JOIN sources src ON src.id=s.source_id
         WHERE s.id IN (?1,?2) AND src.name=?3 AND src.version='1'",
            params![id, paired, SOURCE],
            |r| r.get(0),
        )
        .optional()?)
}

/// Archive before retiring receipts. Only last-source removal covers the whole game.
pub(crate) fn retire_downloads(
    tx: &rusqlite::Transaction<'_>,
    game_id: i64,
    locator: Option<&str>,
) -> Result<()> {
    let filter = "game_id=?1 AND (?2 IS NULL OR ?3 || remote_id = ?2)";
    let args = params![game_id, locator, GAME_URL];
    if !tx
        .prepare("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='ogs_imported_games'")?
        .exists([])?
        || !tx
            .prepare(&format!("SELECT 1 FROM ogs_imported_games WHERE {filter}"))?
            .exists(args)?
    {
        return Ok(());
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS retained_ogs_downloads (
         account_id INTEGER NOT NULL, remote_id INTEGER NOT NULL,
         ended TEXT NOT NULL, sgf BLOB NOT NULL,
         PRIMARY KEY(account_id,remote_id,ended,sgf)) WITHOUT ROWID;",
    )?;
    tx.execute(
        &format!(
            "INSERT INTO retained_ogs_downloads(account_id,remote_id,ended,sgf)
         SELECT account_id,remote_id,ended,sgf FROM ogs_imported_games WHERE {filter}
         ON CONFLICT(account_id,remote_id,ended,sgf) DO NOTHING"
        ),
        args,
    )?;
    // Whole-game removal already cascades to its receipts.
    if locator.is_some() {
        tx.execute(
            &format!("DELETE FROM ogs_imported_games WHERE {filter}"),
            args,
        )?;
    }
    Ok(())
}

pub fn load_settings(project: &Project) -> Result<Option<Settings>> {
    Ok(state(project)?
        .query_row(
            "SELECT player_id,username,since_date FROM ogs_account WHERE id=1",
            [],
            |r| {
                Ok(Settings {
                    account: Account {
                        id: r.get(0)?,
                        username: r.get(1)?,
                    },
                    since: r.get(2)?,
                })
            },
        )
        .optional()?)
}

fn save_settings(db: &Connection, account: &Account, since: &str) -> Result<()> {
    db.execute("INSERT INTO ogs_account VALUES(1,?1,?2,?3)
        ON CONFLICT(id) DO UPDATE SET player_id=excluded.player_id,username=excluded.username,since_date=excluded.since_date",
        params![account.id, account.username, since])?;
    Ok(())
}

/// Dates are UTC completion dates, not the SGF's date of play/start.
pub fn validate_range(since: &str, until: &str) -> Result<()> {
    ensure!(
        valid_date(since) && valid_date(until),
        "Use real dates in YYYY-MM-DD format"
    );
    ensure!(
        since <= until,
        "The start date must be on or before the end date"
    );
    Ok(())
}

fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let year: u32 = s[..4].parse().unwrap();
    let month: usize = s[5..7].parse().unwrap();
    let day: u32 = s[8..].parse().unwrap();
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    year >= 1900
        && (1..=12).contains(&month)
        && day >= 1
        && day
            <= [
                31,
                if leap { 29 } else { 28 },
                31,
                30,
                31,
                30,
                31,
                31,
                30,
                31,
                30,
                31,
            ][month - 1]
}

#[derive(Debug, Deserialize)]
pub struct RemoteGame {
    pub id: i64,
    pub black: i64,
    pub white: i64,
    pub width: u32,
    pub height: u32,
    pub ended: Option<String>,
    pub annulled: bool,
    pub rengo: bool,
}

#[derive(Deserialize)]
pub struct GamePage {
    pub results: Vec<RemoteGame>,
    pub next: Option<String>,
}

/// A small boundary permits deterministic testing without hitting OGS.
pub trait GameSource {
    fn page(
        &mut self,
        account: i64,
        page: usize,
        since: &str,
        until: &str,
        stop: &AtomicBool,
    ) -> Result<GamePage>;
    fn sgf(&mut self, game: i64, stop: &AtomicBool) -> Result<Vec<u8>>;
}

pub struct OgsClient {
    client: Client,
    next_request: Instant,
}

impl OgsClient {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .user_agent(concat!(
                    "Bermuda/",
                    env!("CARGO_PKG_VERSION"),
                    " (public game import; github.com/gerryg1957/Bermuda)"
                ))
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(25))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            next_request: Instant::now(),
        })
    }

    fn get(&mut self, url: Url, stop: &AtomicBool) -> Result<Vec<u8>> {
        // One request at a time, at most one per second; respect server backoff.
        // Do not follow redirects or send credentials/cookies.
        for attempt in 0..4 {
            wait_until(self.next_request, stop)?;
            let response = self.client.get(url.clone()).send();
            self.next_request = Instant::now() + Duration::from_secs(1);
            let response =
                response.context("Could not reach OGS. Check your connection and try again")?;
            let code = response.status();
            if code.as_u16() == 429 || code.is_server_error() {
                let seconds = match response.headers().get(RETRY_AFTER) {
                    Some(value) => value
                        .to_str()
                        .ok()
                        .and_then(|s| s.parse::<u64>().ok())
                        .context("OGS requested a later retry. Please try again later")?,
                    None => 10 * (1u64 << attempt),
                };
                // Long cooldowns are reported instead of holding the UI indefinitely.
                ensure!(
                    attempt < 3 && seconds <= 120,
                    "OGS is busy or limiting downloads. Please try again later (HTTP {code})"
                );
                self.next_request = Instant::now() + Duration::from_secs(seconds.max(1));
                continue;
            }
            ensure!(
                code.is_success(),
                "OGS returned HTTP {code}. This game or account may not be publicly available"
            );
            let mut bytes = Vec::new();
            response.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() as u64 <= MAX_BYTES, "OGS response is too large");
            ensure!(!stop.load(Ordering::Relaxed), "Stopped");
            return Ok(bytes);
        }
        unreachable!()
    }

    pub fn resolve(&mut self, input: &str, stop: &AtomicBool) -> Result<Account> {
        let input = input.trim();
        ensure!(!input.is_empty(), "Enter your OGS username or profile URL");
        let account = if input.contains("://") {
            let profile = Url::parse(input).context("Invalid OGS profile URL")?;
            ensure!(
                profile.scheme() == "https"
                    && matches!(
                        profile.host_str(),
                        Some("online-go.com" | "www.online-go.com")
                    )
                    && profile.username().is_empty()
                    && profile.password().is_none()
                    && profile.port().is_none(),
                "Use an https://online-go.com/player/… profile URL"
            );
            let parts: Vec<_> = profile.path().trim_matches('/').split('/').collect();
            ensure!(
                parts.len() >= 2 && parts[0] == "player",
                "Use an OGS player profile URL"
            );
            let id: i64 = parts[1]
                .parse()
                .context("The profile URL must contain a numeric player ID")?;
            ensure!(id > 0, "Invalid OGS player ID");
            serde_json::from_slice::<Account>(
                &self.get(Url::parse(&format!("{API}players/{id}/"))?, stop)?,
            )?
        } else {
            let mut url = Url::parse(&format!("{API}players/"))?;
            url.query_pairs_mut()
                .append_pair("username", input)
                .append_pair("page_size", "10");
            #[derive(Deserialize)]
            struct Players {
                results: Vec<Account>,
            }
            let result: Players = serde_json::from_slice(&self.get(url, stop)?)?;
            let mut matches = result
                .results
                .into_iter()
                .filter(|a| a.username.eq_ignore_ascii_case(input));
            let account = matches
                .next()
                .context("No public OGS account found with that exact username")?;
            ensure!(
                matches.next().is_none(),
                "More than one account matched; use your OGS profile URL"
            );
            account
        };
        ensure!(
            account.id > 0 && !account.username.trim().is_empty(),
            "OGS returned an invalid account"
        );
        Ok(account)
    }
}

fn wait_until(deadline: Instant, stop: &AtomicBool) -> Result<()> {
    while Instant::now() < deadline {
        ensure!(!stop.load(Ordering::Relaxed), "Stopped");
        std::thread::sleep(
            deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(100)),
        );
    }
    ensure!(!stop.load(Ordering::Relaxed), "Stopped");
    Ok(())
}

impl GameSource for OgsClient {
    fn page(
        &mut self,
        account: i64,
        page: usize,
        since: &str,
        until: &str,
        stop: &AtomicBool,
    ) -> Result<GamePage> {
        let mut url = Url::parse(&format!("{API}players/{account}/games/"))?;
        url.query_pairs_mut().extend_pairs([
            ("page_size", "100"),
            ("source", "play"),
            ("ended__isnull", "false"),
            ("ordering", "-ended"),
            ("width", "19"),
            ("height", "19"),
            ("annulled", "false"),
            ("ended__gte", &format!("{since}T00:00:00Z")),
            ("ended__lte", &format!("{until}T23:59:59.999999Z")),
            ("page", &page.to_string()),
        ]);
        Ok(serde_json::from_slice(&self.get(url, stop)?)
            .context("OGS returned an unreadable game list")?)
    }
    fn sgf(&mut self, game: i64, stop: &AtomicBool) -> Result<Vec<u8>> {
        self.get(
            Url::parse(&format!("{API}games/{game}/sgf?without-comments=1"))?,
            stop,
        )
    }
}

/// Import only a user's own public, finished individual 19x19 games.
/// A repeated run rechecks the selected date range, never advancing a watermark
/// past failures or assuming IDs represent completion order.
pub fn fetch(
    project: &Project,
    account: &Account,
    since: &str,
    until: &str,
    source: &mut impl GameSource,
    stop: &AtomicBool,
    mut progress: impl FnMut(String),
) -> Result<Summary> {
    validate_range(since, until)?;
    ensure!(
        account.id > 0 && !account.username.is_empty(),
        "Find your OGS account first"
    );
    let mut db = state(project)?;
    save_settings(&db, account, since)?;
    let mut summary = Summary::default();
    let mut seen = HashSet::new();
    for page_number in 1..=10000 {
        if stop.load(Ordering::Relaxed) {
            summary.cancelled = true;
            break;
        }
        progress(format!(
            "Checking OGS history… {} games checked · {} added",
            summary.checked, summary.added
        ));
        let page = match source.page(account.id, page_number, since, until, stop) {
            Ok(page) => page,
            Err(error) => {
                if !stop.load(Ordering::Relaxed) {
                    summary.errors.push(format!("Game list: {error:#}"));
                }
                break;
            }
        };
        let mut new_ids = 0;
        for game in page.results {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if !seen.insert(game.id) {
                continue;
            }
            new_ids += 1;
            summary.checked += 1;
            let ended = game.ended.as_deref().unwrap_or("");
            let date = ended.get(..10).unwrap_or("");
            let own_black = game.black == account.id;
            let own_white = game.white == account.id;
            if game.id <= 0
                || game.width != 19
                || game.height != 19
                || game.annulled
                || game.rengo
                || own_black == own_white
                || !valid_date(date)
                || date < since
                || date > until
            {
                summary.skipped += 1;
                continue;
            }
            let locator = format!("{GAME_URL}{}", game.id);
            let receipt: Option<i64> = db
                .query_row(
                    "SELECT game_id FROM ogs_imported_games WHERE account_id=?1 AND remote_id=?2",
                    params![account.id, game.id],
                    |r| r.get(0),
                )
                .optional()?;
            if receipt.is_some() && occurrence(&db, &locator)?.map(|(id, _)| id) == receipt {
                summary.existing += 1;
                continue;
            }
            progress(format!(
                "Getting game {}… {} added · {} already present",
                game.id, summary.added, summary.existing
            ));
            let result = (|| -> Result<()> {
                let bytes = source.sgf(game.id, stop)?;
                ensure!(!stop.load(Ordering::Relaxed), "Stopped");
                let collection = crate::parse_collection(&bytes)?;
                ensure!(collection.trees.len() == 1, "Expected a single game SGF");
                let record = crate::importer::extract_catalogue_game(&collection)?;
                ensure!(!record.moves.is_empty(), "This SGF has no moves");
                // If a previously fetched record changes, do not silently attach
                // its new metadata or history to an old canonical game.
                let hash = crate::canonical_hash(&record)?;
                if let Some((_, old)) = occurrence(&db, &locator)? {
                    ensure!(
                        old == hash,
                        "OGS source conflict: move history or initial position changed. The saved game was kept."
                    );
                }
                let side = if own_black {
                    PlayerSide::Black
                } else {
                    PlayerSide::White
                };
                // Older partial removals left receipts behind. Retire only on a
                // requested retry, before ingestion can make one look live again
                // if indexing or receipt publication is interrupted.
                if let Some(id) = receipt {
                    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                    if occurrence(&tx, &locator)?.map(|(game, _)| game) != Some(id) {
                        retire_downloads(&tx, id, Some(&locator))?;
                    }
                    tx.commit()?;
                }
                let outcome = project.importer()?.import_record_with_identity(
                    SOURCE,
                    "1",
                    &locator,
                    &record,
                    Some((side, false)),
                )?;
                let id = match outcome {
                    ImportOutcome::Imported { game_id, .. } => {
                        summary.added += 1;
                        game_id
                    }
                    ImportOutcome::AddedSource { game_id }
                    | ImportOutcome::AlreadyImported { game_id } => {
                        summary.existing += 1;
                        game_id
                    }
                    ImportOutcome::SkippedBoardSize { board_size } => {
                        bail!("Unsupported {board_size}x{board_size} SGF")
                    }
                };
                if !summary.game_ids.contains(&id) {
                    summary.game_ids.push(id);
                }
                project
                    .position_indexer()?
                    .index_game_by_id(id, POSITION_INDEX_VERSION)
                    .context("Game saved but search indexing failed; Get games again to retry")?;
                // Mark success only after both ingestion and indexing; retain the
                // source SGF within the personal project, not in Downloads.
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                ensure!(
                    occurrence(&tx, &locator)? == Some((id, hash.to_vec())),
                    "Game changed during import. Get games again to retry"
                );
                tx.execute("INSERT INTO ogs_imported_games(account_id,remote_id,game_id,ended,sgf) VALUES(?1,?2,?3,?4,?5)",
                    params![account.id,game.id,id,ended,bytes])?;
                tx.commit()?;
                Ok(())
            })();
            if let Err(error) = result {
                if !stop.load(Ordering::Relaxed) {
                    summary.errors.push(format!("Game {}: {error:#}", game.id));
                }
            }
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if page.next.is_none() {
            summary.finished = true;
            break;
        }
        if new_ids == 0 {
            summary
                .errors
                .push("OGS repeated an empty or already checked page. Try again later.".into());
            break;
        }
        if page_number == 10000 {
            summary
                .errors
                .push("History is too large for one import; use a smaller date range.".into());
        }
        // Construct the next page ourselves. Never follow arbitrary next URLs.
    }
    summary.cancelled = stop.load(Ordering::Relaxed);
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_analysis::{AnalysisStore, GameAnalysis, Provenance};
    use std::collections::HashMap;
    const SGF: &[u8]=b"(;FF[4]SZ[19]PB[old-name]PW[opponent]BR[8k]WR[7k]DT[2025-01-01]KM[6.5]RU[Japanese]RE[W+2.5];B[dd];W[pp])";
    fn account() -> Account {
        Account {
            id: 123,
            username: "current-name".into(),
        }
    }
    fn game(id: i64) -> RemoteGame {
        RemoteGame {
            id,
            black: 123,
            white: 456,
            width: 19,
            height: 19,
            ended: Some("2026-12-07T18:07:43Z".into()),
            annulled: false,
            rengo: false,
        }
    }
    #[derive(Default)]
    struct Fake {
        pages: Vec<Vec<RemoteGame>>,
        sgfs: HashMap<i64, Vec<u8>>,
        downloaded: Vec<i64>,
        fail_page: Option<usize>,
        cancel_after: Option<i64>,
    }
    impl GameSource for Fake {
        fn page(
            &mut self,
            _: i64,
            page: usize,
            _: &str,
            _: &str,
            _: &AtomicBool,
        ) -> Result<GamePage> {
            ensure!(self.fail_page != Some(page), "temporary list failure");
            Ok(GamePage {
                results: std::mem::take(&mut self.pages[page - 1]),
                next: if page < self.pages.len() {
                    Some("https://untrusted.invalid/not-followed".into())
                } else {
                    None
                },
            })
        }
        fn sgf(&mut self, id: i64, stop: &AtomicBool) -> Result<Vec<u8>> {
            self.downloaded.push(id);
            if self.cancel_after == Some(id) {
                stop.store(true, Ordering::Relaxed);
            }
            self.sgfs
                .get(&id)
                .cloned()
                .context("temporary download failure")
        }
    }
    fn fake(ids: &[i64]) -> Fake {
        Fake {
            pages: vec![ids.iter().map(|id| game(*id)).collect()],
            sgfs: ids.iter().map(|id| (*id, SGF.to_vec())).collect(),
            ..Default::default()
        }
    }
    fn project(t: &tempfile::TempDir) -> Project {
        crate::project_manager::ProjectManager::new()
            .create("Personal", t.path().join("project"))
            .unwrap()
    }
    fn run(p: &Project, f: &mut Fake) -> Result<Summary> {
        fetch(
            p,
            &account(),
            "2026-12-01",
            "2026-12-11",
            f,
            &AtomicBool::new(false),
            |_| {},
        )
    }

    #[test]
    fn rejected_setup_is_retried_while_valid_downloads_are_receipted() -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        let mut batch = fake(&[11, 12]);
        batch.sgfs.insert(11, b"(;B[aa];AB[dd];W[bb])".to_vec());
        let summary = run(&p, &mut batch)?;
        assert_eq!((summary.added, summary.errors.len()), (1, 1));
        assert!(summary.errors[0].contains("after move 1"));
        assert!(summary.errors[0].contains("Study"));
        let db = crate::database::open(&p.database_root())?;
        let receipts: i64 = db.query_row("SELECT COUNT(*) FROM ogs_imported_games", [], |r| r.get(0))?;
        assert_eq!(receipts, 1);
        let mut retry = fake(&[11, 12]);
        assert!(run(&p, &mut retry)?.errors.is_empty());
        assert_eq!(retry.downloaded, [11]);
        Ok(())
    }

    #[test]
    fn conflicting_downloads_do_not_create_success_receipts() -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        let record = crate::extract_main_variation(&crate::parse_collection(SGF)?)?;
        // Simulate interrupted imports before receipt publication.
        for id in [11, 12] {
            p.importer()?
                .import_record(SOURCE, "1", &format!("{GAME_URL}{id}"), &record)?;
        }
        let mut changed = fake(&[11, 12, 13]);
        let original = std::str::from_utf8(SGF)?;
        changed
            .sgfs
            .insert(11, original.replace("W[pp]", "W[qq]").into_bytes());
        changed
            .sgfs
            .insert(12, original.replace("W+2.5", "B+R").into_bytes());
        let summary = run(&p, &mut changed)?;
        assert_eq!((summary.existing, summary.errors.len()), (1, 2));
        assert!(summary.errors[0].contains("move history"));
        assert!(summary.errors[1].contains("different metadata"));
        let mut retry = fake(&[11, 12, 13]);
        assert!(run(&p, &mut retry)?.errors.is_empty());
        assert_eq!(retry.downloaded, [11, 12]);
        Ok(())
    }

    #[test]
    fn partial_removal_retires_only_the_selected_ogs_game_and_rolls_back_on_failure() -> Result<()>
    {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        let first = run(&p, &mut fake(&[11, 12]))?;
        assert_eq!((first.added, first.existing), (1, 1));
        let db = state(&p)?;
        let id: i64 = db.query_row(
            "SELECT id FROM game_sources WHERE original_path='https://online-go.com/game/11'",
            [],
            |r| r.get(0),
        )?;
        let query = crate::game_list::GameListQuery::default();
        let entries = p.catalogue()?.list_occurrences(&query)?;
        let entry = entries.iter().find(|e| e.game_source_id == id).unwrap();
        // Both players can have receipts for the same source occurrence.
        db.execute(
            "INSERT INTO ogs_imported_games SELECT 456,remote_id,game_id,ended,sgf
             FROM ogs_imported_games WHERE remote_id=11",
            [],
        )?;
        let remove = || {
            p.game_store()?
                .remove_personal_entry(id, entry.removal_key.clone())
        };
        db.execute_batch(
            "CREATE TRIGGER interrupt BEFORE DELETE ON ogs_imported_games
             BEGIN SELECT RAISE(ABORT,'interrupted'); END;",
        )?;
        assert!(remove().is_err());
        assert_eq!(p.catalogue()?.list_occurrences(&query)?.len(), 2);
        let mut repeat = fake(&[11, 12]);
        assert_eq!(run(&p, &mut repeat)?.existing, 2);
        assert!(repeat.downloaded.is_empty());

        db.execute_batch("DROP TRIGGER interrupt")?;
        remove()?;
        assert!(
            !db.prepare("SELECT 1 FROM ogs_imported_games WHERE remote_id=11")?
                .exists([])?
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM retained_ogs_downloads WHERE remote_id=11",
                [],
                |r| r.get::<_, i64>(0),
            )?,
            2
        );
        assert_eq!(p.catalogue()?.list_occurrences(&query)?.len(), 1);
        let archived: Vec<u8> = db.query_row(
            "SELECT sgf FROM retained_ogs_downloads WHERE remote_id=11",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(archived, SGF);
        let mut retry = fake(&[11, 12]);
        assert_eq!(run(&p, &mut retry)?.game_ids, first.game_ids);
        assert_eq!(retry.downloaded, [11]);
        assert_eq!(p.catalogue()?.list_occurrences(&query)?.len(), 2);
        let mut repeat = fake(&[11, 12]);
        assert_eq!(run(&p, &mut repeat)?.existing, 2);
        assert!(repeat.downloaded.is_empty());
        Ok(())
    }

    #[test]
    fn legacy_receipt_survives_cancel_and_cannot_mask_interrupted_reimport() -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        run(&p, &mut fake(&[11, 12]))?;
        let db = state(&p)?;
        // Reproduce the pre-fix partial removal, leaving the receipt in place.
        db.execute(
            "DELETE FROM game_sources WHERE original_path=?1",
            [format!("{GAME_URL}11")],
        )?;
        let receipt = || {
            db.query_row(
                "SELECT sgf FROM ogs_imported_games WHERE remote_id=11",
                [],
                |r| r.get::<_, Vec<u8>>(0),
            )
            .optional()
        };
        let mut cancelled = fake(&[11]);
        cancelled.cancel_after = Some(11);
        assert!(run(&p, &mut cancelled)?.cancelled);
        assert_eq!(receipt()?.unwrap(), SGF);

        db.execute_batch(
            "CREATE TRIGGER interrupt BEFORE INSERT ON ogs_imported_games
             BEGIN SELECT RAISE(ABORT,'interrupted'); END;",
        )?;
        assert_eq!(run(&p, &mut fake(&[11]))?.errors.len(), 1);
        assert!(receipt()?.is_none());
        db.execute_batch("DROP TRIGGER interrupt")?;
        let mut retry = fake(&[11]);
        let revised = [SGF, b"\n"].concat();
        retry.sgfs.insert(11, revised.clone());
        assert!(run(&p, &mut retry)?.errors.is_empty());
        assert_eq!(retry.downloaded, [11]);
        assert_eq!(receipt()?.unwrap(), revised);
        let archived: Vec<u8> = db.query_row(
            "SELECT sgf FROM retained_ogs_downloads WHERE remote_id=11",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(archived, SGF);
        assert_eq!(
            p.catalogue()?.list_occurrences(&Default::default())?.len(),
            2
        );
        Ok(())
    }

    #[test]
    fn manual_duplicate_keeps_id_me_and_saved_analysis_then_repeat_avoids_download() -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        let record = crate::extract_main_variation(&crate::parse_collection(SGF)?)?;
        let id = crate::study_identity::add(&p, &record, Some(PlayerSide::Black), false)?;
        let me = p.player_directory()?.personal_player_id()?.unwrap();
        let positions = p.game_store()?.positions(id)?;
        let position =
            crate::katago::analysis_position_from_states(&positions, record.moves.len())?;
        let analysis = t.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&analysis)?;
        let saved = store.restore(GameAnalysis {
            run_id: "saved-before-ogs".into(),
            title: "Existing review".into(),
            provenance: Provenance::default(),
            request: crate::AnalysisRequest {
                id: "old".into(),
                board_size: 19,
                rules: "japanese".into(),
                komi: 6.5,
                initial_stones: position.initial_stones.clone(),
                initial_player: position.initial_player,
                moves: position.moves.clone(),
                max_visits: 1000,
            },
            results: vec![],
            refinements: vec![],
            focus_turn: None,
        })?;
        // Save an actual engine result, so catalogue coverage must still find it.
        let result = crate::AnalysisResult {
            missing_preferences: Default::default(), id: "old".into(),
            turn_number: 0,
            current_player: crate::Colour::Black,
            visits: 1000,
            score_lead: 2.5,
            win_rate: 0.6,
            candidates: vec![],
            is_during_search: false,
            warnings: vec![],
        };
        store.save_position(&saved, &result)?;
        let before = AnalysisStore::coverage(&analysis, &[position.clone()])?[0]
            .clone()
            .unwrap();
        let first = run(&p, &mut fake(&[11]))?;
        assert_eq!((first.added, first.existing), (0, 1));
        assert_eq!(first.game_ids, vec![id]);
        assert!(first.errors.is_empty());
        assert_eq!(p.player_directory()?.personal_player_id()?, Some(me));
        let db = state(&p)?;
        let linked: i64 = db.query_row(
            "SELECT COUNT(*) FROM game_metadata WHERE black_player_id=?1",
            [me],
            |r| r.get(0),
        )?;
        assert_eq!(
            linked, 2,
            "manual and OGS occurrences both identify the same Me"
        );
        let after = AnalysisStore::coverage(&analysis, &[position.clone()])?[0]
            .clone()
            .unwrap();
        assert_eq!(before.run_id, after.run_id);
        assert_eq!(before.completed, after.completed);
        assert_eq!(store.load(&saved.run_id)?.results, vec![result]);
        assert_eq!(
            crate::katago::analysis_position_from_states(
                &p.game_store()?.positions(id)?,
                record.moves.len()
            )?,
            position
        );
        let mut second = fake(&[11]);
        let repeated = run(&p, &mut second)?;
        assert_eq!((repeated.added, repeated.existing), (0, 1));
        assert!(second.downloaded.is_empty());
        let settings = load_settings(&p)?.unwrap();
        assert_eq!(settings.account, account());
        assert_eq!(settings.since, "2026-12-01");
        // A deliberately removed game can be imported again; history cannot block deletion.
        let query = crate::game_list::GameListQuery::default();
        let entries = p.catalogue()?.list_occurrences(&query)?;
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert!(entry.paired);
        let (evidence, total, identified) = crate::personal_report::saved_evidence(&p, &analysis, &[], 0)?;
        assert_eq!((evidence.len(), total, identified), (1, 1, 1));

        // A changed pair must not turn confirmation into a different deletion.
        db.execute("UPDATE game_metadata SET result='B+R' WHERE game_source_id=?1", [entry.game_source_id])?;
        assert!(p.game_store()?.remove_personal_entry(entry.game_source_id, entry.removal_key.clone()).is_err());
        assert_eq!(p.catalogue()?.list_occurrences(&query)?.len(), 2);
        db.execute("UPDATE game_metadata SET result='W+2.5' WHERE game_source_id=?1", [entry.game_source_id])?;
        p.game_store()?.remove_personal_entry(entry.game_source_id, entry.removal_key.clone())?;
        assert!(p.catalogue()?.list_occurrences(&query)?.is_empty());
        let original: Vec<u8> = db.query_row(
            "SELECT sgf FROM retained_ogs_downloads WHERE remote_id=11", [], |r| r.get(0))?;
        assert_eq!(original, SGF);
        assert_eq!(run(&p, &mut fake(&[11]))?.added, 1);
        let file = t.path().join("manual.sgf");
        std::fs::write(&file, SGF)?;
        let summary = crate::personal_import::import_files(
            &p, &[file.clone()], &AtomicBool::new(false), |_| {},
        )?;
        assert_eq!(summary.existing, 1);
        assert_eq!(std::fs::read(file)?, SGF);
        let entries = p.catalogue()?.list_occurrences(&query)?;
        assert_eq!(entries.len(), 1);
        assert!(entries[0].paired);
        assert_eq!(store.load(&saved.run_id)?.results.len(), 1);

        // A conflicting source remains independently removable.
        let local = entries[0].game_source_id;
        db.execute("UPDATE game_metadata SET played_date=NULL WHERE game_source_id=?1", [local])?;
        let separate = p.catalogue()?.list_occurrences(&query)?;
        assert_eq!(separate.len(), 2);
        let remote = separate.iter().find(|e| e.game_source_id != local).unwrap();
        p.game_store()?
            .remove_personal_entry(remote.game_source_id, remote.removal_key.clone())?;
        let remaining = p.catalogue()?.list_occurrences(&query)?;
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].game_source_id, local);
        let mut retry = fake(&[11]);
        assert!(run(&p, &mut retry)?.errors.is_empty());
        assert_eq!(retry.downloaded, [11]);
        assert_eq!(store.load(&saved.run_id)?.results.len(), 1);
        let separate = p.catalogue()?.list_occurrences(&query)?;
        assert_eq!(separate.len(), 2);
        let single = separate.iter().find(|e| e.game_source_id == local).unwrap();
        assert!(!single.paired);
        p.game_store()?.remove_personal_entry(local, single.removal_key.clone())?;
        let remaining = p.catalogue()?.list_occurrences(&query)?;
        assert_eq!(remaining.len(), 1);
        assert_ne!(remaining[0].game_source_id, local);
        let mut repeat = fake(&[11]);
        assert_eq!(run(&p, &mut repeat)?.existing, 1);
        assert!(repeat.downloaded.is_empty());
        assert_eq!(std::fs::read(t.path().join("manual.sgf"))?, SGF);
        Ok(())
    }

    #[test]
    fn completed_date_filters_before_download_and_uses_remote_side_not_username() -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        let mut f = fake(&[1, 2, 3, 4, 5, 6, 7, 8]);
        f.pages[0][0].ended = None;
        f.pages[0][1].annulled = true;
        f.pages[0][2].rengo = true;
        f.pages[0][3].width = 9;
        f.pages[0][4].ended = Some("2026-11-30T23:59:59Z".into());
        f.pages[0][5].black = 999;
        f.pages[0][6].ended = Some("2026-12-12T00:00:00Z".into());
        // Old SGF date and old username must not prevent a completed correspondence game.
        f.pages[0][7].black = 456;
        f.pages[0][7].white = 123;
        let r = run(&p, &mut f)?;
        assert_eq!((r.added, r.skipped), (1, 7));
        assert_eq!(f.downloaded, vec![8]);
        let me = p.player_directory()?.personal_player_id()?.unwrap();
        let white: i64 =
            state(&p)?.query_row("SELECT white_player_id FROM game_metadata", [], |r| {
                r.get(0)
            })?;
        assert_eq!(white, me);
        Ok(())
    }

    #[test]
    fn pagination_failures_and_cancellation_preserve_success_and_retry_missing() -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        let mut f = fake(&[1, 2]);
        f.sgfs.remove(&2);
        f.pages.push(vec![game(1), game(3)]);
        f.sgfs.insert(3, SGF.to_vec());
        let r = run(&p, &mut f)?;
        assert!(r.finished);
        assert_eq!(r.errors.len(), 1);
        assert_eq!(r.checked, 3);
        let mut retry = fake(&[3, 2, 1]);
        let r = run(&p, &mut retry)?;
        assert!(r.errors.is_empty());
        assert_eq!(retry.downloaded, vec![2]);
        let mut interrupted = fake(&[4, 5]);
        interrupted.cancel_after = Some(5);
        let r = run(&p, &mut interrupted)?;
        assert!(r.cancelled);
        assert!(r.errors.is_empty());
        let mut retry = fake(&[5, 4]);
        run(&p, &mut retry)?;
        assert_eq!(retry.downloaded, vec![5]);
        let mut broken = fake(&[6]);
        broken.pages.push(vec![game(7)]);
        broken.fail_page = Some(2);
        let r = run(&p, &mut broken)?;
        assert!(!r.finished);
        assert_eq!(r.errors.len(), 1);
        let mut retry = fake(&[7, 6]);
        run(&p, &mut retry)?;
        assert_eq!(retry.downloaded, vec![7]);
        Ok(())
    }

    #[test]
    fn invalid_sgfs_retry_without_creating_games_and_invalid_dates_do_not_save_settings()
    -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = project(&t);
        let mut f = fake(&[1, 2]);
        assert!(
            fetch(
                &p,
                &account(),
                "2026-02-29",
                "2026-12-11",
                &mut f,
                &AtomicBool::new(false),
                |_| {}
            )
            .is_err()
        );
        assert!(load_settings(&p)?.is_none());
        assert!(f.downloaded.is_empty());
        f.sgfs.insert(1, b"not an SGF".to_vec());
        f.sgfs.insert(2, b"(;SZ[19];B[dd])(;SZ[19];B[pp])".to_vec());
        let r = run(&p, &mut f)?;
        assert_eq!(r.errors.len(), 2);
        assert_eq!(r.added, 0);
        assert_eq!(run(&p, &mut fake(&[1, 2]))?.errors.len(), 0);
        assert!(validate_range("2026-02-29", "2026-03-01").is_err());
        assert!(validate_range("2026-12-12", "2026-12-11").is_err());
        assert!(validate_range("2026-00-01", "2026-12-11").is_err());
        assert!(validate_range("2024-02-29", "2026-12-11").is_ok());
        assert!(validate_range("ééééé", "2026-12-11").is_err());
        Ok(())
    }

    #[test]
    fn http_client_retries_rate_limit_and_rejects_redirects() -> Result<()> {
        use std::io::Write;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = Url::parse(&format!("http://{}/", listener.local_addr()?))?;
        let server = std::thread::spawn(move || {
            for reply in [
                "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                "HTTP/1.1 302 Found\r\nLocation: https://untrusted.invalid\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = [0; 4096];
                let _ = stream.read(&mut request).unwrap();
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        let stop = AtomicBool::new(false);
        let mut client = OgsClient::new()?;
        assert_eq!(client.get(url.clone(), &stop)?, b"OK");
        assert!(
            client
                .get(url, &stop)
                .unwrap_err()
                .to_string()
                .contains("302")
        );
        server.join().unwrap();
        stop.store(true, Ordering::Relaxed);
        assert!(wait_until(Instant::now() + Duration::from_secs(120), &stop).is_err());
        Ok(())
    }
}
