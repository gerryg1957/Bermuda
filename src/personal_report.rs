//! A bounded, read-only summary of saved evidence for the player's recent games.
use std::{collections::BTreeMap, path::Path};
use anyhow::Result;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use crate::{Colour, analysis_position_from_states, game_analysis::{AnalysisStore, GameAnalysis}, project::Project};

/// Original search before the move. Focused searches belong to other positions.
pub(crate) fn move_visits(
    entry: &mut Value,
    budget: u64,
    before: &crate::AnalysisResult,
    played: Option<&crate::AnalysisCandidate>,
) {
    entry["visit_budget"] = json!(budget);
    entry["root_visits"] = json!(before.visits);
    entry["best_candidate_visits"] = json!(before.preferred_candidate().map(|c| c.visits));
    entry["played_candidate_visits"] = json!(played.map(|c| c.visits));
}

pub(crate) fn settings_key(run: &GameAnalysis) -> Result<String> {
    // Keep the tuple shape used by Trends, grouping identified rebuilds by version.
    let (engine, network, config) = run.provenance.identity();
    let engine = run.provenance.katago_version.as_ref().filter(|v| !v.trim().is_empty()).unwrap_or(&engine);
    let config = run.provenance.analytical_sha256.as_ref().unwrap_or(&config);
    let mut key = json!([
        run.provenance.policy, &engine, &network, &config,
        &run.provenance.score_perspective, run.request.max_visits,
        &run.request.rules, run.request.komi, run.request.board_size,
    ]);
    // Historical snapshots can contain runs that cannot be compared.
    if run.provenance.incomplete_remote() {
        key.as_array_mut().unwrap().push(json!(run.run_id));
    }
    Ok(key.to_string())
}

