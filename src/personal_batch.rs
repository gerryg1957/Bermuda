//! Durable sequential queue. Position checkpoints stay in the existing analysis store.
use std::{path::Path, sync::atomic::{AtomicBool, Ordering}};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use crate::{AnalysisRequest, KataGoConfiguration, analysis_position_from_states,
    game_analysis::{self, AnalysisStore, GameAnalysis}, project::Project};

#[derive(Clone, Serialize, Deserialize)]
pub struct Batch {
    pub jobs: Vec<GameAnalysis>,
    pub completed: usize,
}

fn queue_path(project: &Project) -> std::path::PathBuf {
    project.cache_path().join("personal-analysis-queue.sqlite3")
}

fn connection(project: &Project) -> Result<Connection> {
    std::fs::create_dir_all(project.cache_path())?;
    let db = Connection::open(queue_path(project))?;
    db.execute_batch("PRAGMA synchronous=FULL;
        CREATE TABLE IF NOT EXISTS queue (id INTEGER PRIMARY KEY CHECK(id=1), manifest TEXT NOT NULL);")?;
    Ok(db)
}

pub fn load(project: &Project) -> Result<Option<Batch>> {
    project.game_store()?.recover_removals().context("A previous removal needs cleanup before resuming analysis")?;
    if !queue_path(project).try_exists()? { return Ok(None); }
    read_batch(&connection(project)?)
}

fn read_batch(db: &Connection) -> Result<Option<Batch>> {
    let text: Option<String> = db.query_row("SELECT manifest FROM queue WHERE id=1", [], |r| r.get(0)).optional()?;
    let batch: Option<Batch> = text.map(|s| serde_json::from_str(&s)).transpose()?;
    if let Some(batch) = &batch { ensure!(batch.completed <= batch.jobs.len(), "Invalid queue checkpoint"); }
    Ok(batch)
}

fn save(project: &Project, batch: &Batch) -> Result<()> {
    connection(project)?.execute("INSERT OR REPLACE INTO queue VALUES (1,?1)", [serde_json::to_string(batch)?])?;
    Ok(())
}

pub fn clear(project: &Project) -> Result<()> {
    connection(project)?.execute("DELETE FROM queue WHERE id=1", [])?;
    Ok(())
}

/// Remove a deleted game's queued work without disturbing other saved jobs.
/// This also applies when analysis is being preserved: a paused queue must not
/// later analyse a game that is no longer in My games.
pub fn remove_game(project: &Project, position: &crate::katago::AnalysisPosition) -> Result<()> {
    edit_queue(project, true, |job| Ok(job.focus_turn.is_none()
        && job.request.board_size == position.board_size
        && job.request.initial_player == position.initial_player
        && job.request.initial_stones == position.initial_stones
        && job.request.moves == position.moves)).map(|_| ())
}

/// Use the request itself so older paused manifests without provenance work too.
pub(crate) fn prune_game(project: &Project, hash: &[u8; 32], apply: bool) -> Result<bool> {
    edit_queue(project, apply, |job| Ok(job.focus_turn.is_none()
        && crate::canonical_hash_for_analysis(&job.request)? == *hash))
}

fn edit_queue(project: &Project, apply: bool, matches: impl Fn(&GameAnalysis) -> Result<bool>) -> Result<bool> {
    if !queue_path(project).try_exists()? { return Ok(false); }
    let mut db = connection(project)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let Some(mut batch) = read_batch(&tx)? else { return Ok(false); };
    let old_len = batch.jobs.len();
    let old_completed = batch.completed;
    let mut completed = 0;
    let mut jobs = Vec::with_capacity(batch.jobs.len());
    for (index, job) in batch.jobs.into_iter().enumerate() {
        if !matches(&job)? {
            if index < old_completed { completed += 1; }
            jobs.push(job);
        }
    }
    if jobs.len() == old_len { return Ok(false); }
    if !apply { return Ok(true); }
    batch.jobs = jobs;
    batch.completed = completed;
    let changed = if batch.jobs.is_empty() {
        tx.execute("DELETE FROM queue WHERE id=1", [])?
    } else {
        tx.execute("UPDATE queue SET manifest=?1 WHERE id=1", [serde_json::to_string(&batch)?])?
    };
    ensure!(changed == 1, "Paused queue was not updated");
    tx.commit()?;
    Ok(true)
}

pub fn summary(project: &Project) -> Result<Value> {
    Ok(match load(project)? {
        Some(batch) if batch.completed < batch.jobs.len() => {
            let job = &batch.jobs[batch.completed];
            json!({"remaining": batch.jobs.len()-batch.completed, "total": batch.jobs.len(),
                "completed": batch.completed, "visits": job.request.max_visits, "rules": job.request.rules})
        }
        _ => json!({"remaining": 0}),
    })
}

/// Snapshot the pending and partial games from this report, in game-date order.
/// Completed reports are not automatically reanalysed with new settings.
pub fn create(project: &Project, analysis: &Path, config: &KataGoConfiguration,
    visits: u64, rules: &str, fallback_komi: f64, stop: &AtomicBool) -> Result<Batch> {
    create_selected(project, analysis, config, visits, rules, fallback_komi, stop, &[])
}

pub fn create_selected(project: &Project, analysis: &Path, config: &KataGoConfiguration,
    visits: u64, rules: &str, fallback_komi: f64, stop: &AtomicBool, selected: &[i64]) -> Result<Batch> {
    create_selected_with_limit(project, analysis, config, visits, rules, fallback_komi, stop, selected, 20)
}

pub fn create_selected_with_limit(project: &Project, analysis: &Path, config: &KataGoConfiguration,
    visits: u64, rules: &str, fallback_komi: f64, stop: &AtomicBool, selected: &[i64], limit: usize) -> Result<Batch> {
    ensure!((10..=100_000).contains(&visits) && fallback_komi.is_finite(), "Invalid analysis settings");
    ensure!(["japanese", "chinese", "aga", "tromp-taylor"].contains(&rules), "Select analysis rules");
    ensure!(load(project)?.is_none_or(|b| b.completed == b.jobs.len()), "Resume or clear the saved queue first");
    let entries = crate::personal_report::identified_game_ids(project, selected, limit)?;
    ensure!(!entries.is_empty(), "No identified games in this selection");
    let catalogue = project.catalogue()?;
    let store = project.game_store()?;
    let mut jobs: Vec<GameAnalysis> = Vec::new();
    for id in entries {
        ensure!(!stop.load(Ordering::Relaxed), "Queue preparation paused; no results lost");
        let states = store.positions(id)?;
        let position = analysis_position_from_states(&states, states.len().saturating_sub(1))?;
        let original_sgf_path = store.original_sgf_path(id)?
            .map(|path| path.to_string_lossy().into_owned());
        let game = catalogue.get(id)?;
        let request = AnalysisRequest { id: String::new(), board_size: position.board_size,
            rules: rules.into(), komi: game.komi.map(f64::from).unwrap_or(fallback_komi), initial_stones: position.initial_stones,
            initial_player: position.initial_player, moves: position.moves, max_visits: visits };
        let title = format!("{} — {}", game.black_player_display.as_deref().unwrap_or("Black"), game.white_player_display.as_deref().unwrap_or("White"));
        let mut run = if let Some(first) = jobs.first() {
            game_analysis::prepare_with_provenance(request, title, first.provenance.clone())?
        } else { game_analysis::prepare(request, title, config, stop)? };
        run.provenance.origin.catalogue = Some(game_analysis::CatalogueReference {
            project_path: project.root().to_string_lossy().into_owned(),
            game_id: id,
        });
        run.provenance.origin.original_sgf_path = original_sgf_path;
        jobs.push(run);
    }
    if analysis.is_file() { game_analysis::AnalysisStore::open(analysis)?.exclude_completed(&mut jobs, config, stop)?; }
    ensure!(!jobs.is_empty(), "All selected games already have complete analysis at these settings");
    let batch = Batch { jobs, completed: 0 };
    save(project, &batch)?;
    Ok(batch)
}

/// The engine to resume a queue with: the local files it was created with,
/// or the current remote engine (`current`), wherever its program now is.
pub fn configuration(batch: &Batch, working: &Path, current: Option<&KataGoConfiguration>) -> Result<KataGoConfiguration> {
    let run = batch.jobs.get(batch.completed).context("Queue already complete")?;
    game_analysis::configuration_for_run(&run.provenance, current, working).with_context(|| format!(
        "This queue was created with the remote engine \"{}\". Choose it in Set up KataGo to resume, or clear the queue.",
        run.provenance.remote.as_ref().map(|remote| remote.name.as_str()).unwrap_or_default()))
}

/// The queue advances only after the last position is saved. Replaying a queue
/// checkpoint after a crash simply restores the already-complete analysis run.
/// `waiting` hears (game index, games, what the engine is doing) while it is slow.
pub fn run(project: &Project, mut batch: Batch, analysis: &Path, config: &KataGoConfiguration,
    stop: &AtomicBool, mut progress: impl FnMut(usize, usize, &GameAnalysis) -> bool,
    mut waiting: impl FnMut(usize, usize, &str)) -> Result<Batch> {
    if batch.completed == batch.jobs.len() { return Ok(batch); }
    // A caller can hold a paused batch across a removal. Never run it or
    // checkpoint it over the corrected manifest.
    ensure!(load(project)?.is_some_and(|current| current.completed == batch.completed
        && current.jobs.iter().map(|job| &job.run_id).eq(batch.jobs.iter().map(|job| &job.run_id))),
        "The saved queue changed. Reload it before resuming analysis");
    let remote = config.remote_name().is_some();
    if !remote {
        let first = &batch.jobs[batch.completed];
        let checked = game_analysis::prepare(first.request.clone(), first.title.clone(), config, stop)?;
        ensure!(checked.run_id == first.run_id,
            "Engine files changed since this queue was created. Restore them, or clear the queue and start again; saved analysis is retained");
    }
    let store = AnalysisStore::open(analysis)?;
    while batch.completed < batch.jobs.len() && !stop.load(Ordering::Relaxed) {
        let index = batch.completed;
        let total = batch.jobs.len();
        let job = &batch.jobs[index];
        let mut waiting = |status: &str| waiting(index, total, status);
        // A remote engine is identified afresh for each game: it may have changed.
        let engine = if remote && job.provenance.incomplete_remote() {
            let (fresh, engine) = store.start_fresh(job, config, stop, &mut waiting)?;
            // Persist the actual session ID before any position can be saved.
            batch.jobs[index] = fresh;
            save(project, &batch)?;
            engine
        } else if remote {
            let (checked, engine) = game_analysis::identify_run(job.request.clone(), job.title.clone(), config, stop, job.focus_turn, &mut waiting)?;
            ensure!(!checked.provenance.incomplete_remote(),
                "Incomplete remote identity. Cannot verify this queue. Saved results are kept.");
            ensure!(checked.run_id == job.run_id,
                "The remote engine has changed since this queue was created ({}). Clear the queue to continue with the new engine; saved analysis is kept.",
                job.provenance.engine_change(&checked.provenance));
            engine
        } else { None };
        let finished = game_analysis::analyse_game_with(batch.jobs[index].clone(), engine, config, &store, stop,
            |run, _| {
                let keep_going = progress(index, total, run);
                if !keep_going { stop.store(true, Ordering::Relaxed); }
                keep_going
            }, &mut waiting)?;
        if !finished.complete() { break; }
        batch.completed += 1;
        save(project, &batch)?;
    }
    Ok(batch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnalysisResult, Colour};

    #[test]
    fn removing_game_from_paused_queue_keeps_other_jobs_and_saved_results() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("project"))?;
        for (index, sgf) in [
            "(;SZ[19]PB[me]PW[one];B[aa];W[bb])",
            "(;SZ[19]PB[me]PW[two];B[cc];W[dd])",
        ].iter().enumerate() {
            let record = crate::extract_main_variation(&crate::parse_collection(sgf.as_bytes())?)?;
            project.importer()?.import_record("Test", "1", &format!("game-{index}"), &record)?;
        }
        let db = crate::database::open(&project.database_root())?;
        let source: i64 = db.query_row("SELECT id FROM sources WHERE name='Test'", [], |row| row.get(0))?;
        drop(db);
        project.player_directory()?.save_my_names(None, "Me", &[(source, "me".into())])?;
        let executable = temp.path().join("engine");
        let network = temp.path().join("network");
        let config_file = temp.path().join("config");
        for path in [&executable, &network, &config_file] { std::fs::write(path, "fixture")?; }
        let config = KataGoConfiguration::new(&executable, &network, &config_file, temp.path());
        let analysis = temp.path().join("analysis.sqlite3");
        let batch = create(&project, &analysis, &config, 10, "japanese", 6.5, &AtomicBool::new(false))?;
        assert_eq!(batch.jobs.len(), 2);
        let removed = &batch.jobs[0];
        let target = crate::katago::AnalysisPosition {
            board_size: removed.request.board_size, initial_stones: removed.request.initial_stones.clone(),
            initial_player: removed.request.initial_player, moves: removed.request.moves.clone(),
            current_player: removed.request.initial_player,
        };
        remove_game(&project, &target)?;
        let saved = load(&project)?.context("remaining queue")?;
        assert_eq!(saved.jobs.len(), 1);
        assert_eq!(saved.completed, 0);
        assert_ne!(saved.jobs[0].request.moves, target.moves);
        let error = run(&project, batch, &analysis, &config, &AtomicBool::new(true),
            |_, _, _| true, |_, _, _| {}).err().context("stale batch should fail")?;
        assert!(error.to_string().contains("saved queue changed"));
        Ok(())
    }

    #[test]
    fn durable_queue_resumes_checkpoints_and_rejects_changed_engine_files() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("project"))?;
        for (index, sgf) in [
            "(;SZ[19]PB[me_online]PW[other]KM[7.5]DT[2026-10-29];B[aa];W[bb])",
            "(;SZ[19]PB[other]PW[me_online]DT[2026-10-28];B[cc];W[dd])",
        ].iter().enumerate() {
            let record = crate::extract_main_variation(&crate::parse_collection(sgf.as_bytes())?)?;
            project.importer()?.import_record("Test", "1", &format!("game-{index}"), &record)?;
        }
        let db = crate::database::open(&project.database_root())?;
        let source: i64 = db.query_row("SELECT id FROM sources WHERE name='Test'", [], |r| r.get(0))?;
        drop(db);
        project.player_directory()?.save_my_names(None, "Me", &[(source, "me_online".into())])?;
        let executable = temp.path().join("engine");
        let network = temp.path().join("network");
        let config_file = temp.path().join("config");
        for path in [&executable, &network, &config_file] { std::fs::write(path, "fixture")?; }
        let config = KataGoConfiguration::new(&executable, &network, &config_file, temp.path());
        let analysis = temp.path().join("analysis.sqlite3");
        let stop = AtomicBool::new(false);
        let report = crate::personal_report::build(&project, &analysis)?;
        let selected_id = report["pending"][1]["game_id"].as_i64().unwrap();
        let selected = create_selected(&project, &analysis, &config, 10, "japanese", 6.5, &stop, &[selected_id])?;
        assert_eq!(selected.jobs.len(), 1);
        assert_eq!(selected.jobs[0].request.komi, 6.5);
        assert_eq!(selected.jobs[0].provenance.origin.catalogue.as_ref().unwrap().project_path,
            project.root().to_string_lossy());
        assert_eq!(selected.jobs[0].provenance.origin.catalogue.as_ref().unwrap().game_id, selected_id);
        assert_eq!(selected.jobs[0].provenance.origin.canonical_game_hash.as_deref(),
            Some(crate::canonical_hash_hex_for_analysis(&selected.jobs[0].request)?.as_str()));
        assert!(create_selected(&project, &analysis, &config, 10, "japanese", 6.5, &stop, &[selected_id]).is_err());
        clear(&project)?;
        let batch = create(&project, &analysis, &config, 200, "japanese", 6.5, &stop)?;
        assert_eq!(batch.jobs.len(), 2);
        assert_eq!(batch.jobs[0].request.komi, 7.5);
        assert_eq!(batch.jobs[1].request.komi, 6.5);
        for job in &batch.jobs {
            assert_eq!(job.provenance.origin.catalogue.as_ref().unwrap().project_path,
                project.root().to_string_lossy());
            assert_eq!(job.provenance.origin.canonical_game_hash.as_deref(),
                Some(crate::canonical_hash_hex_for_analysis(&job.request)?.as_str()));
        }
        assert_eq!(summary(&project)?["remaining"], 2);
        assert!(create(&project, &analysis, &config, 200, "japanese", 6.5, &stop).is_err());
        let store = AnalysisStore::open(&analysis)?;
        let first = store.restore(batch.jobs[0].clone())?;
        let result = |run: &GameAnalysis, turn: usize| AnalysisResult {
            missing_preferences: Default::default(), id: "test".into(), turn_number: turn as u32,
            current_player: run.request.moves.get(turn).map(|m| m.colour)
                .unwrap_or(Colour::Black), score_lead: 0.0, win_rate: 0.5,
            visits: 10, candidates: vec![], is_during_search: false, warnings: vec![],
        };
        store.save_position(&first, &result(&first, 0))?;
        // Stop at the first progress callback, before any engine process starts.
        let paused = run(&project, load(&project)?.unwrap(), &analysis, &config, &stop, |_,_,r| {
            assert_eq!(r.results.len(), 1);
            false
        }, |_,_,_| {})?;
        assert_eq!(paused.completed, 0);
        assert_eq!(load(&project)?.unwrap().completed, 0);
        stop.store(false, Ordering::Relaxed);
        std::fs::write(&network, "changed")?;
        assert!(run(&project, paused.clone(), &analysis, &config, &stop, |_,_,_| true, |_,_,_| {}).is_err());
        assert_eq!(store.load(&first.run_id)?.results.len(), 1);
        std::fs::write(&network, "fixture")?;
        // Simulate a crash after position commits but before the queue advances.
        for job in &batch.jobs {
            let mut saved = store.restore(job.clone())?;
            while !saved.complete() {
                let next = result(&saved, saved.results.len());
                store.save_position(&saved, &next)?;
                saved.results.push(next);
            }
        }
        let complete = run(&project, load(&project)?.unwrap(), &analysis, &config, &stop, |_,_,_| true, |_,_,_| {})?;
        assert_eq!(complete.completed, 2);
        assert_eq!(summary(&project)?["remaining"], 0);
        clear(&project)?;
        assert!(load(&project)?.is_none());
        assert!(store.load(&first.run_id)?.complete());
        assert!(create(&project, &analysis, &config, 200, "japanese", 6.5, &stop).is_err());
        let deeper = create(&project, &analysis, &config, 1024, "japanese", 6.5, &stop)?;
        assert_eq!(deeper.jobs.len(), 2);
        assert!(deeper.jobs.iter().all(|job| job.request.max_visits == 1024));
        assert!(create(&project, &analysis, &config, 200, "japanese", 6.5, &stop).is_err());
        assert_eq!(load(&project)?.unwrap().jobs[0].run_id, deeper.jobs[0].run_id);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn remote_queue_resumes_with_a_moved_program_and_refuses_a_changed_engine() -> Result<()> {
        use crate::game_analysis::tests::{remote_fixture, reported, set_answer};
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("project"))?;
        for (index, sgf) in [
            "(;SZ[19]PB[me_online]PW[other]KM[7.5]DT[2026-10-29];B[aa];W[bb])",
            "(;SZ[19]PB[other]PW[me_online]DT[2026-10-28];B[cc];W[dd])",
        ].iter().enumerate() {
            let record = crate::extract_main_variation(&crate::parse_collection(sgf.as_bytes())?)?;
            project.importer()?.import_record("Test", "1", &format!("game-{index}"), &record)?;
        }
        let db = crate::database::open(&project.database_root())?;
        let source: i64 = db.query_row("SELECT id FROM sources WHERE name='Test'", [], |r| r.get(0))?;
        drop(db);
        project.player_directory()?.save_my_names(None, "Me", &[(source, "me_online".into())])?;
        let analysis = temp.path().join("analysis.sqlite3");
        let stop = AtomicBool::new(false);
        let config = remote_fixture(temp.path(), "forwarder", "cloud", reported("1.18.1", "net", "cfg", "f", "r1"));
        let batch = create(&project, &analysis, &config, 10, "japanese", 6.5, &stop)?;
        assert_eq!(batch.jobs.len(), 2);
        assert!(batch.jobs.iter().all(|job| job.provenance.remote.is_some()));
        // Resuming needs the current remote engine; its program may have moved.
        let error = configuration(&batch, temp.path(), None).err().unwrap();
        assert_eq!(error.to_string(), "This queue was created with the remote engine \"cloud\". Choose it in Set up KataGo to resume, or clear the queue.");
        let local = KataGoConfiguration::new("/k", "/n", "/c", temp.path());
        assert!(configuration(&batch, temp.path(), Some(&local)).is_err());
        let moved = remote_fixture(temp.path(), "moved-forwarder", "cloud", reported("1.18.1", "net", "cfg", "f2", "r2"));
        assert_eq!(configuration(&batch, temp.path(), Some(&moved))?, moved);
        // Pause during the first game, then resume with the moved program.
        let paused = run(&project, batch, &analysis, &moved, &stop, |_, _, r| r.results.is_empty(), |_, _, _| {})?;
        assert_eq!(paused.completed, 0);
        let store = AnalysisStore::open(&analysis)?;
        // A second full reply may already have arrived when Pause is observed.
        let saved = store.load(&paused.jobs[0].run_id)?.results.len();
        assert!((1..=2).contains(&saved));
        stop.store(false, Ordering::Relaxed);
        set_answer(temp.path(), reported("1.18.1", "net", "", "f2", "r2"));
        let error = run(&project, paused.clone(), &analysis, &moved, &stop, |_, _, _| true, |_, _, _| {}).err().unwrap();
        assert!(error.to_string().contains("Incomplete remote identity"));
        // A different network is refused, and the saved position is kept.
        set_answer(temp.path(), reported("1.18.1", "other", "cfg", "f2", "r2"));
        let error = run(&project, paused.clone(), &analysis, &moved, &stop, |_, _, _| true, |_, _, _| {}).err().unwrap();
        assert_eq!(error.to_string(), "The remote engine has changed since this queue was created (network kata1-b18: SHA-256 net… → other…). Clear the queue to continue with the new engine; saved analysis is kept.");
        assert_eq!(store.load(&paused.jobs[0].run_id)?.results.len(), saved);
        set_answer(temp.path(), reported("1.18.1", "net", "cfg", "f2", "r2"));
        let complete = run(&project, paused, &analysis, &moved, &stop, |_, _, _| true, |_, _, _| {})?;
        assert_eq!(complete.completed, 2);
        assert!(complete.jobs.iter().all(|job| store.load(&job.run_id).unwrap().complete()));

        // A plain wrapper can start new games but cannot resume saved positions.
        set_answer(temp.path(), json!({"version":"1.18.1"}));
        let batch = create(&project, &analysis, &moved, 20, "japanese", 6.5, &stop)?;
        let paused = run(&project, batch, &analysis, &moved, &stop, |_, _, r| r.results.is_empty(), |_, _, _| {})?;
        stop.store(false, Ordering::Relaxed);
        let saved_id = &paused.jobs[0].run_id;
        assert_eq!(load(&project)?.unwrap().jobs[0].run_id, *saved_id);
        let saved = store.load(saved_id)?.results.len();
        assert!(saved > 0);
        let error = run(&project, paused.clone(), &analysis, &moved, &stop, |_, _, _| true, |_, _, _| {}).err().unwrap();
        assert!(error.to_string().contains("Incomplete remote identity"));
        assert_eq!(store.load(saved_id)?.results.len(), saved);
        Ok(())
    }
}
