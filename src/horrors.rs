//! Personal study collection drawn solely from saved whole-game analysis.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path};
use crate::{project::Project, katago::AnalysisVertex};

#[derive(Default, Deserialize, Serialize)]
pub struct Options {
    pub from: String,
    pub to: String,
    pub limit: usize,
    pub by_win: bool,
    #[serde(default)]
    pub min_loss: f64,
    pub one_per_game: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub game_ids: Vec<i64>,
    pub hidden: Vec<String>,
}


pub fn vertex(v: &AnalysisVertex) -> String {
    match v {
        AnalysisVertex::Pass => "Pass".into(),
        AnalysisVertex::Point(p) => format!("{}{}", (if p.x < 8 { b'A'+p.x } else { b'B'+p.x }) as char, p.y+1),
    }
}

pub(crate) fn qualifying_loss(d: &Value, colour: &Value, minimum: f64, by_win: bool) -> Option<f64> {
    let loss = d["estimated_loss"].as_f64()?;
    let win = d["win_loss"].as_f64().unwrap_or(0.0);
    let positive = if by_win { win > 0.0 } else { loss > 0.0 };
    (d["player"] == *colour && d["move"].as_u64()? > 0 && loss.is_finite()
        && win.is_finite() && loss >= minimum && positive).then_some(loss)
}

