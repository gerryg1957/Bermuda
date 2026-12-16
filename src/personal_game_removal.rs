//! Removal of one My Games occurrence and any exclusively dependent analysis.
use std::path::Path;

use anyhow::{Context, Result};

use crate::{analysis_position_from_states, game_analysis::AnalysisStore, personal_batch, project::Project};

pub fn remove(project: &Project, game_source_id: i64, analysis_path: Option<&Path>, delete_analysis: bool) -> Result<()> {
    let mut games = project.game_store()?;
    let game_id = games.game_id_for_source(game_source_id)?;
    let states = games.positions(game_id).context("reading game before removal")?;
    let target = analysis_position_from_states(&states, states.len().saturating_sub(1))?;
    games.remove_source(game_source_id)?;

    let retained = games.game_ids()?.into_iter().map(|id| {
        let states = games.positions(id)?;
        analysis_position_from_states(&states, states.len().saturating_sub(1))
    }).collect::<Result<Vec<_>>>()?;
    drop(games);

    let shared = retained.iter().any(|position| {
        position.board_size == target.board_size
            && position.initial_player == target.initial_player
            && position.initial_stones == target.initial_stones
            && position.moves == target.moves
    });
    // A saved paused batch is a separate durable owner of future work. Keep
    // its job when another retained game still depends on the same history.
    if !shared { personal_batch::remove_game(project, &target)?; }
    if delete_analysis {
        let analysis_path = analysis_path.context("analysis storage path is unavailable")?;
        AnalysisStore::delete_unshared_whole_game_runs(analysis_path, &target, &retained)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game_analysis::{AnalysisStore, Provenance}, game_catalogue::GameCatalogue,
        game_list::GameListQuery, game_store::GameStore, project_manager::ProjectManager,
        personal_report, AnalysisRequest};

    #[test]
    fn shared_history_is_kept_then_confirmed_deletion_allows_fresh_reimport() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = ProjectManager::new().create("Personal", temp.path().join("project"))?;
        let sgf = "(;SZ[19]PB[me]PW[other]DT[2026-12-16];B[aa];W[bb])";
        let record = crate::extract_main_variation(&crate::parse_collection(sgf.as_bytes())?)?;
        let mut importer = project.importer()?;
        let first = match importer.import_record("Local", "1", "first", &record)? {
            crate::importer::ImportOutcome::Imported { game_id, .. } => game_id,
            _ => anyhow::bail!("expected first import"),
        };
        let second = match importer.import_record("Other", "1", "second", &record)? {
            crate::importer::ImportOutcome::AddedSource { game_id } => game_id,
            _ => anyhow::bail!("expected second import"),
        };
        assert_eq!(first, second);
        let db = crate::database::open(&project.database_root())?;
        let mut statement = db.prepare("SELECT id FROM game_sources ORDER BY id")?;
        let sources = statement.query_map([], |row| row.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(statement);
        drop(db);
        let source_db = crate::database::open(&project.database_root())?;
        let source_id: i64 = source_db.query_row("SELECT id FROM sources WHERE name='Local'", [], |row| row.get(0))?;
        drop(source_db);
        project.player_directory()?.save_my_names(None, "Me", &[(source_id, "me".into())])?;
        let analysis_path = temp.path().join("game-analysis.sqlite3");
        let states = project.game_store()?.positions(first)?;
        let position = analysis_position_from_states(&states, states.len() - 1)?;
        let request = AnalysisRequest { id: String::new(), board_size: position.board_size,
            rules: "japanese".into(), komi: 6.5, initial_stones: position.initial_stones.clone(),
            initial_player: position.initial_player, moves: position.moves.clone(), max_visits: 10 };
        let run = crate::game_analysis::prepare_with_provenance(request, "Game".into(), Provenance::default())?;
        let store = AnalysisStore::open(&analysis_path)?;
        let mut run = store.restore(run)?;
        let result = crate::AnalysisResult { id: "test".into(), turn_number: 0,
            current_player: crate::Colour::Black, score_lead: 1.0, win_rate: 0.5,
            visits: 10, candidates: Vec::new(), is_during_search: false, warnings: Vec::new() };
        store.save_position(&run, &result)?;
        run.results.push(result);
        drop(store);

        remove(&project, sources[0], Some(&analysis_path), true)?;
        assert!(AnalysisStore::open(&analysis_path)?.load(&run.run_id)?.results.len() == 1);
        remove(&project, sources[1], Some(&analysis_path), true)?;
        assert!(AnalysisStore::open(&analysis_path)?.load(&run.run_id).is_err());

        project.importer()?.import_record("Local", "1", "again", &record)?;
        let catalogue = GameCatalogue::open_project(&project)?;
        let game = catalogue.list(&GameListQuery::default())?.remove(0);
        let states = GameStore::open_project(&project)?.positions(game.game_id)?;
        let position = analysis_position_from_states(&states, states.len() - 1)?;
        assert!(AnalysisStore::open(&analysis_path)?.latest_for_position(&position, None)?.is_none());
        let report = personal_report::build(&project, &analysis_path)?;
        assert_eq!(report["pending"].as_array().unwrap().len(), 1);
        Ok(())
    }

    #[test]
    fn unchecked_removal_preserves_partial_analysis() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = ProjectManager::new().create("Personal", temp.path().join("project"))?;
        let record = crate::extract_main_variation(&crate::parse_collection(b"(;SZ[19]PB[A]PW[B];B[aa])")?)?;
        let game_id = match project.importer()?.import_record("Local", "1", "one", &record)? {
            crate::importer::ImportOutcome::Imported { game_id, .. } => game_id,
            _ => anyhow::bail!("expected import"),
        };
        let db = crate::database::open(&project.database_root())?;
        let source = db.query_row("SELECT id FROM game_sources", [], |row| row.get(0))?;
        drop(db);
        let states = project.game_store()?.positions(game_id)?;
        let position = analysis_position_from_states(&states, states.len() - 1)?;
        let request = AnalysisRequest { id: String::new(), board_size: position.board_size,
            rules: "japanese".into(), komi: 6.5, initial_stones: position.initial_stones.clone(),
            initial_player: position.initial_player, moves: position.moves.clone(), max_visits: 10 };
        let run = crate::game_analysis::prepare_with_provenance(request, "Game".into(), Provenance::default())?;
        let analysis_path = temp.path().join("game-analysis.sqlite3");
        let store = AnalysisStore::open(&analysis_path)?;
        let mut saved = store.restore(run)?;
        let result = crate::AnalysisResult { id: "test".into(), turn_number: 0,
            current_player: crate::Colour::Black, score_lead: 1.0, win_rate: 0.5,
            visits: 10, candidates: Vec::new(), is_during_search: false, warnings: Vec::new() };
        store.save_position(&saved, &result)?;
        saved.results.push(result);
        drop(store);
        remove(&project, source, None, false)?;
        assert_eq!(AnalysisStore::open(&analysis_path)?.load(&saved.run_id)?.results.len(), 1);
        Ok(())
    }
}
