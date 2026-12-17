use anyhow::Result;
use bermuda::{
    Colour, GameRecord, Metadata, Move, database, importer::ImportOutcome,
    project_manager::ProjectManager,
};
use tempfile::tempdir;

fn played_record(black_player: &str, result: &str) -> GameRecord {
    GameRecord {
        board_size: 19,

        metadata: Metadata {
            black_rank: None,
            white_rank: None,
            black_player: Some(black_player.to_owned()),
            white_player: Some("Opponent".to_owned()),
            date: Some("2026-08-30".to_owned()),
            event: Some("Played in Bermuda".to_owned()),
            result: Some(result.to_owned()),
            komi: Some(6.5),
            handicap: None,
        },

        setup: Vec::new(),

        moves: vec![
            Move {
                colour: Colour::Black,
                point: Some(3 * 19 + 3),
            },
            Move {
                colour: Colour::White,
                point: None,
            },
            Move {
                colour: Colour::Black,
                point: Some(15 * 19 + 15),
            },
        ],
    }
}

#[test]
fn imports_game_record_without_sgf_round_trip() -> Result<()> {
    let temporary = tempdir()?;
    let project_root = temporary.path().join("personal-games");

    let manager = ProjectManager::new();
    let project = manager.create("Personal Games", &project_root)?;

    let first = played_record("Gerry", "W+R");

    let mut importer = project.importer()?;

    let first_outcome = importer.import_record("Bermuda", "played", "played:test-one", &first)?;

    let (game_id, move_file) = match first_outcome {
        ImportOutcome::Imported { game_id, move_file } => (game_id, move_file),

        other => panic!("first direct record import should create a game, got {other:?}"),
    };

    assert!(move_file.is_file());

    /*
     * Metadata is deliberately excluded from canonical identity.
     * This second record has the same moves but a different source
     * spelling/result and should therefore add another source to the
     * same canonical game rather than another game.
     */
    let second = played_record("Gerry Smith", "B+2.5");

    let second_outcome = importer.import_record("Bermuda", "played", "played:test-two", &second)?;

    match second_outcome {
        ImportOutcome::AddedSource {
            game_id: second_game_id,
        } => assert_eq!(second_game_id, game_id),

        other => panic!("second provenance should be added to the same game, got {other:?}"),
    }

    /*
     * Reusing a source locator is not a third source occurrence.
     */
    let duplicate_outcome =
        importer.import_record("Bermuda", "played", "played:test-two", &second)?;

    match duplicate_outcome {
        ImportOutcome::AlreadyImported {
            game_id: duplicate_game_id,
        } => assert_eq!(duplicate_game_id, game_id),

        other => panic!("reused source locator should be already imported, got {other:?}"),
    }

    drop(importer);

    /*
     * The canonical game itself exists once.
     */
    let connection = database::open(&project.database_root())?;

    let game_count: i64 =
        connection.query_row("SELECT COUNT(*) FROM games", [], |row| row.get(0))?;

    let source_count: i64 =
        connection.query_row("SELECT COUNT(*) FROM game_sources", [], |row| row.get(0))?;

    let metadata_count: i64 =
        connection.query_row("SELECT COUNT(*) FROM game_metadata", [], |row| row.get(0))?;

    assert_eq!(game_count, 1);
    assert_eq!(source_count, 2);
    assert_eq!(metadata_count, 2);

    let metadata = {
        let mut statement = connection.prepare(
            r#"
            SELECT
                black_player,
                result
            FROM game_metadata
            ORDER BY game_source_id
            "#,
        )?;

        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        })?;

        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };

    assert_eq!(
        metadata,
        vec![
            (Some("Gerry".to_owned()), Some("W+R".to_owned()),),
            (Some("Gerry Smith".to_owned()), Some("B+2.5".to_owned()),),
        ],
    );

    drop(connection);

    /*
     * The ordinary GameStore can read the directly ingested game.
     * In particular the recorded pass remains part of its move stream.
     */
    let stored = project.game_store()?.load(game_id)?;

    assert_eq!(stored.moves, first.moves);
    assert_eq!(stored.moves[1].point, None);

    Ok(())
}