pub fn build(project: &Project, analysis: &Path, options: &Options) -> Result<Value> {
    ensure!(options.from.is_empty() || crate::personal_snapshots::valid_trend_date(&options.from), "Enter a start date as YYYY-MM-DD");
    ensure!(options.to.is_empty() || crate::personal_snapshots::valid_trend_date(&options.to), "Enter an end date as YYYY-MM-DD");
    ensure!(options.from.is_empty() || options.to.is_empty() || options.from <= options.to, "Start date must not follow end date");
    ensure!(options.min_loss.is_finite() && options.min_loss >= 0.0, "Minimum loss must be a non-negative number");
    ensure!((1..=200).contains(&options.limit), "Choose between 1 and 200 positions");
    if project.player_directory()?.personal_player_id()?.is_none() {
        return Ok(json!({"needs_names":true,"entries":[]}));
    }
    let (evidence, _, _) = crate::personal_report::saved_evidence(project, analysis, &options.game_ids, 0)?;
    let mut different = 0;
    let mut entries = Vec::new();
    let (mut games, mut pending, mut partial, mut undated) = (0, 0, 0, 0);
    for (meta, run) in &evidence {
        let played = meta["date"].as_str().unwrap_or("");
        let dated = crate::personal_snapshots::valid_trend_date(played);
        if !dated { undated += 1; }
        if !options.from.is_empty() || !options.to.is_empty() {
            if !dated || (!options.from.is_empty() && played < options.from.as_str())
                || (!options.to.is_empty() && played > options.to.as_str()) { continue; }
        }
        games += 1;
        let Some(run) = run else { if meta["different"] == true { different += 1; } else { pending += 1; } continue; };
        if !run.complete() { partial += 1; continue; }
        // Older runs may lack provenance hashes, but still contain the full history.
        let game_hash = crate::canonical_hash_hex_for_analysis(&run.request)?;
        for d in run.decisions() {
            let Some(loss) = qualifying_loss(&d, &meta["colour"], options.min_loss, options.by_win) else { continue; };
            let turn = d["move"].as_u64().unwrap() as usize;
            // Legacy row-ID keys cannot identify the original game after ID reuse.
            let key = format!("canonical:{game_hash}:{turn}");
            if options.hidden.contains(&key) { continue; }
            let mut entry = meta.clone();
            for (k,v) in d.as_object().unwrap() { entry[k] = v.clone(); }
            entry["key"] = json!(key);
            entry["run_id"] = json!(run.run_id);
            entry["rules"] = json!(run.request.rules);
            entry["komi"] = json!(run.request.komi);
            entry["loss"] = json!(loss);
            entry["played"] = json!(vertex(&run.request.moves[turn-1].vertex));
            let before = run.results.iter().find(|r| r.turn_number as usize == turn-1)
                .expect("decisions require a preceding position");
            let played = before.candidates.iter().find(|c| c.vertex == run.request.moves[turn-1].vertex);
            crate::personal_report::move_visits(&mut entry, run.request.max_visits, before, played);
            let best = before.preferred_candidate().map(|c| c.vertex);
            entry["best"] = json!(best.as_ref().map(vertex));
            entry["best_vertex"] = json!(best);
            entries.push(entry);
        }
    }
    entries.sort_by(|a,b| {
        let metric = if options.by_win { "win_loss" } else { "loss" };
        b[metric].as_f64().unwrap().total_cmp(&a[metric].as_f64().unwrap())
            .then_with(|| a["game_id"].as_i64().cmp(&b["game_id"].as_i64()))
            .then_with(|| a["move"].as_u64().cmp(&b["move"].as_u64()))
    });
    let mut seen = HashSet::new();
    if options.one_per_game { entries.retain(|e| seen.insert(e["game_id"].as_i64().unwrap())); }
    let available = entries.len();
    entries.truncate(options.limit);
    let shown: HashSet<_> = entries.iter().filter_map(|e| e["run_id"].as_str()).collect();
    let settings = crate::personal_report::settings_summary(evidence.iter()
        .filter_map(|(_, run)| run.as_ref()).filter(|run| shown.contains(run.run_id.as_str())));
    let store = project.game_store()?;
    for entry in &mut entries {
        let states = store.positions(entry["game_id"].as_i64().unwrap())?;
        let turn = entry["move"].as_u64().unwrap() as usize;
        let board = &states.get(turn-1).ok_or_else(|| anyhow::anyhow!("Saved move is outside the game"))?.board;
        let mut svg = crate::snapshot_html::board_svg(board, None);
        let size = i32::from(board.size());
        let actual: AnalysisVertex = serde_json::from_value(entry["actual_move"].clone())?;
        let best: Option<AnalysisVertex> = serde_json::from_value(entry["best_vertex"].clone())?;
        let mut markers = String::new();
        if let Some(AnalysisVertex::Point(p)) = best {
            let (x,y) = (25+i32::from(p.x)*20,25+(size-1-i32::from(p.y))*20);
            markers += &format!(r##"<circle cx="{x}" cy="{y}" r="8" fill="#168d91"/><text x="{x}" y="{}" text-anchor="middle" fill="white" font-size="12">A</text>"##, y+4);
        }
        if let AnalysisVertex::Point(p) = actual {
            let (x,y) = (25+i32::from(p.x)*20,25+(size-1-i32::from(p.y))*20);
            markers += &format!(r##"<rect x="{}" y="{}" width="20" height="20" fill="none" stroke="#b8324a" stroke-width="3"/>"##,x-10,y-10);
        }
        svg = svg.replace("</svg>", &(markers + "</svg>"));
        entry["svg"] = json!(svg);
    }
    Ok(json!({"settings":settings,"entries":entries,"available":available,"games":games,"pending":pending,
        "partial":partial,"different":different,"undated":undated,"options":options}))
}

fn escape(s: &str) -> String {
    s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;")
}
pub fn html(report: &Value) -> String {
    let mut out = String::from(r#"<!doctype html><html><head><meta charset="utf-8"><title>Bermuda - Chamber of Horrors</title><style>body{font:16px sans-serif;max-width:950px;margin:30px auto;padding:20px}article{break-inside:avoid;border-top:1px solid #aaa;padding:20px 0}svg{width:380px;max-width:100%;display:block}button{padding:10px}@media print{button{display:none}}@page{size:A4;margin:15mm}</style></head><body><button onclick="window.print()">Print / Save as PDF</button><h1>Chamber of Horrors</h1><p>Explore your costly moves and what you could have played instead.</p><p>Square: played move. A: engine recommendation. Estimates use saved analysis; visit budgets may differ.</p>"#);
    let opts=&report["options"];
    out += &format!("<p>Period: {} to {} · Ordered by {}</p>",escape(opts["from"].as_str().filter(|s|!s.is_empty()).unwrap_or("first game")),escape(opts["to"].as_str().filter(|s|!s.is_empty()).unwrap_or("latest game")),if opts["by_win"]==true {"win-chance drop"}else{"estimated points lost"});
    out += &format!("<p>Minimum estimated loss: {:.1} points. Fewer positions are shown when fewer qualify.</p>", opts["min_loss"].as_f64().unwrap_or(0.0));
    for e in report["entries"].as_array().into_iter().flatten() {
        let count = |field: &str| e[field].as_u64().map(|n| n.to_string()).unwrap_or_else(|| "unavailable".into());
        out += &format!("<article><h2>{}</h2><p>{} · move {} · You: {} · ranks: {} / {}</p>{}<p>Played: {} · Recommendation: {}<br>Estimated loss: {:.1} points · Win-chance drop: {:.1} percentage points<br>Visit budget: {} · Root visits before move: {}<br>Candidate visits: recommendation {} · played move {}<br>{} rules · komi {}</p></article>",
            escape(e["title"].as_str().unwrap_or("")),escape(e["date"].as_str().unwrap_or("Date unknown")),e["move"],escape(e["colour"].as_str().unwrap_or("")),
            escape(e["black_rank"].as_str().unwrap_or("unknown")),escape(e["white_rank"].as_str().unwrap_or("unknown")),
            e["svg"].as_str().unwrap_or(""),escape(e["played"].as_str().unwrap_or("")),escape(e["best"].as_str().unwrap_or("not saved")),
            e["loss"].as_f64().unwrap_or(0.0),e["win_loss"].as_f64().unwrap_or(0.0),count("visit_budget"),count("root_visits"),
            count("best_candidate_visits"),count("played_candidate_visits"),escape(e["rules"].as_str().unwrap_or("")),e["komi"]);
    }
    let title = format!("Bermuda - Chamber of Horrors - {} to {}",
        escape(opts["from"].as_str().filter(|s|!s.is_empty()).unwrap_or("first game")),
        escape(opts["to"].as_str().filter(|s|!s.is_empty()).unwrap_or("latest game")));
    out = out.replace("<title>Bermuda - Chamber of Horrors</title>", &format!("<title>{title}</title>"));
    out + "</body></html>"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Colour, AnalysisRequest, AnalysisResult, game_analysis::{AnalysisStore, GameAnalysis, Provenance}};

    fn save_analysis(project: &Project, id: i64, store: &AnalysisStore, run_id: &str) -> Result<GameAnalysis> {
        save_scores(project, id, store, run_id, &[0.0, -5.0, 10.0, 7.0])
    }

    fn save_scores(project: &Project, id: i64, store: &AnalysisStore, run_id: &str, scores: &[f64]) -> Result<GameAnalysis> {
        let states = project.game_store()?.positions(id)?;
        let pos = crate::analysis_position_from_states(&states,states.len()-1)?;
        let mut run = store.restore(GameAnalysis {
            run_id:run_id.into(), title:"test".into(), focus_turn:None,
            request:AnalysisRequest { id:"test".into(),board_size:pos.board_size,initial_stones:pos.initial_stones,
                initial_player:pos.initial_player,moves:pos.moves,rules:"japanese".into(),komi:6.5,max_visits:200 },
            provenance:Provenance {policy:1,bermuda_version:"test".into(),executable:"missing".into(),engine_sha256:"old".into(),
                network:"missing".into(),network_sha256:"net".into(),config:"missing".into(),config_sha256:"cfg".into(),
                score_perspective:"Black".into(),created_at:1,..Default::default()},
            results:vec![],refinements:vec![],
        })?;
        for (turn,score) in scores.iter().copied().enumerate() {
            let mut result=AnalysisResult {missing_preferences: Default::default(), id:"test".into(),turn_number:turn as u32,current_player:if turn%2==0 {Colour::Black}else{Colour::White},
                score_lead:score,win_rate:0.7-turn as f64*0.1,visits:200,candidates:vec![],is_during_search:false,warnings:vec![]};
            if turn == 0 {
                let good = crate::AnalysisCandidate {
                    order: None, vertex: run.request.moves[0].vertex, visits: 1, score_lead: 0.0,
                    win_rate: 0.7, principal_variation: vec![],
                };
                result.candidates = vec![crate::AnalysisCandidate {
                    vertex: AnalysisVertex::Pass, win_rate: 1.2, visits: 10, ..good.clone()
                }, good];
            }
            store.save_position(&run,&result)?;run.results.push(result);
        }
        Ok(run)
    }

    #[test]
    fn lapses_use_adjacent_selections_and_ignore_chamber_filters() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("p"))?;
        let path = temp.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&path)?;
        let mut ids = Vec::new();
        for (i, last) in ["cc", "dd", "ee", "ff", "gg", "hh"].iter().enumerate() {
            let sgf = format!("(;SZ[19]PB[me]PW[other]DT[2026-11-0{}];B[aa];W[bb];B[{last}])", i+1);
            let record = crate::extract_main_variation(&crate::parse_collection(sgf.as_bytes())?)?;
            let crate::importer::ImportOutcome::Imported { game_id, .. } =
                project.importer()?.import_record("Test", "1", last, &record)? else { panic!("expected new game") };
            ids.push(game_id);
        }
        let db = crate::database::open(&project.database_root())?;
        let source = db.query_row("SELECT id FROM sources WHERE name='Test'", [], |r| r.get(0))?;
        project.player_directory()?.save_my_names(None, "Me", &[(source, "me".into())])?;
        // Previous three: two games just below threshold with larger opponent
        // mistakes and one pending. Current three: two lapses, partial, exact.
        for i in [0, 1] {
            save_scores(&project, ids[i], &store, &format!("below{i}"), &[0., -9.99, 10., 1.])?;
        }
        save_scores(&project, ids[3], &store, "twice", &[0., -12., 10., -1.])?;
        save_scores(&project, ids[4], &store, "partial", &[0., -20.])?;
        save_scores(&project, ids[5], &store, "exact", &[0., -10., 10., 9.])?;
        let live = |limit, minimum| crate::personal_report::build_live(&project, &path, &[], limit, minimum);
        let card = live(3, 10)?;
        assert_eq!(card["partial"], 1);
        assert_eq!(card["lapses"]["eligible"], 2);
        assert_eq!(card["lapses"]["count"], 2);
        assert_eq!(card["previous_lapses"], json!({"selected":3,"eligible":2,"count":0,"game_ids":[]}));
        assert_eq!(live(3, 11)?["lapses"]["count"], 1);
        assert!(live(4, 10)?["previous_lapses"].is_null());
        let all = live(0, 10)?;
        assert!(all["previous_lapses"].is_null());
        assert_eq!(all["lapses"]["eligible"], 4);
        assert_eq!(all["lapses"]["count"], 2);
        let single = crate::personal_report::build_live(&project, &path, &[ids[3]], 3, 10)?;
        assert!(single["previous_lapses"].is_null());
        let mut options = Options { limit: 20, min_loss: 10.,
            game_ids: serde_json::from_value(single["lapses"]["game_ids"].clone())?, ..Default::default() };
        assert_eq!(build(&project, &path, &options)?["entries"].as_array().unwrap().len(), 2);
        options.game_ids.clear();
        options.limit = 1;
        let limited = build(&project, &path, &options)?;
        assert_eq!(limited["entries"].as_array().unwrap().len(), 1);
        options.hidden.push(limited["entries"][0]["key"].as_str().unwrap().into());
        options.one_per_game = true;
        assert_eq!(build(&project, &path, &options)?["entries"][0]["move"], 3);
        assert_eq!(live(3, 10)?["lapses"], card["lapses"]);
        Ok(())
    }

    #[test]
    fn review_follows_history_across_id_reuse_and_reimport() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("p"))?;
        let path = temp.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&path)?;
        let db = crate::database::open(&project.database_root())?;
        let import = |name: &str, last: &str| -> Result<i64> {
            let sgf = format!("(;SZ[19]PB[me]PW[other];B[aa];W[bb];B[{last}])");
            let record = crate::extract_main_variation(&crate::parse_collection(sgf.as_bytes())?)?;
            match project.importer()?.import_record("Test", "1", name, &record)? {
                crate::importer::ImportOutcome::Imported { game_id, .. } => Ok(game_id),
                other => anyhow::bail!("Expected a newly imported game, got {other:?}"),
            }
        };
        let id = import("original", "cc")?;
        let (source, occurrence) = db.query_row("SELECT source_id, id FROM game_sources", [],
            |r| Ok((r.get(0)?, r.get(1)?)))?;
        project.player_directory()?.save_my_names(None, "Me", &[(source, "me".into())])?;
        save_analysis(&project, id, &store, "original")?;

        let mut options = Options { limit: 20, hidden: vec![format!("{id}:1")], ..Default::default() };
        let original = build(&project, &path, &options)?;
        let first = &original["entries"][0];
        assert_eq!(first["move"], 1); // Ambiguous legacy marker is inert.
        let key = first["key"].as_str().unwrap().to_owned();
        let hash: String = db.query_row("SELECT lower(hex(canonical_hash)) FROM games", [], |r| r.get(0))?;
        assert_eq!(key, format!("canonical:{hash}:1"));
        options.hidden.push(key.clone());
        assert_eq!(build(&project, &path, &options)?["entries"][0]["move"], 3);

        crate::personal_game_removal::remove(&project, occurrence)?;
        let replacement = import("replacement", "dd")?;
        assert_eq!(replacement, id);
        save_analysis(&project, replacement, &store, "replacement")?;
        let other = build(&project, &path, &options)?;
        assert_eq!(other["entries"][0]["move"], 1);
        assert_ne!(other["entries"][0]["key"], key);

        let reimport = import("reimport", "cc")?;
        assert_ne!(reimport, id);
        let hidden = build(&project, &path, &options)?;
        let entries = hidden["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|e| e["game_id"] != reimport || e["move"] != 1));

        options.hidden.pop(); // Uncheck Reviewed, leaving the legacy key in settings.
        let visible = build(&project, &path, &options)?;
        assert!(visible["entries"].as_array().unwrap().iter().any(|e|
            e["game_id"] == reimport && e["move"] == 1 && e["key"] == key));
        Ok(())
    }

    #[test]
    fn collection_uses_personal_saved_moves_filters_dates_and_keeps_review_keys() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let project = crate::project_manager::ProjectManager::new().create("Personal", temp.path().join("p"))?;
        let path = temp.path().join("analysis.sqlite3");
        let mut options = Options { limit:20, one_per_game:true, ..Options::default() };
        assert_eq!(build(&project,&path,&options)?["needs_names"],true);
        let record = crate::extract_main_variation(&crate::parse_collection(
            b"(;SZ[19]PB[me]PW[other]BR[7k]WR[6k]DT[2026-11-20];B[aa];W[bb];B[cc])")?)?;
        project.importer()?.import_record("Test","1","one",&record)?;
        let db = crate::database::open(&project.database_root())?;
        let source: i64 = db.query_row("SELECT id FROM sources WHERE name='Test'",[],|r|r.get(0))?;
        let id: i64 = db.query_row("SELECT id FROM games",[],|r|r.get(0))?;
        project.player_directory()?.save_my_names(None,"Me",&[(source,"me".into())])?;
        assert_eq!(build(&project,&path,&options)?["pending"],1);
        assert!(!path.exists());
        let store = AnalysisStore::open(&path)?;
        let mut run = save_analysis(&project, id, &store, "old")?;
        let report=build(&project,&path,&options)?;
        assert_eq!(report["entries"].as_array().unwrap().len(),1);
        assert_eq!(report["entries"][0]["move"],1); // Excludes opponent's larger loss.
        assert_eq!(report["entries"][0]["black_rank"],"7k");
        assert!(report["entries"][0]["best"].is_null());
        assert!(html(&report).contains("Candidate visits: recommendation unavailable · played move 1"));
        assert!(html(&json!({"entries":[{"visits":200}]})).contains("Root visits before move: unavailable"));
        assert_eq!(store.load(&run.run_id)?.results[0].candidates.len(), 1);
        assert!(report["entries"][0]["svg"].as_str().unwrap().contains(r#"x="15" y="15""#)); // aa = top left
        // A later build with a higher budget cannot displace the preferred budget.
        let old_results = run.results.clone();
        run.run_id = "new".into();
        run.request.max_visits = 1000;
        run.provenance.created_at = 2;
        run.provenance.engine_sha256 = "new-engine".into();
        run.results.clear();
        run = store.restore(run)?;
        for result in old_results {
            store.save_position(&run, &result)?;
            run.results.push(result);
        }
        let updated = build(&project,&path,&options)?;
        assert_eq!(updated["entries"][0]["run_id"], report["entries"][0]["run_id"]);
        assert_eq!(updated["entries"][0]["key"], report["entries"][0]["key"]);
        options.one_per_game=false;
        assert_eq!(build(&project,&path,&options)?["entries"].as_array().unwrap().len(),2);
        options.min_loss=3.0;
        assert_eq!(build(&project,&path,&options)?["entries"].as_array().unwrap().len(),2);
        options.min_loss=5.0;
        assert_eq!(build(&project,&path,&options)?["entries"].as_array().unwrap().len(),1);
        options.by_win=true; // Point threshold still applies when sorting by win chance.
        options.min_loss=6.0;
        assert!(build(&project,&path,&options)?["entries"].as_array().unwrap().is_empty());
        options.min_loss=f64::NAN;
        assert!(build(&project,&path,&options).is_err());
        options.min_loss=0.0;
        options.by_win=false;
        options.hidden=vec![report["entries"][0]["key"].as_str().unwrap().into()];
        assert_eq!(build(&project,&path,&options)?["entries"][0]["move"],3);
        options.from="2026-11-21".into();
        assert_eq!(build(&project,&path,&options)?["entries"].as_array().unwrap().len(),0);
        options.from="2026-02-30".into();
        assert!(build(&project,&path,&options).is_err());
        // The experimental map includes low/negative-loss moves and reports missing candidates.
        let empty_map = crate::move_map::build(&project, &path, "", "")?;
        assert_eq!(empty_map["omitted"], 2);
        assert_eq!(empty_map["entries"].as_array().unwrap().len(), 0);
        let mut before = run.results[0].clone();
        before.candidates = vec![crate::katago::AnalysisCandidate {
            order: None, vertex: run.request.moves[0].vertex, visits:200, score_lead:0.0,
            win_rate:0.7, principal_variation:vec![],
        }];
        let mut after = run.results[1].clone();
        after.score_lead = 2.0; // Apparent gain must be retained, not filtered out.
        let mut map_results = run.results.clone();
        map_results[0] = before; map_results[1] = after;
        // The third move has distinct requested, pre-move, post-move and candidate counts.
        map_results[2].visits = 143;
        map_results[3].visits = 181;
        let played = crate::AnalysisCandidate {
            order: Some(1), vertex: run.request.moves[2].vertex, visits: 7, score_lead: 7.0,
            win_rate: 0.4, principal_variation: vec![],
        };
        map_results[2].candidates = vec![crate::AnalysisCandidate {
            vertex: AnalysisVertex::Point(crate::katago::AnalysisPoint { x: 5, y: 5 }),
            order: Some(0), visits: 89, score_lead: 10.0, ..played.clone()
        }, played];
        map_results[2].candidates.insert(0, crate::AnalysisCandidate {
            order: Some(2), vertex: AnalysisVertex::Pass, visits: 100,
            score_lead: 12.0, win_rate: 0.9, principal_variation: vec![],
        });
        run.provenance.engine_sha256 = "old".into();
        run.request.max_visits = 200;
        run.run_id = "map".into(); run.provenance.created_at = 3;
        run.results.clear(); run = store.restore(run)?;
        for result in map_results {store.save_position(&run,&result)?;run.results.push(result);}
        let map = crate::move_map::build(&project,&path,"", "")?;
        assert_eq!(map["entries"].as_array().unwrap().len(),2);
        options.from.clear();
        let chamber = build(&project, &path, &options)?;
        for entry in [&map["entries"][1], &chamber["entries"][0]] {
            assert_eq!(entry["move"], 3);
            assert_eq!(entry["visit_budget"], 200);
            assert_eq!(entry["root_visits"], 143);
            assert_eq!(entry["best_candidate_visits"], 89);
            assert_eq!(entry["played_candidate_visits"], 7);
        }
        assert!(html(&chamber).contains("Visit budget: 200 · Root visits before move: 143"));
        assert!(html(&chamber).contains("Candidate visits: recommendation 89 · played move 7"));
        assert_eq!(map["entries"][0]["distance"],0.0);
        assert_eq!(map["entries"][0]["loss"],-2.0);
        assert_eq!(map["entries"][0]["run_id"],"map");
        assert_eq!(map["entries"][0]["candidate_gap"],0.0);
        assert_eq!(crate::move_map::build(&project,&path,"2026-11-21", "")?["games"],0);
        assert!(crate::move_map::build(&project,&path,"2026-02-30", "").is_err());
        assert!(html(&report).contains("Chamber of Horrors"));
        Ok(())
    }
}
