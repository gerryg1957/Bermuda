//! Exercise the catalogue entry points against disposable projects.
use anyhow::Result;
use bermuda::move_audit::{Problem, audit_move_files};
use bermuda::{
    GameRecord, Pattern, PatternRect, PatternSearcher, canonical_hash_hex, database,
    extract_main_variation, importer::ImportOutcome, index_build, parse_collection,
    pattern_index_build, project::Project, project_manager::ProjectManager, write_move_file,
};
use std::{fs, path::PathBuf};
use tempfile::{TempDir, tempdir};

fn game(sgf: &str) -> Result<GameRecord> {
    Ok(extract_main_variation(&parse_collection(sgf.as_bytes())?)?)
}

struct Fixture {
    temp: TempDir,
    project: Project,
    record: GameRecord,
    path: PathBuf,
}

impl Fixture {
    fn new() -> Result<Self> {
        let temp = tempdir()?;
        let project = ProjectManager::new().create("Test", temp.path().join("project"))?;
        let record = game("(;SZ[19]PB[First];B[aa];W[bb])")?;
        let hex = canonical_hash_hex(&record)?;
        let path = project
            .database_root()
            .join("games")
            .join(&hex[..2])
            .join(&hex[2..4])
            .join(format!("{hex}.moves"));
        Ok(Self {
            temp,
            project,
            record,
            path,
        })
    }

    fn import(&self) -> Result<i64> {
        let outcome = self
            .project
            .importer()?
            .import_record("Test", "1", "first", &self.record)?;
        let ImportOutcome::Imported { game_id, move_file } = outcome else {
            anyhow::bail!("Expected a new game")
        };
        assert_eq!(move_file, self.path);
        Ok(game_id)
    }
}

#[test]
fn corrupt_paths_are_rejected_before_read_index_or_removal() -> Result<()> {
    let f = Fixture::new()?;
    let id = f.import()?;
    let root = f.project.database_root();
    let db = database::open(&root)?;
    let mut store = f.project.game_store()?;
    let mut indexer = f.project.position_indexer()?;
    let outside = f.temp.path().join("outside.moves");
    fs::copy(&f.path, &outside)?;
    let mut forged = indexer.games()?.remove(0);
    forged.move_file = outside.clone();
    assert!(indexer.replay_game(&forged).is_err());
    let name = f.path.file_name().unwrap().to_str().unwrap();
    let canonical = f
        .path
        .strip_prefix(&root)?
        .to_str()
        .unwrap()
        .replace('\\', "/");
    for stored in [
        outside.display().to_string(),
        f.path.display().to_string(),
        "../../outside.moves".into(),
        r"..\..\outside.moves".into(),
        r"C:\studies\game.sgf".into(),
        r"C:game.moves".into(),
        r"\rooted".into(),
        r"\\server\share\game.moves".into(),
        r"\\?\C:\game.moves".into(),
        format!("games/../{canonical}"),
        format!("games/zz/zz/{name}"),
        canonical.replace("games/", "games/./"),
        canonical.replace("games/", "games//"),
        canonical.replace(name, "unexpected.moves"),
        format!("{canonical}:stream"),
        format!("{canonical}."),
        format!("{canonical}/"),
        format!("{canonical}\0"),
        String::new(),
    ] {
        db.execute("UPDATE games SET move_file=?1", [&stored])?;
        let err = store.load(id).unwrap_err();
        assert!(
            format!("{err:#}").contains("Unexpected managed move path"),
            "{stored:?}: {err:#}"
        );
        assert!(indexer.games().is_err());
        assert!(indexer.games_for_pattern_search(false).is_err());
        assert!(indexer.games_to_index(1).is_err());
        assert!(indexer.index_game_by_id(id, 1).is_err());
        assert!(store.remove(id).is_err());
    }
    db.execute(
        "UPDATE games SET move_file=?1, canonical_hash=X'01'",
        [canonical],
    )?;
    assert!(store.load(id).is_err());
    assert!(indexer.games().is_err());
    assert!(store.remove(id).is_err());
    assert_eq!(store.game_ids()?, [id]);
    assert_eq!(fs::read(&outside)?, fs::read(&f.path)?);
    Ok(())
}