#[test]
fn reused_locator_rejects_changes_before_rank_recovery_or_publication() -> Result<()> {
    let temp = tempdir()?;
    let project = ProjectManager::new().create("Played", temp.path().join("project"))?;
    let mut importer = project.importer()?;
    let original = played_record("Black", "W+R");
    let mut add = |record: &GameRecord| importer.import_record("Played", "1", "played:1", record);
    let ImportOutcome::Imported { game_id, move_file } = add(&original)? else {
        panic!("expected new game");
    };
    let before = std::fs::read(&move_file)?;
    let mut edited = original.clone();
    edited.metadata.black_rank = Some("1d".into());
    edited.metadata.result = Some("B+R".into());
    assert!(
        add(&edited)
            .unwrap_err()
            .to_string()
            .contains("different metadata")
    );
    edited.moves.pop();
    assert!(
        add(&edited)
            .unwrap_err()
            .to_string()
            .contains("move history")
    );
    assert!(
        matches!(add(&original)?, ImportOutcome::AlreadyImported { game_id: id } if id == game_id)
    );
    assert_eq!(std::fs::read(move_file)?, before);
    assert_eq!(project.game_store()?.load(game_id)?, original);
    let db = database::open(&project.database_root())?;
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM games", [], |r| r.get::<_, i64>(0))?,
        1
    );
    Ok(())
}

#[test]
fn directory_retry_separates_conflicts_from_duplicates_and_new_games() -> Result<()> {
    use std::fs;
    let temp = tempdir()?;
    let project = ProjectManager::new().create("Batch", temp.path().join("project"))?;
    let dir = temp.path().join("sgfs");
    fs::create_dir(&dir)?;
    let run = || bermuda::import_directory::run(&project, "Collection", "1", &dir);
    fs::write(dir.join("moves.sgf"), "(;SZ[19];B[aa])")?;
    fs::write(dir.join("result.sgf"), "(;SZ[19]RE[B+R];B[bb])")?;
    fs::write(dir.join("format.sgf"), "(;SZ[19]KM[6.5]DT[2025];B[cc])")?;
    assert_eq!(run()?.imported, 3);
    assert_eq!(run()?.duplicates, 3);

    // Even a history already stored under another path is a conflict here.
    fs::write(dir.join("moves.sgf"), "(;SZ[19];B[bb])")?;
    fs::write(dir.join("result.sgf"), "(;SZ[19]RE[W+R]BR[2k];B[bb])")?;
    fs::write(
        dir.join("format.sgf"),
        "(;DT[2025-01-01] KM[6.50] SZ[19]\n;B[cc]C[note])",
    )?;
    fs::write(dir.join("new.sgf"), "(;SZ[19];B[dd])")?;
    let summary = run()?;
    assert_eq!(
        (summary.imported, summary.duplicates, summary.errors),
        (1, 1, 2)
    );
    let log = fs::read_to_string(summary.error_log.unwrap())?;
    assert!(
        log.lines()
            .any(|l| l.contains("moves.sgf") && l.contains("move history"))
    );
    assert!(
        log.lines()
            .any(|l| l.contains("result.sgf") && l.contains("different metadata"))
    );
    let rows = project.catalogue()?.list(&Default::default())?;
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|row| row.black_rank.is_none()));
    Ok(())
}

#[test]
fn manual_files_and_study_shortcut_check_metadata_at_the_history_hash() -> Result<()> {
    let temp = tempdir()?;
    let project = ProjectManager::new().create("Personal", temp.path().join("project"))?;
    let path = temp.path().join("game.sgf");
    let import = || {
        bermuda::personal_import::import_files(
            &project,
            std::slice::from_ref(&path),
            &std::sync::atomic::AtomicBool::new(false),
            |_| {},
        )
    };
    std::fs::write(&path, "(;PB[A];B[aa])")?;
    assert_eq!(import()?.added, 1);
    let corrected = b"(;PB[B];B[aa])";
    std::fs::write(&path, corrected)?;
    let retry = import()?;
    assert_eq!((retry.existing, retry.errors.len()), (0, 1));
    assert!(retry.errors[0].contains("different metadata"));
    let record = bermuda::extract_main_variation(&bermuda::parse_collection(corrected)?)?;
    assert!(bermuda::study_identity::inspect(&project, &record).is_err());
    assert!(bermuda::study_identity::add(&project, &record, None, false).is_err());
    std::fs::write(&path, "(;PB[B];B[bb])")?;
    assert_eq!(import()?.added, 1);
    Ok(())
}
