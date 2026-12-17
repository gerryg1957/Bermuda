use anyhow::{Context, Result, bail, ensure};

use crate::{
    GameRecord, canonical_hash, database, extract_main_variation, game,
    game_date::{normalise_played_date, played_date_sort_key},
    managed_moves, parse_collection,
    player_catalogue::{PlayerCatalogue, resolve_player_identity_in_transaction},
    project::Project,
};

#[cfg(test)]
use crate::player_directory::{PlayerAliasResolution, resolve_player_alias_for_source};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const PROFESSIONAL_BOARD_SIZE: u8 = 19;

#[derive(Debug)]
pub enum ImportOutcome {
    Imported { game_id: i64, move_file: PathBuf },
    AddedSource { game_id: i64 },
    AlreadyImported { game_id: i64 },
    SkippedBoardSize { board_size: u8 },
}

/// Check setup timing before GameRecord collapses setup into the initial board.
/// Follow only the first continuation, just as extract_main_variation does.
pub fn extract_catalogue_game(collection: &crate::sgf::Collection) -> Result<GameRecord> {
    ensure!(
        collection.trees.len() == 1,
        "Select a single-game SGF; this file contains {} games",
        collection.trees.len()
    );
    let mut branch = collection.trees.first();
    let mut moves = 0usize;
    while let Some(tree) = branch {
        for node in &tree.sequence {
            let has_move = node.first("B").is_some() || node.first("W").is_some();
            if let Some(property) = ["AB", "AW", "AE"]
                .into_iter()
                .find(|p| node.first(p).is_some())
            {
                if has_move {
                    bail!("Main-line node mixes a move with {property} setup. Open the file as a Study.");
                }
                if moves > 0 {
                    bail!("Main-line {property} setup after move {moves} cannot be imported. Open the file as a Study.");
                }
            }
            if has_move {
                moves += 1;
            }
        }
        branch = tree.variations.first();
    }
    Ok(extract_main_variation(collection)?)
}

pub struct Importer {
    database_root: PathBuf,
    connection: Connection,
    player_catalogue: PlayerCatalogue,
}

impl Importer {
    pub fn open(database_root: &Path) -> Result<Self> {
        let mut connection = database::open(database_root)?;
        let player_catalogue = PlayerCatalogue::prepare_supplied(&mut connection)?;

        Ok(Self {
            database_root: database_root.to_path_buf(),
            connection,
            player_catalogue,
        })
    }

    pub fn open_project(project: &Project) -> Result<Self> {
        Self::open(&project.database_root())
    }

    pub fn import_file(
        &mut self,
        source_name: &str,
        source_version: &str,
        sgf_path: &Path,
    ) -> Result<ImportOutcome> {
        let bytes =
            fs::read(sgf_path).with_context(|| format!("reading {}", sgf_path.display()))?;

        let collection =
            parse_collection(&bytes).with_context(|| format!("parsing {}", sgf_path.display()))?;

        let record = extract_catalogue_game(&collection)
            .with_context(|| format!("extracting main variation from {}", sgf_path.display()))?;

        let original_path = sgf_path
            .canonicalize()
            .unwrap_or_else(|_| sgf_path.to_path_buf())
            .to_string_lossy()
            .into_owned();

        self.import_record(source_name, source_version, &original_path, &record)
            .with_context(|| format!("importing {}", sgf_path.display()))
    }

    /// Imports an already constructed game record into this Bermuda database.
    ///
    /// This is the source-independent ingestion path. SGF files, games played
    /// inside Bermuda, and future import sources should all converge here once
    /// they have produced a GameRecord.
    ///
    /// `source_locator` identifies this particular source occurrence. For an
    /// SGF import it is the original file path. Other callers may use another
    /// stable provenance identifier.
    pub fn import_record(
        &mut self,
        source_name: &str,
        source_version: &str,
        source_locator: &str,
        record: &GameRecord,
    ) -> Result<ImportOutcome> {
        self.import_record_with_identity(source_name, source_version, source_locator, record, None)
    }

