//! Public report fields only. Saved runs and refinements carry private recovery
//! information, and engine warnings and protocol IDs can contain arbitrary text.
use crate::game_analysis::{GameAnalysis, Provenance};
use serde::Serialize;
use serde_json::json;

#[derive(Serialize)]
pub(super) struct ReportProvenance<'a> {
    policy: u32,
    bermuda_version: &'a str,
    created_at: u64,
    score_perspective: &'a str,
    katago_version: Option<&'a str>,
    remote_engine: bool,
    incomplete_remote: bool,
    engine_sha256: Option<String>,
    network_sha256: Option<String>,
    config_sha256: Option<String>,
}

fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn run_id(run: &GameAnalysis) -> Option<&str> {
    digest(&run.run_id).then_some(&run.run_id)
}

impl<'a> ReportProvenance<'a> {
    pub(super) fn new(p: &'a Provenance) -> Self {
        // Remote identity and version are supplied by the engine. Even a
        // nominal hash field may contain a filename or connection details.
        let (engine, network, config) = p.identity();
        let katago_version = p.katago_version.as_deref().filter(|v| {
            let parts: Vec<_> = v.trim_start_matches('v').split('.').collect();
            parts.len() == 3 && parts.iter().all(|s| s.parse::<u16>().is_ok())
        });
        Self {
            policy: p.policy,
            bermuda_version: &p.bermuda_version,
            created_at: p.created_at,
            score_perspective: &p.score_perspective,
            katago_version,
            remote_engine: p.remote.is_some(),
            incomplete_remote: p.incomplete_remote(),
            engine_sha256: (p.remote.is_none() && digest(&engine)).then_some(engine),
            network_sha256: digest(&network).then_some(network),
            config_sha256: digest(&config).then_some(config),
        }
    }

    pub(super) fn engine_record(&self) -> String {
        let mut lines = Vec::new();
        if let Some(version) = self.katago_version {
            lines.push(format!("KataGo version: {version}"));
        }
        if self.remote_engine {
            lines.push("Remote engine".into());
        }
        for (name, hash) in [
            ("Engine", &self.engine_sha256),
            ("Network", &self.network_sha256),
            ("Configuration", &self.config_sha256),
        ] {
            if let Some(hash) = hash {
                lines.push(format!("{name} SHA-256: {hash}"));
            }
        }
        if self.incomplete_remote {
            lines.push("Incomplete remote identity. Saved results cannot be resumed.".into());
        }
        lines.join("\n")
    }
}

pub(super) fn download_json(
    run: &GameAnalysis,
    provenance: &ReportProvenance,
) -> serde_json::Result<String> {
    let request = &run.request;
    let results: Vec<_> = run
        .results
        .iter()
        .map(|r| {
            json!({
                "turn_number": r.turn_number, "current_player": r.current_player,
                "score_lead": r.score_lead, "win_rate": r.win_rate, "visits": r.visits,
                "missing_preferences": r.missing_preferences, "candidates": r.candidates,
                "is_during_search": r.is_during_search,
            })
        })
        .collect();
    let refinements: Vec<_> = run
        .refinements
        .iter()
        .map(|r| {
            json!({
                "turn": r.turn, "candidate": r.candidate,
                "provenance": ReportProvenance::new(&r.provenance),
            })
        })
        .collect();
    let mut record = json!({
        "run_id": run_id(run),
        "request": {
            "board_size": request.board_size, "rules": request.rules, "komi": request.komi,
            "initial_stones": request.initial_stones, "initial_player": request.initial_player,
            "moves": request.moves, "max_visits": request.max_visits,
        },
        "provenance": provenance, "focus_turn": run.focus_turn,
    });
    record["results"] = serde_json::Value::Array(results);
    record["refinements"] = serde_json::Value::Array(refinements);
    serde_json::to_string_pretty(&record)
}