#[test]
fn both_separator_styles_and_legacy_flat_files_remain_readable() -> Result<()> {
    let f = Fixture::new()?;
    let id = f.import()?;
    let root = f.project.database_root();
    let db = database::open(&root)?;
    let mut store = f.project.game_store()?;
    let indexer = f.project.position_indexer()?;
    let flat = root.join("games").join(f.path.file_name().unwrap());
    for path in [&f.path, &flat] {
        if path == &flat {
            fs::rename(&f.path, &flat)?;
        }
        for separator in ["/", "\\"] {
            let stored = path
                .strip_prefix(&root)?
                .to_str()
                .unwrap()
                .replace(['/', '\\'], separator);
            db.execute("UPDATE games SET move_file=?1", [stored])?;
            assert!(audit_move_files(&root)?.findings.is_empty());
            assert_eq!(store.load(id)?, f.record);
            let game = indexer.games()?.remove(0);
            assert_eq!(&game.move_file, path);
            assert_eq!(indexer.replay_game(&game)?.occurrences.len(), 3);
        }
    }
    assert!(store.remove(id).is_err());
    assert!(flat.is_file());
    Ok(())
}

#[test]
fn mismatched_game_is_never_replayed_indexed_or_removed() -> Result<()> {
    let f = Fixture::new()?;
    let id = f.import()?;
    let mut store = f.project.game_store()?;
    let indexer = f.project.position_indexer()?;
    let pattern = Pattern::extract(
        &store.position_at(id, 1)?.board,
        PatternRect {
            left: 0,
            bottom: 0,
            width: 2,
            height: 2,
        },
    )?;
    let listed = indexer.games()?.remove(0);
    write_move_file(&f.path, &game("(;SZ[19];B[cc])")?)?;
    let err = store.load(id).unwrap_err();
    assert!(format!("{err:#}").contains("identity mismatch"));
    assert!(indexer.replay_game(&listed).is_err());
    let search = PatternSearcher::new();
    assert!(search.search_database(&indexer, &pattern).is_err());
    assert!(
        search
            .search_database_summaries(&indexer, &pattern)
            .is_err()
    );
    assert_eq!(index_build::run(&f.project)?.errors, 1);
    assert_eq!(pattern_index_build::run(&f.project)?.errors, 1);
    assert!(store.remove(id).is_err());
    assert_eq!(store.game_ids()?, [id]);
    assert!(f.path.is_file());
    Ok(())
}