    /// Study imports attach the player's identity in the same transaction as
    /// the metadata. Ordinary bulk imports retain their existing behaviour.
    pub(crate) fn import_record_with_identity(
        &mut self, source_name: &str, source_version: &str, source_locator: &str,
        record: &GameRecord, identity: Option<(crate::player_directory::PlayerSide, bool)>,
    ) -> Result<ImportOutcome> {
        if source_locator.trim().is_empty() {
            bail!("source locator must not be empty");
        }

        game::replay(record).context("validating game record")?;

        /*
         * Bermuda's stored searchable game corpus currently supports the
         * 19x19 games for which the indexing and professional-study workflow
         * has been designed.
         *
         * Keeping this restriction here means every ingestion path has the
         * same database invariant. It can be generalised deliberately later.
         */
        if record.board_size != PROFESSIONAL_BOARD_SIZE {
            return Ok(ImportOutcome::SkippedBoardSize {
                board_size: record.board_size,
            });
        }

        let canonical_hash = canonical_hash(record).context("computing canonical game hash")?;

        let relative_move_file = managed_moves::relative_path(&canonical_hash);
        let absolute_move_file = self.database_root.join(&relative_move_file);

        let transaction = self
            .connection
            .transaction()
            .context("starting database import transaction")?;

        let source_id = find_or_create_source(&transaction, source_name, source_version)?;

        if let Some((game_id, occurrence)) = check_existing_source(
            &transaction,
            source_name,
            source_version,
            source_locator,
            &canonical_hash,
            record,
        )? {
            if record.metadata.black_rank.is_some() || record.metadata.white_rank.is_some() {
                transaction.execute(
                    "UPDATE game_metadata SET
                        black_rank = COALESCE(black_rank, ?1), white_rank = COALESCE(white_rank, ?2)
                     WHERE game_source_id=?3 AND
                        ((black_rank IS NULL AND ?1 IS NOT NULL) OR
                         (white_rank IS NULL AND ?2 IS NOT NULL))",
                    params![
                        record.metadata.black_rank,
                        record.metadata.white_rank,
                        occurrence
                    ],
                )?;
            }
            transaction
                .commit()
                .context("committing duplicate-source transaction")?;

            return Ok(ImportOutcome::AlreadyImported { game_id });
        }

        let existing_game_id = find_game_by_hash(&transaction, &canonical_hash)?;

        let (game_id, is_new_game) = match existing_game_id {
            Some(game_id) => (game_id, false),

            None => {
                managed_moves::ensure_unclaimed(&transaction, &relative_move_file)?;

                let game_id =
                    insert_game(&transaction, &canonical_hash, record, &relative_move_file)?;

                (game_id, true)
            }
        };

        /*
         * The schema column is currently named original_path because SGF
         * files were Bermuda's first import source. Semantically it is the
         * locator of this source occurrence; non-file sources can therefore
         * use an opaque provenance identifier here without inventing a file.
         */
        let game_source_id = insert_game_source(&transaction, game_id, source_id, source_locator)?;

        insert_metadata(
            &transaction,
            game_source_id,
            source_id,
            &self.player_catalogue,
            record,
        )?;

        if let Some((side, remember)) = identity {
            crate::study_identity::attach(&transaction, game_source_id, record, side, remember)?;
        }

        // Publish last, while the catalogue writer lock still excludes removal
        // recovery. If commit fails, leave the complete file for a checked retry.
        if is_new_game {
            managed_moves::create_or_reuse(&self.database_root, &relative_move_file, record)?;
        }

        transaction
            .commit()
            .context("committing game import transaction")?;

        if is_new_game {
            Ok(ImportOutcome::Imported {
                game_id,
                move_file: absolute_move_file,
            })
        } else {
            Ok(ImportOutcome::AddedSource { game_id })
        }
    }
}

fn find_or_create_source(transaction: &Transaction<'_>, name: &str, version: &str) -> Result<i64> {
    if name.trim().is_empty() {
        bail!("source name must not be empty");
    }

    if version.trim().is_empty() {
        bail!("source version must not be empty");
    }

    transaction
        .execute(
            r#"
            INSERT INTO sources(name, version)
            VALUES (?1, ?2)
            ON CONFLICT(name, version) DO NOTHING
            "#,
            params![name, version],
        )
        .context("creating source record")?;

    transaction
        .query_row(
            "SELECT id FROM sources WHERE name = ?1 AND version = ?2",
            params![name, version],
            |row| row.get(0),
        )
        .context("reading source record")
}