/// Describe raw variation separately from compatibility and analytical grouping.
pub(crate) fn settings_summary<'a>(runs: impl Iterator<Item=&'a GameAnalysis>) -> Value {
    use std::collections::BTreeSet;
    let (mut visits, mut engines, mut networks, mut configs) =
        (BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for run in runs.filter(|run| run.complete()) {
        visits.insert(run.request.max_visits);
        let (engine, network, config) = run.provenance.identity();
        engines.insert((engine, &run.provenance.katago_version));
        networks.insert(network);
        configs.insert(config);
    }
    json!({"mixed": ([visits.len(), engines.len(), networks.len(), configs.len()].into_iter().any(|n| n > 1)),
        "visits": visits, "engines": engines.len(), "networks": networks.len(), "configs": configs.len()})
}

fn loss_bucket(loss: f64) -> usize {
    if loss < 1.0 { 0 } else if loss < 3.0 { 1 } else if loss < 5.0 { 2 } else { 3 }
}

/// Uses canonical games once, even when imported from several sources.
/// Conflicting colours (including self-play) are excluded rather than guessed.
pub fn build(project: &Project, analysis_path: &Path) -> Result<Value> {
    build_selected(project, analysis_path, &[])
}

/// An empty selection means the normal latest-20 report. Explicit IDs can include older games.
pub fn build_selected(project: &Project, analysis_path: &Path, selected: &[i64]) -> Result<Value> {
    build_selected_with_limit(project, analysis_path, selected, 20)
}

/// Zero selects all identified games. Explicit IDs take precedence over the limit.
pub fn build_selected_with_limit(project: &Project, analysis_path: &Path, selected: &[i64], limit: usize) -> Result<Value> {
    build_live(project, analysis_path, selected, limit, 10)
}

pub fn build_live(project: &Project, analysis_path: &Path, selected: &[i64], limit: usize, minimum: i32) -> Result<Value> {
    if project.player_directory()?.personal_player_id()?.is_none() {
        return Ok(json!({"needs_names": true}));
    }
    // Keep the two windows adjacent even when some games have no usable analysis.
    let compare = selected.is_empty() && limit > 0;
    let depth = if compare { limit.saturating_mul(2) } else { limit };
    let (rows, total, identified) = saved_evidence(project, analysis_path, selected, depth)?;
    let current = if compare { limit.min(rows.len()) } else { rows.len() };
    let (evidence, previous) = rows.split_at(current);
    let mut report = summarise(evidence, total, identified, false, Some(minimum))?;
    report["minimum_loss"] = json!(minimum);
    if compare && previous.len() == limit {
        let prior = previous.iter().filter_map(|(game, run)| {
            let run = run.as_ref().filter(|r| r.complete())?;
            let lapse = game_lapse(&run.decisions(), &game["colour"], minimum)?;
            Some((&game["game_id"], lapse))
        });
        report["previous_lapses"] = lapse_counts(previous.len(), prior);
    }
    // Live Trends can narrow the date range after loading. Preserve raw build
    // differences even when the reporting key groups equivalent rebuilds.
    for (_, run) in evidence {
        if let Some(run) = run.as_ref().filter(|r| r.complete()) {
            let (engine, network, config) = run.provenance.identity();
            report["run_settings"][&run.run_id] = json!([[engine, run.provenance.katago_version], network, config]);
        }
    }
    Ok(report)
}

/// Canonical My Games needing whole-game analysis for a selection. Partial runs
/// remain eligible so the batch worker can resume their saved positions.
pub fn outstanding_game_ids(project: &Project, analysis_path: &Path, selected: &[i64], limit: usize) -> Result<Vec<i64>> {
    let ids = identified_game_ids(project, selected, limit)?;
    if ids.is_empty() || !analysis_path.is_file() { return Ok(ids); }
    let game_store = project.game_store()?;
    let positions = ids.iter().map(|id| {
        let states = game_store.positions(*id)?;
        analysis_position_from_states(&states, states.len().saturating_sub(1))
    }).collect::<Result<Vec<_>>>()?;
    let catalogue = project.catalogue()?;
    let komis = ids.iter().map(|id| Ok(catalogue.get(*id)?.komi)).collect::<Result<Vec<_>>>()?;
    let coverage = AnalysisStore::coverage_with_komi(analysis_path, &positions, &komis)?;
    Ok(ids.into_iter().zip(coverage).filter_map(|(id, saved)|
        saved.filter(|run| run.completed >= run.total).is_none().then_some(id)
    ).collect())
}

/// Batch scope before matching the explicitly requested engine and settings.
pub fn identified_game_ids(project: &Project, selected: &[i64], limit: usize) -> Result<Vec<i64>> {
    let Some(me) = project.player_directory()?.personal_player_id()? else { return Ok(Vec::new()); };
    let db = Connection::open_with_flags(project.database_root().join("metadata.sqlite3"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let sql = "SELECT s.game_id FROM game_sources s JOIN game_metadata m ON m.game_source_id=s.id
        GROUP BY s.game_id
        HAVING MAX(COALESCE(m.black_player_id = ?1, 0)) + MAX(COALESCE(m.white_player_id = ?1, 0)) = 1
        ORDER BY MAX(COALESCE(m.played_date_sort, '')) DESC, s.game_id DESC";
    let mut query = db.prepare(sql)?;
    let mut rows = query.query([me])?;
    let mut ids = Vec::new();
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        if !selected.is_empty() {
            if selected.contains(&id) { ids.push(id); }
        } else if limit == 0 || ids.len() < limit {
            ids.push(id);
        }
    }
    drop(rows);
    drop(query);
    drop(db);
    Ok(ids)
}

/// Extract the pending and partial canonical game IDs from a report snapshot.
pub fn outstanding_ids_in_report(report: &Value) -> Vec<i64> {
    if report["needs_names"] == true { return Vec::new(); }
    let mut ids = report["pending"].as_array().into_iter().flatten()
        .filter(|game| game["saved_complete"] != true)
        .filter_map(|game| game["game_id"].as_i64()).collect::<Vec<_>>();
    for game in report["groups"].as_array().into_iter().flatten()
        .flat_map(|group| group["analysed"].as_array().into_iter().flatten()) {
        if game["complete"] == false {
            if let Some(id) = game["game_id"].as_i64() { ids.push(id); }
        }
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Shared saved personal-game evidence; no engine is started.
pub(crate) fn saved_evidence(project: &Project, analysis_path: &Path, selected: &[i64], limit: usize)
    -> Result<(Vec<(Value, Option<GameAnalysis>)>, i64, i64)> {
    let directory = project.player_directory()?;
    let Some(me) = directory.personal_player_id()? else {
        return Ok((Vec::new(), 0, 0));
    };
    let db = Connection::open_with_flags(project.database_root().join("metadata.sqlite3"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let total: i64 = db.query_row("SELECT COUNT(*) FROM games", [], |row| row.get(0))?;
    let sql = "SELECT s.game_id,
        MAX(COALESCE(m.black_player_id = ?1, 0)), MAX(COALESCE(m.white_player_id = ?1, 0)),
        MAX(COALESCE(m.played_date_sort, '')) AS played
        FROM game_sources s JOIN game_metadata m ON m.game_source_id=s.id
        GROUP BY s.game_id
        HAVING MAX(COALESCE(m.black_player_id = ?1, 0)) + MAX(COALESCE(m.white_player_id = ?1, 0)) = 1
        ORDER BY played DESC, s.game_id DESC";
    let mut query = db.prepare(sql)?;
    let mut rows = query.query([me])?;
    let mut games = Vec::new();
    let mut identified = 0;
    while let Some(row) = rows.next()? {
        identified += 1;
        if (selected.is_empty() && (limit == 0 || games.len() < limit)) || selected.contains(&row.get::<_, i64>(0)?) {
            games.push((row.get::<_, i64>(0)?, if row.get::<_, i64>(1)? == 1 { Colour::Black } else { Colour::White }));
        }
    }
    drop(rows);
    drop(query);
    drop(db);
    let catalogue = project.catalogue()?;
    let game_store = project.game_store()?;
    let mut positions = Vec::new();
    for (id, _) in &games {
        let states = game_store.positions(*id)?;
        positions.push(analysis_position_from_states(&states, states.len().saturating_sub(1))?);
    }
    let store = if analysis_path.is_file() { Some(AnalysisStore::open(analysis_path)?) } else { None };
    let rows = games.iter().map(|(id, _)| catalogue.get(*id)).collect::<Result<Vec<_>>>()?;
    let komis = rows.iter().map(|game| game.komi).collect::<Vec<_>>();
    let ids = match &store {
        Some(store) => store.select(&positions, &komis)?,
        None => vec![None; games.len()],
    };
    let mut evidence = Vec::new();
    for (((game_id, colour), coverage), game) in games.iter().zip(ids).zip(rows) {
        let title = format!("{} — {}", game.black_player_display.as_deref().unwrap_or("Black"), game.white_player_display.as_deref().unwrap_or("White"));
        let metadata = json!({
            "saved_complete": coverage.as_ref().is_some_and(|s| s.completed == s.total),
            "different": coverage.as_ref().is_some_and(|s| !s.included),
            "version_changed": coverage.as_ref().is_some_and(|s| s.version_changed),
            "game_id": game_id, "title": title, "date": game.game_date,
            "colour": colour, "result": game.result, "black_rank": game.black_rank, "white_rank": game.white_rank});
        let run = coverage.filter(|s| s.included)
            .map(|s| store.as_ref().expect("saved ID requires store").load(&s.run_id)).transpose()?;
        evidence.push((metadata, run));
    }
    Ok((evidence, total, identified))
}

// None is missing evidence. A game with assessed moves below the threshold
// is a measured negative, even if every personal move gained points.
fn game_lapse(decisions: &[Value], colour: &Value, minimum: i32) -> Option<bool> {
    let mut assessed = false;
    for decision in decisions {
        if decision["player"] != *colour || !decision["estimated_loss"].as_f64().is_some_and(f64::is_finite) {
            continue;
        }
        assessed = true;
        if crate::horrors::qualifying_loss(decision, colour, f64::from(minimum), false).is_some() {
            return Some(true);
        }
    }
    assessed.then_some(false)
}

fn lapse_counts<'a>(selected: usize, games: impl Iterator<Item = (&'a Value, bool)>) -> Value {
    let mut eligible = 0;
    let mut ids = Vec::new();
    for (id, lapse) in games {
        eligible += 1;
        if lapse { ids.push(id); }
    }
    json!({"selected":selected, "eligible":eligible, "count":ids.len(), "game_ids":ids})
}

/// Weekly summaries use each game's recorded komi but pool their loss buckets,
/// just like live trends. All other provenance fields must still match.
pub(crate) fn comparable_settings_key(run: &crate::game_analysis::GameAnalysis) -> Result<String> {
    let mut parts: Value = serde_json::from_str(&settings_key(run)?)?;
    parts[7] = Value::Null;
    Ok(parts.to_string())
}

pub(crate) fn summarise_with_komi_pooling(evidence: &[(Value, Option<GameAnalysis>)], total: i64, identified: i64, pool_komi: bool) -> Result<Value> {
    summarise(evidence, total, identified, pool_komi, None)
}

fn summarise(evidence: &[(Value, Option<GameAnalysis>)], total: i64, identified: i64, pool_komi: bool, minimum: Option<i32>) -> Result<Value> {
    let mut complete = 0;
    let mut partial = 0;
    let mut lapses = Vec::new();
    let mut groups: BTreeMap<String, Value> = BTreeMap::new();
    let mut pending = Vec::new();
    for (game, run) in evidence {
        let game_id = &game["game_id"];
        let colour = &game["colour"];
        let title = &game["title"];
        let Some(run) = run else { pending.push(game.clone()); continue; };
        let run_id = &run.run_id;
        if run.complete() { complete += 1; } else { partial += 1; }
        let key = if pool_komi { comparable_settings_key(run)? } else { settings_key(run)? };
        let group = groups.entry(key.clone()).or_insert_with(|| json!({
            "key": key,
            "visits": run.request.max_visits, "rules": run.request.rules,
            "komi": run.request.komi, "board_size": run.request.board_size,
            "games": 0, "decisions": 0, "buckets": [0,0,0,0], "examples": [], "win_examples": [], "analysed": []
        }));
        if pool_komi && group["komi"] != json!(run.request.komi) { group["komi"] = json!("varies by game"); }
        if run.complete() { group["games"] = json!(group["games"].as_u64().unwrap() + 1); }
        group["analysed"].as_array_mut().unwrap().push(json!({
            "game_id": game_id, "run_id": run_id, "title": title, "date": game["date"],
            "colour": colour, "result": game["result"], "complete": run.complete(), "positions": run.results.len(), "total": run.total()
        }));
        if !run.complete() { continue; }
        let decisions = run.decisions();
        let lapse = minimum.and_then(|points| game_lapse(&decisions, colour, points));
        let mut game_buckets = [0u64; 4];
        for decision in decisions {
            if decision["player"] != json!(colour) { continue; }
            let Some(loss) = decision["estimated_loss"].as_f64().filter(|v| v.is_finite()) else { continue; };
            group["decisions"] = json!(group["decisions"].as_u64().unwrap() + 1);
            let bucket = loss_bucket(loss);
            game_buckets[bucket] += 1;
            group["buckets"][bucket] = json!(group["buckets"][bucket].as_u64().unwrap() + 1);
            let mut example = decision.clone();
            example["game_id"] = json!(game_id);
            example["run_id"] = json!(run_id);
            example["title"] = json!(title);
            example["date"] = json!(game["date"]);
            example["result"] = json!(game["result"]);
            example["colour"] = json!(colour);
            example["loss"] = json!(loss);
            for (list, key, threshold) in [("examples", "loss", 1.0), ("win_examples", "win_loss", 5.0)] {
                if example[key].as_f64().unwrap_or(0.0) >= threshold {
                    let examples = group[list].as_array_mut().unwrap();
                    examples.push(example.clone());
                    examples.sort_by(|a,b| b[key].as_f64().unwrap().total_cmp(&a[key].as_f64().unwrap())
                        .then_with(|| a["move"].as_u64().cmp(&b["move"].as_u64())));
                    examples.truncate(20);
                }
            }
        }
        let game_summary = group["analysed"].as_array_mut().unwrap().last_mut().unwrap();
        if let Some(lapse) = lapse {
            lapses.push((game_id, lapse));
            game_summary["lapse"] = json!(lapse);
        }
        game_summary["buckets"] = json!(game_buckets);
        game_summary["decisions"] = json!(game_buckets.iter().sum::<u64>());
    }
    let mut report = json!({"settings": settings_summary(evidence.iter().filter_map(|(_, run)| run.as_ref())), "needs_names": false, "total": total, "identified": identified,
        "selected": evidence.len(), "complete": complete, "partial": partial,
        "pending": pending, "groups": groups.into_values().collect::<Vec<_>>() });
    if minimum.is_some() {
        report["lapses"] = lapse_counts(evidence.len(), lapses.into_iter());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnalysisRequest, AnalysisResult, game_analysis::Provenance};

    #[test]
    fn lapse_requires_an_assessed_personal_move() {
        let me = json!("Black");
        let mut decisions = vec![
            json!({"player":"White", "move":2, "estimated_loss":15.0}),
            json!({"player":"Black", "move":3, "estimated_loss":null}),
        ];
        assert_eq!(game_lapse(&decisions, &me, 10), None);
        decisions.push(json!({"player":"Black", "move":5, "estimated_loss":-1.0}));
        assert_eq!(game_lapse(&decisions, &me, 10), Some(false));
    }

    #[test]
    fn explicit_selection_includes_old_games_and_ignores_unmatched_ids() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("project"))?;
        let mut ids = Vec::new();
        for n in 0..22u8 {
            let sgf = format!("(;SZ[19]PB[me]PW[other]DT[2026-10-{:02}];B[{}{}])", n+1, (b'a'+n/19) as char, (b'a'+n%19) as char);
            let record = crate::extract_main_variation(&crate::parse_collection(sgf.as_bytes())?)?;
            let outcome = project.importer()?.import_record("Test", "1", &n.to_string(), &record)?;
            if let crate::importer::ImportOutcome::Imported { game_id, .. } = outcome { ids.push(game_id); }
        }
        let db = crate::database::open(&project.database_root())?;
        let source: i64 = db.query_row("SELECT id FROM sources WHERE name='Test'", [], |r| r.get(0))?;
        drop(db);
        project.player_directory()?.save_my_names(None, "Me", &[(source, "me".into())])?;
        let path = temp.path().join("analysis.sqlite3");
        assert_eq!(build(&project, &path)?["selected"], 20);
        assert_eq!(build_selected_with_limit(&project, &path, &[], 5)?["selected"], 5);
        assert_eq!(build_selected_with_limit(&project, &path, &[], 50)?["selected"], 22);
        assert_eq!(build_selected_with_limit(&project, &path, &[], 0)?["selected"], 22);
        let first_pending = outstanding_game_ids(&project, &path, &[], 0)?;
        assert_eq!(first_pending.len(), 22);
        assert!(first_pending.contains(&ids[0]));
        let latest_only = outstanding_game_ids(&project, &path, &[], 20)?;
        assert_eq!(latest_only.len(), 20);
        assert!(!latest_only.contains(&ids[0]));
        // A later import must not replace earlier outstanding games.
        let later = crate::extract_main_variation(&crate::parse_collection(
            b"(;SZ[19]PB[me]PW[other]DT[2026-11-23];B[pp])")?)?;
        let later_id = match project.importer()?.import_record("Test", "1", "later", &later)? {
            crate::importer::ImportOutcome::Imported { game_id, .. } => game_id,
            _ => panic!("fixture should be a new canonical game"),
        };
        let after_later_import = outstanding_game_ids(&project, &path, &[], 0)?;
        assert_eq!(after_later_import.len(), 23);
        assert!(first_pending.iter().all(|id| after_later_import.contains(id)));
        assert!(after_later_import.contains(&later_id));
        assert_eq!(build_selected_with_limit(&project, &path, &[ids[0], ids[1]], 1)?["selected"], 2);
        let selected = build_selected(&project, &path, &[ids[0], ids[0], -1])?;
        assert_eq!(selected["selected"], 1);
        assert_eq!(selected["pending"][0]["game_id"], ids[0]);
        assert!(!path.exists());
        Ok(())
    }

    #[test]
    fn report_reuses_saved_results_deduplicates_games_and_only_counts_me() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("project"))?;
        let path = temp.path().join("analysis.sqlite3");
        assert_eq!(build(&project, &path)?["needs_names"], true);
        let record = crate::extract_main_variation(&crate::parse_collection(
            b"(;SZ[19]PB[my_online_name]PW[opponent]DT[2026-10-28];B[aa];W[bb])")?)?;
        let mut importer = project.importer()?;
        importer.import_record("Test", "1", "one", &record)?;
        importer.import_record("Test", "1", "duplicate", &record)?;
        drop(importer);
        let db = crate::database::open(&project.database_root())?;
        let source: i64 = db.query_row("SELECT id FROM sources WHERE name='Test'", [], |r| r.get(0))?;
        let game_id: i64 = db.query_row("SELECT id FROM games", [], |r| r.get(0))?;
        drop(db);
        let directory = project.player_directory()?;
        let me = directory.save_my_names(None, "Me", &[(source, "my_online_name".into())])?;
        let before = build(&project, &path)?;
        assert_eq!(before["selected"], 1);
        assert_eq!(before["pending"].as_array().unwrap().len(), 1);
        assert!(!path.exists()); // Viewing a report never starts or creates an analysis.
        let states = project.game_store()?.positions(game_id)?;
        let position = analysis_position_from_states(&states, states.len()-1)?;
        let store = AnalysisStore::open(&path)?;
        let mut run = store.restore(GameAnalysis {
            run_id: "test-run".into(), title: "Test".into(), focus_turn: None,
            request: AnalysisRequest { id: "test".into(), board_size: position.board_size,
                initial_stones: position.initial_stones.clone(), initial_player: position.initial_player,
                moves: position.moves.clone(), rules: "japanese".into(), komi: 6.5, max_visits: 200 },
            provenance: Provenance { policy: 1, bermuda_version: "test".into(), executable: "missing".into(),
                engine_sha256: "engine".into(), network: "missing".into(), network_sha256: "network".into(),
                config: "missing".into(), config_sha256: "config".into(), score_perspective: "Black".into(), created_at: 1, ..Default::default() },
            results: vec![], refinements: vec![],
        })?;
        for (turn, score) in [0.0, -5.0, 1.0].into_iter().enumerate() {
            let result = AnalysisResult { missing_preferences: Default::default(), id: "test".into(), turn_number: turn as u32,
                current_player: if turn % 2 == 0 { Colour::Black } else { Colour::White },
                score_lead: score, win_rate: if turn == 0 { 0.7 } else { 0.5 }, visits: 10, candidates: vec![], is_during_search: false, warnings: vec![] };
            store.save_position(&run, &result)?;
            run.results.push(result);
            if turn == 1 {
                let partial = build(&project, &path)?;
                assert_eq!(partial["partial"], 1);
                assert_eq!(partial["groups"][0]["decisions"], 0);
                assert_eq!(outstanding_game_ids(&project, &path, &[], 0)?, vec![game_id]);
            }
        }
        let report = build(&project, &path)?;
        assert_eq!(report["complete"], 1);
        assert!(outstanding_game_ids(&project, &path, &[], 0)?.is_empty());
        assert_eq!(report["groups"][0]["decisions"], 1); // Opponent's 6-point loss is excluded.
        assert_eq!(report["groups"][0]["examples"][0]["loss"], 5.0);
        assert_eq!(report["groups"][0]["examples"][0]["move"], 1);
        assert_eq!(report["groups"][0]["win_examples"].as_array().unwrap().len(), 1);
        assert!((report["groups"][0]["win_examples"][0]["win_loss"].as_f64().unwrap() - 20.0).abs() < 1e-10);
        assert_eq!(report["groups"][0]["analysed"][0]["colour"], "Black");
        assert_eq!(report["groups"][0]["analysed"][0]["buckets"], json!([0,0,0,1]));
        assert_eq!(report["groups"][0]["analysed"][0]["decisions"], 1);
        // New imports appear on refresh without discarding the old saved result.
        let later = crate::extract_main_variation(&crate::parse_collection(
            b"(;SZ[19]PB[opponent]PW[my_online_name]DT[2026-10-29];B[cc];W[dd])")?)?;
        project.importer()?.import_record("Test", "1", "later", &later)?;
        let refreshed = build(&project, &path)?;
        assert_eq!(refreshed["selected"], 2);
        assert_eq!(refreshed["complete"], 1);
        assert_eq!(refreshed["pending"].as_array().unwrap().len(), 1);
        assert_eq!(outstanding_game_ids(&project, &path, &[], 0)?.len(), 1);
        let db = crate::database::open(&project.database_root())?;
        db.execute("UPDATE game_metadata SET black_player_id=NULL, white_player_id=?1
            WHERE game_source_id IN (SELECT id FROM game_sources WHERE game_id=?2)", rusqlite::params![me, game_id])?;
        assert_eq!(build(&project, &path)?["groups"][0]["examples"][0]["loss"], 6.0);
        db.execute("UPDATE game_metadata SET black_player_id=?1, white_player_id=NULL
            WHERE game_source_id IN (SELECT id FROM game_sources WHERE game_id=?2)", rusqlite::params![me, game_id])?;
        drop(db);
        let mut other_settings = run.clone();
        other_settings.request.max_visits = 100;
        assert_ne!(settings_key(&run)?, settings_key(&other_settings)?);
        // Saved reports group local runs by this key: it must not change.
        assert_eq!(settings_key(&run)?, r#"[1,"engine","network","config","Black",200,"japanese",6.5,19]"#);
        let mut remote = run.clone();
        remote.provenance.katago_version = Some("1.18.1".into());
        remote.provenance.remote = Some(crate::game_analysis::RemoteEngine { name: "cloud".into(), identity: None });
        let weak_key = settings_key(&remote)?;
        remote.run_id.push_str("-other");
        assert_ne!(settings_key(&remote)?, weak_key);
        // Linking both colours must not silently report both as the player.
        directory.save_my_names(Some(me), "Me", &[(source, "opponent".into())])?;
        assert_eq!(build(&project, &path)?["identified"], 0);
        Ok(())
    }
    #[test]
    fn estimated_gain_is_retained_in_low_loss_bucket() {
        assert_eq!([-2.0, 0.0, 0.99, 1.0, 2.99, 3.0, 4.99, 5.0].map(loss_bucket), [0,0,0,1,1,2,2,3]);
    }
}
