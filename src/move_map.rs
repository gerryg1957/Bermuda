//! Experimental spatial comparison, using saved evidence only.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::path::Path;
use crate::{katago::AnalysisVertex, project::Project};

fn distance(a: &AnalysisVertex, b: &AnalysisVertex) -> Option<f64> {
    match (a,b) {
        (AnalysisVertex::Point(a), AnalysisVertex::Point(b)) =>
            Some((f64::from(a.x)-f64::from(b.x)).hypot(f64::from(a.y)-f64::from(b.y))),
        _ => None,
    }
}

pub fn build(project: &Project, analysis: &Path, from: &str, to: &str) -> Result<Value> {
    ensure!(from.is_empty() || crate::personal_snapshots::valid_trend_date(from), "Enter a valid From date (YYYY-MM-DD)");
    ensure!(to.is_empty() || crate::personal_snapshots::valid_trend_date(to), "Enter a valid To date (YYYY-MM-DD)");
    ensure!(from.is_empty() || to.is_empty() || from <= to, "From must not follow To");
    if project.player_directory()?.personal_player_id()?.is_none() {
        return Ok(json!({"needs_names":true,"entries":[]}));
    }
    let (evidence,_,_) = crate::personal_report::saved_evidence(project,analysis,&[],0)?;
    let mut entries = Vec::new();
    let (mut games,mut pending,mut partial,mut omitted,mut undated) = (0,0,0,0,0);
    for (meta,run) in evidence {
        let date=meta["date"].as_str().unwrap_or("");
        if !from.is_empty() || !to.is_empty() {
            if !crate::personal_snapshots::valid_trend_date(date) {undated+=1;continue;}
            if (!from.is_empty() && date<from) || (!to.is_empty() && date>to) {continue;}
        }
        games+=1;
        let Some(run)=run else {pending+=1;continue;};
        if !run.complete() {partial+=1;}
        for d in run.decisions() {
            if d["player"]!=meta["colour"] {continue;}
            let turn=d["move"].as_u64().unwrap_or(0) as usize;
            let Some(actual)=turn.checked_sub(1).and_then(|i|run.request.moves.get(i)) else {omitted+=1;continue;};
            let Some(before)=run.results.iter().find(|r|r.turn_number as usize==turn-1) else {omitted+=1;continue;};
            let Some(best)=before.preferred_candidate() else {omitted+=1;continue;};
            let Some(dist)=distance(&actual.vertex,&best.vertex) else {omitted+=1;continue;};
            let Some(loss)=d["estimated_loss"].as_f64().filter(|n|n.is_finite()) else {omitted+=1;continue;};
            let sign=if actual.colour==crate::Colour::Black {1.0}else{-1.0};
            // Alternative evidence from the same saved search, not a new engine run.
            let candidate=before.candidates.iter().find(|c|c.vertex==actual.vertex);
            let gap=candidate.map(|c|(best.score_lead-c.score_lead)*sign).filter(|n|n.is_finite());
            let mut e=meta.clone();
            for (k,v) in d.as_object().unwrap() {e[k]=v.clone();}
            e["run_id"]=json!(run.run_id);e["move"]=json!(turn);
            e["distance"]=json!(dist);e["loss"]=json!(loss);
            e["played"]=json!(crate::horrors::vertex(&actual.vertex));
            e["best"]=json!(crate::horrors::vertex(&best.vertex));
            e["candidate_gap"]=json!(gap);
            crate::personal_report::move_visits(&mut e, run.request.max_visits, before, candidate);
            e["rules"]=json!(run.request.rules);
            e["komi"]=json!(run.request.komi);e["board_size"]=json!(run.request.board_size);
            entries.push(e);
        }
    }
    Ok(json!({"entries":entries,"games":games,"pending":pending,"partial":partial,"omitted":omitted,"undated":undated}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::katago::AnalysisPoint;
    #[test]
    fn geometric_distance_and_pass_are_distinct() {
        let p=|x,y|AnalysisVertex::Point(AnalysisPoint{x,y});
        assert_eq!(distance(&p(0,0),&p(3,4)),Some(5.0));
        assert_eq!(distance(&p(3,4),&p(3,4)),Some(0.0));
        assert_eq!(distance(&p(18,18),&p(15,14)),Some(5.0));
        assert_eq!(distance(&AnalysisVertex::Pass,&p(0,0)),None);
        assert_eq!(distance(&AnalysisVertex::Pass,&AnalysisVertex::Pass),None);
    }
}