/// Also used by the study shortcut, which can recognise a game before import.
pub(crate) fn check_existing_source(
    db: &Connection,
    name: &str,
    version: &str,
    locator: &str,
    hash: &[u8; 32],
    record: &GameRecord,
) -> Result<Option<(i64, i64)>> {
    let existing = db
        .query_row(
            "SELECT gs.game_id, gs.id, g.canonical_hash = ?4
             FROM sources s JOIN game_sources gs ON gs.source_id=s.id
             JOIN games g ON g.id=gs.game_id
             WHERE s.name=?1 AND s.version=?2 AND gs.original_path=?3",
            params![name, version, locator, hash.as_slice()],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            },
        )
        .optional()
        .context("checking imported source")?;
    let Some((game_id, occurrence, same_history)) = existing else {
        return Ok(None);
    };
    if !same_history {
        bail!(
            "Source conflict in {name} ({version}): move history or initial position changed. Saved game {game_id} was kept."
        );
    }
    if !metadata_matches(db, occurrence, record)? {
        bail!(
            "Source conflict in {name} ({version}): same moves but different metadata. Saved game {game_id} and its metadata were kept."
        );
    }
    Ok(Some((game_id, occurrence)))
}

/// Compare only source fields, using the same date representation as insertion.
/// Older databases may lack ranks. Allow filling gaps only on an otherwise exact match.
pub(crate) fn metadata_matches(
    db: &Connection,
    occurrence: i64,
    record: &GameRecord,
) -> Result<bool> {
    let m = &record.metadata;
    Ok(db
        .query_row(
            "SELECT black_player IS ?2 AND white_player IS ?3 AND played_date IS ?4
                AND event IS ?5 AND result IS ?6 AND komi IS ?7 AND handicap IS ?8
                AND (black_rank IS NULL OR black_rank IS ?9)
                AND (white_rank IS NULL OR white_rank IS ?10)
             FROM game_metadata WHERE game_source_id=?1",
            params![
                occurrence,
                m.black_player,
                m.white_player,
                m.date.as_deref().map(normalise_played_date),
                m.event,
                m.result,
                m.komi,
                m.handicap,
                m.black_rank,
                m.white_rank
            ],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

fn find_game_by_hash(
    transaction: &Transaction<'_>,
    canonical_hash: &[u8; 32],
) -> Result<Option<i64>> {
    transaction
        .query_row(
            "SELECT id FROM games WHERE canonical_hash = ?1",
            params![canonical_hash.as_slice()],
            |row| row.get(0),
        )
        .optional()
        .context("checking for canonical duplicate")
}

fn insert_game(
    transaction: &Transaction<'_>,
    canonical_hash: &[u8; 32],
    record: &GameRecord,
    relative_move_file: &Path,
) -> Result<i64> {
    let move_count =
        i64::try_from(record.moves.len()).context("move count does not fit in SQLite integer")?;

    transaction
        .execute(
            r#"
            INSERT INTO games(
                canonical_hash,
                board_size,
                move_count,
                move_file
            )
            VALUES (?1, ?2, ?3, ?4)
            "#,
            params![
                canonical_hash.as_slice(),
                i64::from(record.board_size),
                move_count,
                relative_move_file.to_string_lossy().as_ref(),
            ],
        )
        .context("inserting game record")?;

    Ok(transaction.last_insert_rowid())
}

fn insert_game_source(
    transaction: &Transaction<'_>,
    game_id: i64,
    source_id: i64,
    original_path: &str,
) -> Result<i64> {
    transaction
        .execute(
            r#"
            INSERT INTO game_sources(
                game_id,
                source_id,
                original_path
            )
            VALUES (?1, ?2, ?3)
            "#,
            params![game_id, source_id, original_path],
        )
        .context("inserting game source record")?;

    Ok(transaction.last_insert_rowid())
}

fn insert_metadata(
    transaction: &Transaction<'_>,
    game_source_id: i64,
    source_id: i64,
    player_catalogue: &PlayerCatalogue,
    record: &GameRecord,
) -> Result<()> {
    /*
     * Preserve PB/PW exactly as supplied by the source.
     *
     * Numeric player IDs are Bermuda's interpretation alongside those raw
     * strings. Local exact aliases have precedence. Only names with no local
     * assertion may fall through to one unique exact supplied-catalogue
     * identity.
     */
    let black_player = resolve_player_identity_in_transaction(
        transaction,
        source_id,
        player_catalogue,
        record.metadata.black_player.as_deref(),
    )?;

    let white_player = resolve_player_identity_in_transaction(
        transaction,
        source_id,
        player_catalogue,
        record.metadata.white_player.as_deref(),
    )?;

    let played_date = record.metadata.date.as_deref().map(normalise_played_date);

    let played_date_sort = played_date.as_deref().and_then(played_date_sort_key);

    transaction
        .execute(
            r#"
            INSERT INTO game_metadata(
                game_source_id,
                black_player,
                white_player,
                played_date,
                played_date_sort,
                event,
                result,
                komi,
                handicap,
                black_player_id,
                white_player_id,
                black_player_catalogue_derived,
                white_player_catalogue_derived, black_rank, white_rank
            )
            VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15
            )
            "#,
            params![
                game_source_id,
                record.metadata.black_player.as_deref(),
                record.metadata.white_player.as_deref(),
                played_date.as_deref(),
                played_date_sort.as_deref(),
                record.metadata.event.as_deref(),
                record.metadata.result.as_deref(),
                record.metadata.komi,
                record.metadata.handicap.map(i64::from),
                black_player.player_id,
                white_player.player_id,
                black_player.catalogue_derived,
                white_player.catalogue_derived,
                record.metadata.black_rank.as_deref(),
                record.metadata.white_rank.as_deref(),
            ],
        )
        .context("inserting source-specific game metadata")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use tempfile::tempdir;

    fn empty_player_catalogue() -> Result<PlayerCatalogue> {
        PlayerCatalogue::from_json(
            r#"
            {
              "version": 1,
              "players": []
            }
            "#,
        )
    }

    #[test]
    fn move_files_use_hash_subdirectories() {
        let mut hash = [0; 32];
        hash[..2].copy_from_slice(&[0xbf, 0x2f]);
        let hex = format!("bf2f{}", "00".repeat(30));

        assert_eq!(
            managed_moves::relative_path(&hash),
            PathBuf::from("games")
                .join("bf")
                .join("2f")
                .join(format!("{hex}.moves"))
        );
    }

    #[test]
    fn normalises_approximate_year() {
        assert_eq!(normalise_played_date("c. 1683"), "1683-01-01");
        assert_eq!(normalise_played_date("c.1683"), "1683-01-01");
    }

    #[test]
    fn normalises_year_and_year_month() {
        assert_eq!(normalise_played_date("1683"), "1683-01-01");
        assert_eq!(normalise_played_date("1683-07"), "1683-07-01");
    }

    #[test]
    fn preserves_complete_iso_date() {
        assert_eq!(normalise_played_date("1683-07-12"), "1683-07-12");
    }

    #[test]
    fn preserves_unrecognised_descriptive_dates() {
        assert_eq!(
            normalise_played_date("Published 2012-09"),
            "Published 2012-09"
        );
    }

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(normalise_played_date("  c. 1683  "), "1683-01-01");
        assert_eq!(
            normalise_played_date("  Published 2012-09  "),
            "Published 2012-09"
        );
    }

    #[test]
    fn preserves_invalid_year_month_values() {
        assert_eq!(normalise_played_date("1683-00"), "1683-00");
        assert_eq!(normalise_played_date("1683-13"), "1683-13");
    }

    #[test]
    fn insert_metadata_uses_catalogue_only_after_local_resolution() -> Result<()> {
        let temporary_directory = tempdir()?;
        let database_root = temporary_directory.path().join("database");

        database::initialise(&database_root)?;
        let mut connection = database::open(&database_root)?;

        let player_catalogue = PlayerCatalogue::from_json(
            r#"
            {
              "version": 1,
              "players": [
                {
                  "key": "test:shadowed",
                  "preferred_name": "Catalogue Shadowed",
                  "aliases": [
                    { "name": "Local Name" }
                  ]
                },
                {
                  "key": "test:catalogue-only",
                  "preferred_name": "Catalogue Name"
                },
                {
                  "key": "test:ambiguous-local",
                  "preferred_name": "Catalogue Ambiguous Local",
                  "aliases": [
                    { "name": "Ambiguous Local" }
                  ]
                },
                {
                  "key": "test:shared-a",
                  "preferred_name": "Shared A",
                  "aliases": [
                    { "name": "Shared Catalogue" }
                  ]
                },
                {
                  "key": "test:shared-b",
                  "preferred_name": "Shared B",
                  "aliases": [
                    { "name": "Shared Catalogue" }
                  ]
                }
              ]
            }
            "#,
        )?;

        let transaction = connection.transaction()?;

        let source_id = find_or_create_source(&transaction, "Test Source", "1")?;

        transaction.execute(
            "INSERT INTO players(preferred_name) VALUES ('Local Player')",
            [],
        )?;
        let local_player_id = transaction.last_insert_rowid();

        transaction.execute(
            "INSERT INTO players(preferred_name) VALUES ('Ambiguous Local A')",
            [],
        )?;
        let ambiguous_a_id = transaction.last_insert_rowid();

        transaction.execute(
            "INSERT INTO players(preferred_name) VALUES ('Ambiguous Local B')",
            [],
        )?;
        let ambiguous_b_id = transaction.last_insert_rowid();

        transaction.execute(
            r#"
            INSERT INTO player_aliases(player_id, name, source_id)
            VALUES (?1, 'Local Name', ?2)
            "#,
            params![local_player_id, source_id],
        )?;

        transaction.execute(
            r#"
            INSERT INTO player_aliases(player_id, name, source_id)
            VALUES
                (?1, 'Ambiguous Local', ?3),
                (?2, 'Ambiguous Local', ?3)
            "#,
            params![ambiguous_a_id, ambiguous_b_id, source_id],
        )?;

        /*
         * Local unique knowledge beats an otherwise matching catalogue alias.
         * The White name has no local assertion and therefore falls through
         * to one unique supplied catalogue identity.
         */
        let first_collection =
            parse_collection(b"(;FF[4]GM[1]SZ[19]PB[Local Name]PW[Catalogue Name])")?;
        let first_record = extract_main_variation(&first_collection)?;

        let first_game_id = insert_game(
            &transaction,
            &[1_u8; 32],
            &first_record,
            Path::new("test-1.moves"),
        )?;

        let first_game_source_id =
            insert_game_source(&transaction, first_game_id, source_id, "test-1.sgf")?;

        insert_metadata(
            &transaction,
            first_game_source_id,
            source_id,
            &player_catalogue,
            &first_record,
        )?;

        let (
            first_black_name,
            first_white_name,
            first_black_id,
            first_white_id,
            first_black_derived,
            first_white_derived,
        ): (String, String, Option<i64>, Option<i64>, i64, i64) = transaction.query_row(
            r#"
            SELECT
                black_player,
                white_player,
                black_player_id,
                white_player_id,
                black_player_catalogue_derived,
                white_player_catalogue_derived
            FROM game_metadata
            WHERE game_source_id = ?1
            "#,
            [first_game_source_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )?;

        assert_eq!(first_black_name, "Local Name");
        assert_eq!(first_white_name, "Catalogue Name");

        assert_eq!(first_black_id, Some(local_player_id));
        assert_eq!(first_black_derived, 0);

        let first_white_id = first_white_id.expect("unique catalogue name must materialise");

        assert_eq!(first_white_derived, 1);

        let first_white_key: Option<String> = transaction.query_row(
            "SELECT catalogue_key FROM players WHERE id = ?1",
            [first_white_id],
            |row| row.get(0),
        )?;

        assert_eq!(first_white_key.as_deref(), Some("test:catalogue-only"));

        /*
         * Local ambiguity is a stop condition, not permission to consult the
         * catalogue. Supplied ambiguity is likewise unresolved.
         */
        let second_collection =
            parse_collection(b"(;FF[4]GM[1]SZ[19]PB[Ambiguous Local]PW[Shared Catalogue])")?;
        let second_record = extract_main_variation(&second_collection)?;

        let second_game_id = insert_game(
            &transaction,
            &[2_u8; 32],
            &second_record,
            Path::new("test-2.moves"),
        )?;

        let second_game_source_id =
            insert_game_source(&transaction, second_game_id, source_id, "test-2.sgf")?;

        insert_metadata(
            &transaction,
            second_game_source_id,
            source_id,
            &player_catalogue,
            &second_record,
        )?;

        let (second_black_id, second_white_id, second_black_derived, second_white_derived): (
            Option<i64>,
            Option<i64>,
            i64,
            i64,
        ) = transaction.query_row(
            r#"
                SELECT
                    black_player_id,
                    white_player_id,
                    black_player_catalogue_derived,
                    white_player_catalogue_derived
                FROM game_metadata
                WHERE game_source_id = ?1
                "#,
            [second_game_source_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;

        assert_eq!(second_black_id, None);
        assert_eq!(second_white_id, None);
        assert_eq!(second_black_derived, 0);
        assert_eq!(second_white_derived, 0);

        /*
         * A name known to neither layer remains unresolved.
         */
        let third_collection = parse_collection(b"(;FF[4]GM[1]SZ[19]PB[Unknown Player])")?;
        let third_record = extract_main_variation(&third_collection)?;

        let third_game_id = insert_game(
            &transaction,
            &[3_u8; 32],
            &third_record,
            Path::new("test-3.moves"),
        )?;

        let third_game_source_id =
            insert_game_source(&transaction, third_game_id, source_id, "test-3.sgf")?;

        insert_metadata(
            &transaction,
            third_game_source_id,
            source_id,
            &player_catalogue,
            &third_record,
        )?;

        let (third_black_id, third_black_derived): (Option<i64>, i64) = transaction.query_row(
            r#"
                SELECT
                    black_player_id,
                    black_player_catalogue_derived
                FROM game_metadata
                WHERE game_source_id = ?1
                "#,
            [third_game_source_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        assert_eq!(third_black_id, None);
        assert_eq!(third_black_derived, 0);

        /*
         * Exactly one supplied identity was materialised: the unique
         * catalogue-only White player from the first game. In particular,
         * neither local ambiguity nor catalogue ambiguity created players.
         */
        let materialised_catalogue_count: i64 = transaction.query_row(
            r#"
            SELECT COUNT(*)
            FROM players
            WHERE catalogue_key IS NOT NULL
            "#,
            [],
            |row| row.get(0),
        )?;

        assert_eq!(materialised_catalogue_count, 1);

        transaction.commit()?;

        Ok(())
    }

    #[test]
    fn insert_metadata_stores_normalised_played_date() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;

        connection.execute_batch(
            r#"
        CREATE TABLE game_metadata (
                black_rank TEXT, white_rank TEXT,
            id              INTEGER PRIMARY KEY,
            game_source_id  INTEGER NOT NULL,
            black_player    TEXT,
            white_player    TEXT,
            played_date     TEXT,
            played_date_sort  TEXT,
            event           TEXT,
            result          TEXT,
            komi            REAL,
            handicap        INTEGER,
            black_player_id INTEGER,
            white_player_id INTEGER,
            black_player_catalogue_derived INTEGER NOT NULL DEFAULT 0,
            white_player_catalogue_derived INTEGER NOT NULL DEFAULT 0
        );
        "#,
        )?;

        let collection = parse_collection(b"(;FF[4]GM[1]SZ[19]DT[c. 1683])")?;
        let record = extract_main_variation(&collection)?;

        let player_catalogue = empty_player_catalogue()?;

        let transaction = connection.transaction()?;
        insert_metadata(&transaction, 1, 1, &player_catalogue, &record)?;
        transaction.commit()?;

        let (stored_date, stored_sort_date): (String, String) = connection.query_row(
            r#"
        SELECT played_date, played_date_sort
        FROM game_metadata
        "#,
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        assert_eq!(stored_date, "1683-01-01");
        assert_eq!(stored_sort_date, "1683-01-01");
        Ok(())
    }

    #[test]
    fn exact_alias_resolution_prefers_source_specific_and_refuses_ambiguity() -> Result<()> {
        let connection = Connection::open_in_memory()?;

        connection.execute_batch(
            r#"
            CREATE TABLE player_aliases (
                id          INTEGER PRIMARY KEY,
                player_id   INTEGER NOT NULL,
                name        TEXT NOT NULL,
                source_id   INTEGER,
                notes       TEXT
            );

            /*
             * Cho has both a source-specific and a global identity. The
             * source-specific assertion must win.
             */
            INSERT INTO player_aliases(
                id,
                player_id,
                name,
                source_id
            )
            VALUES
                (1, 101, 'Cho Chikun', 7),
                (2, 999, 'Cho Chikun', NULL);

            /*
             * Kobayashi has only a global assertion, so it is a valid
             * fallback for source 7.
             */
            INSERT INTO player_aliases(
                id,
                player_id,
                name,
                source_id
            )
            VALUES
                (3, 201, 'Kobayashi Satoru', NULL);
            "#,
        )?;

        assert_eq!(
            resolve_player_alias_for_source(&connection, 7, "Cho Chikun")?,
            PlayerAliasResolution::Unique(101)
        );

        assert_eq!(
            resolve_player_alias_for_source(&connection, 7, "Kobayashi Satoru")?,
            PlayerAliasResolution::Unique(201)
        );

        assert_eq!(
            resolve_player_alias_for_source(&connection, 7, "Unknown Player")?,
            PlayerAliasResolution::Unrecognised
        );

        /*
         * A second source-specific identity makes Cho ambiguous. Bermuda
         * must leave the name unresolved rather than fall back to the global
         * alias.
         */
        connection.execute(
            r#"
            INSERT INTO player_aliases(
                player_id,
                name,
                source_id
            )
            VALUES (?1, ?2, ?3)
            "#,
            params![102, "Cho Chikun", 7],
        )?;

        assert_eq!(
            resolve_player_alias_for_source(&connection, 7, "Cho Chikun")?,
            PlayerAliasResolution::Ambiguous
        );

        /*
         * Global ambiguity is likewise unresolved when there is no
         * source-specific assertion.
         */
        connection.execute(
            r#"
            INSERT INTO player_aliases(
                player_id,
                name,
                source_id
            )
            VALUES (?1, ?2, NULL)
            "#,
            params![202, "Kobayashi Satoru"],
        )?;

        assert_eq!(
            resolve_player_alias_for_source(&connection, 7, "Kobayashi Satoru")?,
            PlayerAliasResolution::Ambiguous
        );

        Ok(())
    }

    #[test]
    fn insert_metadata_uses_known_aliases_without_rewriting_source_names() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;

        connection.execute_batch(
            r#"
            CREATE TABLE player_aliases (
                id          INTEGER PRIMARY KEY,
                player_id   INTEGER NOT NULL,
                name        TEXT NOT NULL,
                source_id   INTEGER,
                notes       TEXT
            );

            CREATE TABLE game_metadata (
                black_rank TEXT, white_rank TEXT,
                id                INTEGER PRIMARY KEY,
                game_source_id    INTEGER NOT NULL,
                black_player      TEXT,
                white_player      TEXT,
                played_date       TEXT,
                played_date_sort  TEXT,
                event             TEXT,
                result            TEXT,
                komi              REAL,
                handicap          INTEGER,
                black_player_id INTEGER,
                white_player_id INTEGER,
                black_player_catalogue_derived INTEGER NOT NULL DEFAULT 0,
                white_player_catalogue_derived INTEGER NOT NULL DEFAULT 0
            );

            INSERT INTO player_aliases(
                player_id,
                name,
                source_id
            )
            VALUES
                (101, 'Cho Chikun', 7),
                (201, 'Kobayashi Satoru', NULL);
            "#,
        )?;

        let collection =
            parse_collection(b"(;FF[4]GM[1]SZ[19]PB[Cho Chikun]PW[Kobayashi Satoru])")?;

        let record = extract_main_variation(&collection)?;

        let player_catalogue = empty_player_catalogue()?;

        let transaction = connection.transaction()?;

        insert_metadata(&transaction, 10, 7, &player_catalogue, &record)?;

        transaction.commit()?;

        let (black_player, white_player, black_player_id, white_player_id): (
            Option<String>,
            Option<String>,
            Option<i64>,
            Option<i64>,
        ) = connection.query_row(
            r#"
            SELECT
                black_player,
                white_player,
                black_player_id,
                white_player_id
            FROM game_metadata
            WHERE game_source_id = 10
            "#,
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;

        /*
         * Imported source strings remain the authoritative source record.
         * The IDs are merely Bermuda's confirmed interpretation alongside.
         */
        assert_eq!(black_player.as_deref(), Some("Cho Chikun"));
        assert_eq!(white_player.as_deref(), Some("Kobayashi Satoru"));
        assert_eq!(black_player_id, Some(101));
        assert_eq!(white_player_id, Some(201));

        Ok(())
    }
}