#[test]
fn import_never_truncates_a_collision_and_reuses_only_the_same_game() -> Result<()> {
    let f = Fixture::new()?;
    fs::create_dir_all(f.path.parent().unwrap())?;
    let study = f.temp.path().join("study.sgf");
    let bytes = b"(;SZ[19]C[keep])";
    fs::write(&study, bytes)?;
    fs::hard_link(&study, &f.path)?;
    assert!(f.import().is_err());
    assert_eq!(fs::read(&study)?, bytes);
    fs::remove_file(&f.path)?;
    write_move_file(&f.path, &game("(;SZ[19];B[cc])")?)?;
    let original = fs::read(&f.path)?;
    assert!(f.import().is_err());
    assert_eq!(fs::read(&f.path)?, original);
    assert!(f.project.game_store()?.game_ids()?.is_empty());

    write_move_file(&f.path, &game("(;SZ[19]PB[Earlier];B[aa];W[bb])")?)?;
    let saved = fs::read(&f.path)?;
    let id = f.import()?;
    assert_eq!(fs::read(&f.path)?, saved);
    assert_eq!(f.project.game_store()?.load(id)?.moves, f.record.moves);
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinks_at_every_level_are_rejected_even_for_matching_contents() -> Result<()> {
    use std::os::unix::fs::symlink;
    for level in 0..=3 {
        let f = Fixture::new()?;
        let id = f.import()?;
        let original = fs::read(&f.path)?;
        let link = f.path.ancestors().nth(level).unwrap();
        let outside = f.temp.path().join("outside");
        fs::rename(link, &outside)?;
        symlink(&outside, link)?;
        let mut store = f.project.game_store()?;
        let audit = audit_move_files(&f.project.database_root())?;
        assert!(
            matches!(&audit.findings[0].problem, Problem::CorruptOrUnreadable(e) if e.contains("symlink"))
        );
        let error = store.load(id).unwrap_err();
        assert!(format!("{error:#}").contains("symlink"));
        assert!(store.remove(id).is_err());
        let db = database::open(&f.project.database_root())?;
        db.execute("DELETE FROM game_sources", [])?;
        db.execute("DELETE FROM games", [])?;
        assert!(f.import().is_err());
        assert_eq!(fs::read(&f.path)?, original);
        assert!(store.game_ids()?.is_empty());
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn import_does_not_create_files_or_subdirectories_through_links() -> Result<()> {
    use std::os::unix::fs::symlink;
    let f = Fixture::new()?;
    let outside = f.temp.path().join("analysis.sqlite3");
    fs::create_dir_all(f.path.parent().unwrap())?;
    symlink(&outside, &f.path)?;
    assert!(f.import().is_err());
    assert!(!outside.exists());
    fs::write(&outside, b"saved analysis")?;
    assert!(f.import().is_err());
    assert_eq!(fs::read(&outside)?, b"saved analysis");

    let f = Fixture::new()?;
    let other = f.temp.path().join("studies");
    fs::create_dir(&other)?;
    symlink(&other, f.path.ancestors().nth(2).unwrap())?;
    assert!(f.import().is_err());
    assert!(fs::read_dir(&other)?.next().is_none());
    Ok(())
}

#[test]
fn interrupted_staging_does_not_block_retry_or_trigger_cleanup() -> Result<()> {
    let f = Fixture::new()?;
    let root = f.project.database_root();
    let dir = f.path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let stage = dir.join(".bermuda-abcdef.moves.tmp");
    fs::write(&stage, b"MOYO")?;
    let audit = audit_move_files(&root)?;
    assert_eq!(audit.games, 0);
    assert_eq!(audit.findings.len(), 1);
    assert!(matches!(audit.findings[0].problem, Problem::Staged));
    assert!(!f.path.exists());
    let id = f.import()?;
    assert_eq!(f.project.game_store()?.load(id)?, f.record);
    assert_eq!(fs::read(stage)?, b"MOYO");
    assert_eq!(fs::read_dir(dir)?.count(), 2);
    Ok(())
}

#[test]
fn metadata_and_publication_failures_roll_back_catalogue() -> Result<()> {
    let f = Fixture::new()?;
    let db = database::open(&f.project.database_root())?;
    db.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON game_metadata
        BEGIN SELECT RAISE(ABORT, 'metadata failed'); END;",
    )?;
    assert!(f.import().is_err());
    assert!(!f.path.exists());
    db.execute_batch("DROP TRIGGER stop")?;
    fs::create_dir_all(&f.path)?;
    assert!(f.import().is_err());
    assert!(f.path.is_dir());
    for table in ["games", "game_sources", "sources", "game_metadata"] {
        assert!(!db.prepare(&format!("SELECT 1 FROM {table}"))?.exists([])?);
    }
    fs::remove_dir(&f.path)?;
    f.import()?;
    Ok(())
}

#[test]
fn failed_commit_leaves_a_complete_reusable_file() -> Result<()> {
    let mut f = Fixture::new()?;
    let root = f.project.database_root();
    let db = database::open(&root)?;
    db.execute_batch(
        "CREATE TABLE fault(id INTEGER REFERENCES games(id) DEFERRABLE INITIALLY DEFERRED);
        CREATE TRIGGER fail_commit AFTER INSERT ON games
        BEGIN INSERT INTO fault VALUES(-1); END;",
    )?;
    assert!(format!("{:#}", f.import().unwrap_err()).contains("committing game import"));
    let bytes = fs::read(&f.path)?;
    assert_eq!(bermuda::read_move_file(&f.path)?, f.record);
    let audit = audit_move_files(&root)?;
    assert_eq!(audit.games, 0);
    assert_eq!(audit.findings.len(), 1);
    assert!(matches!(audit.findings[0].problem, Problem::Unreferenced));
    db.execute_batch("DROP TRIGGER fail_commit")?;
    f.record.metadata.black_player = Some("Second".into());
    f.import()?;
    assert_eq!(fs::read(&f.path)?, bytes);
    assert!(audit_move_files(&root)?.findings.is_empty());
    Ok(())
}

#[test]
fn audit_reports_damage_without_writing_or_recovering() -> Result<()> {
    let f = Fixture::new()?;
    let id = f.import()?;
    let root = f.project.database_root();
    let db_path = database::metadata_path(&root);
    let original = fs::read(&db_path)?;
    let bytes = fs::read(&f.path)?;
    assert!(audit_move_files(&root)?.findings.is_empty());
    fs::remove_file(&f.path)?;
    let audit = audit_move_files(&root)?;
    assert_eq!(audit.findings[0].game_id, Some(id));
    assert!(matches!(audit.findings[0].problem, Problem::Missing));
    assert!(!f.path.exists());
    fs::write(&f.path, &bytes[..bytes.len() - 1])?;
    assert!(matches!(
        audit_move_files(&root)?.findings[0].problem,
        Problem::CorruptOrUnreadable(_)
    ));
    assert_eq!(fs::read(&f.path)?, &bytes[..bytes.len() - 1]);
    fs::write(&f.path, [bytes.as_slice(), b"extra"].concat())?;
    assert!(matches!(
        audit_move_files(&root)?.findings[0].problem,
        Problem::CorruptOrUnreadable(_)
    ));
    write_move_file(&f.path, &game("(;SZ[19];B[dd])")?)?;
    assert!(matches!(
        audit_move_files(&root)?.findings[0].problem,
        Problem::IdentityMismatch
    ));
    assert_eq!(fs::read(&db_path)?, original);
    assert!(!db_path.with_extension("sqlite3-wal").exists());
    assert!(!db_path.with_extension("sqlite3-shm").exists());

    fs::write(&f.path, bytes)?;
    let db = database::open(&root)?;
    db.execute_batch("UPDATE games SET move_count=0")?;
    assert!(matches!(
        audit_move_files(&root)?.findings[0].problem,
        Problem::DimensionsMismatch
    ));
    db.execute_batch("UPDATE games SET move_file='../outside.moves'")?;
    assert!(matches!(
        audit_move_files(&root)?.findings[0].problem,
        Problem::InvalidReference(_)
    ));
    db.execute_batch(
        "CREATE TABLE pending_game_removals(hash BLOB PRIMARY KEY, queued INTEGER);
        INSERT INTO pending_game_removals SELECT canonical_hash,0 FROM games;
        DELETE FROM game_metadata; DELETE FROM game_sources; DELETE FROM games;",
    )?;
    let wal = db_path.with_extension("sqlite3-wal");
    let before = fs::read(&wal)?;
    assert!(matches!(
        audit_move_files(&root)?.findings[0].problem,
        Problem::PendingRemoval
    ));
    assert_eq!(fs::read(wal)?, before);
    assert!(f.path.exists());
    assert!(
        db.prepare("SELECT 1 FROM pending_game_removals")?
            .exists([])?
    );
    Ok(())
}
