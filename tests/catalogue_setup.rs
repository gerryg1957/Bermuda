use anyhow::Result;
use bermuda::{
    database, import_directory, importer::extract_catalogue_game, parse_collection,
    personal_import, project_manager::ProjectManager,
};
use std::{fs, sync::atomic::AtomicBool};

#[test]
fn initial_setup_handicap_and_annotated_main_lines_are_preserved() -> Result<()> {
    for (sgf, setup, moves) in [
        ("(;HA[2]AB[dd][pp];W[pd])", 2, 1),
        ("(;AB[aa];C[initial];AW[bb]AE[aa];B[cc])", 3, 1),
        (
            "(;C[game];B[dd]TE[1];C[note](;W[pp]TR[dd])(;AW[cc];W[qq]AB[aa]))",
            0,
            2,
        ),
    ] {
        let collection = parse_collection(sgf.as_bytes())?;
        let record = extract_catalogue_game(&collection)?;
        assert_eq!((record.setup.len(), record.moves.len()), (setup, moves));
        assert_eq!(record, bermuda::extract_main_variation(&collection)?);
        bermuda::game::replay(&record)?;
    }
    Ok(())
}

#[test]
fn rejects_setup_after_pass_across_branches_and_mixed_first_moves() -> Result<()> {
    for property in ["AB", "AW", "AE"] {
        for (sgf, reason) in [
            (
                format!("(;B[];C[note](;{property}[dd])(;W[pp]))"),
                "after move 1",
            ),
            (format!("(;{property}[dd]W[pp])"), "mixes a move"),
        ] {
            let collection = parse_collection(sgf.as_bytes())?;
            // Studies still use the general extractor.
            assert!(bermuda::extract_main_variation(&collection).is_ok());
            let message = extract_catalogue_game(&collection).unwrap_err().to_string();
            assert!(
                message.contains(reason) && message.contains(property) && message.contains("Study"),
                "{message}"
            );
        }
    }
    Ok(())
}

#[test]
fn catalogue_rejects_multiple_games_without_changing_study_extraction() -> Result<()> {
    let collection = parse_collection(b"(;B[aa])(;B[bb])(;B[cc])")?;
    let error = extract_catalogue_game(&collection).unwrap_err();
    assert!(error.to_string().contains("3 games"), "{error}");
    assert!(bermuda::extract_main_variation(&collection).is_ok());
    Ok(())
}

#[test]
fn catalogue_batches_publish_only_valid_games() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("sgfs");
    fs::create_dir(&dir)?;
    let mut paths = Vec::new();
    for (i, sgf) in [
        "(;HA[2]AB[dd][pp];W[pd])",
        "(;B[aa];AW[bb];W[cc])",
        "(;B[dd]AB[ee])",
        "(;B[aa])(;B[bb])",
        "(;B[pp](;W[qq])(;AE[pp]))",
    ]
    .iter()
    .enumerate()
    {
        let path = dir.join(format!("{i}.sgf"));
        fs::write(&path, sgf)?;
        paths.push(path);
    }
    for name in ["Professional", "Personal"] {
        let project = ProjectManager::new().create(name, temp.path().join(name))?;
        let errors = if name == "Professional" {
            let summary = import_directory::run(&project, "Test", "1", &dir)?;
            assert_eq!((summary.imported, summary.errors), (2, 3));
            fs::read_to_string(summary.error_log.unwrap())?
        } else {
            let summary =
                personal_import::import_files(&project, &paths, &AtomicBool::new(false), |_| {})?;
            assert_eq!((summary.added, summary.errors.len()), (2, 3));
            summary.errors.join("\n")
        };
        assert!(errors.contains("2 games"), "{errors}");
        assert!(errors.contains("after move 1") && errors.contains("mixes a move"));
        assert_eq!(errors.matches("as a Study").count(), 2);
        let db = database::open(&project.database_root())?;
        for table in ["games", "game_sources", "game_metadata"] {
            let count: i64 = db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })?;
            assert_eq!(count, 2, "{name} {table}");
        }
        let files = walkdir::WalkDir::new(project.database_root())
            .into_iter()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "moves"))
            .count();
        assert_eq!(files, 2);
    }
    Ok(())
}
