use super::*;
use crate::katago::AnalysisPosition;
use std::sync::RwLock;

// The desktop owns persistence (QSettings). Workers take one immutable copy per scan.
#[derive(Clone)]
pub struct StandardProfile {
    pub visits: u64,
    pub strict: bool,
    pub rules: String,
    pub fallback_komi: f64,
    pub reference: Option<Provenance>,
}
impl Default for StandardProfile {
    fn default() -> Self {
        Self {
            visits: 200,
            strict: false,
            rules: "japanese".into(),
            fallback_komi: 6.5,
            reference: None,
        }
    }
}
static STANDARD: RwLock<Option<StandardProfile>> = RwLock::new(None);
pub fn set_standard_profile(profile: StandardProfile) {
    *STANDARD.write().unwrap() = Some(profile);
}
pub fn standard_profile() -> StandardProfile {
    STANDARD.read().unwrap().clone().unwrap_or_default()
}

// Only normalise simple assignments. Includes, duplicate keys or unfamiliar
// syntax require an exact file digest. Never reread mutable historical paths.
pub(super) fn analytical_config(path: &Path, expected: &str) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if digest(&bytes) != expected {
        return None;
    }
    let mut settings = BTreeMap::new();
    for line in std::str::from_utf8(&bytes).ok()?.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=')?;
        let key = key.trim();
        if key.is_empty()
            || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || settings.insert(key, value.trim()).is_some()
        {
            return None;
        }
    }
    settings.retain(|key, _| {
        !matches!(
            *key,
            "logDir"
                | "logFile"
                | "logToStderr"
                | "logAllGTPCommunication"
                | "logSearchInfo"
                | "numAnalysisThreads"
                | "nnMaxBatchSize"
                | "openclDeviceToUse"
                | "cudaDeviceToUse"
                | "hipDeviceToUse"
        )
    });
    Some(digest(&serde_json::to_vec(&settings).ok()?))
}

impl Provenance {
    /// A local binary digest can identify an older run without a reported version.
    /// A remote name cannot establish which network and settings ran.
    pub fn reliable(&self) -> bool {
        let (engine, network, config) = self.identity();
        self.policy != 0
            && !self.score_perspective.trim().is_empty()
            && [engine, network, config]
                .iter()
                .all(|s| !s.trim().is_empty())
    }
    /// Compare provenance only. Callers must also match the requested position,
    /// rules, komi and visit budget. Never use this to resume a checkpoint.
    pub fn reporting_compatible(&self, other: &Self) -> bool {
        let (engine, network, config) = self.identity();
        let (e, n, c) = other.identity();
        fn version(p: &Provenance) -> Option<&str> {
            p.katago_version.as_deref().filter(|v| !v.trim().is_empty())
        }
        self.reliable()
            && other.reliable()
            && self.remote.is_some() == other.remote.is_some()
            && self.policy == other.policy
            && self.score_perspective == other.score_perspective
            && network == n
            && (config == c
                || self
                    .analytical_sha256
                    .as_ref()
                    .is_some_and(|a| !a.is_empty() && Some(a) == other.analytical_sha256.as_ref()))
            && match (version(self), version(other)) {
                (Some(a), Some(b)) => a == b,
                _ => engine == e,
            }
    }
}

struct Saved {
    run: GameAnalysis,
    count: usize,
}
impl Saved {
    fn complete(&self) -> bool {
        self.count == self.run.total()
    }
    fn matches(&self, position: &AnalysisPosition) -> bool {
        let r = &self.run.request;
        r.board_size == position.board_size
            && r.initial_player == position.initial_player
            && r.initial_stones == position.initial_stones
            && r.moves == position.moves
    }
}

impl AnalysisStore {
    fn headers(&self) -> Result<Vec<Saved>> {
        let mut query = self.db.prepare(
            "SELECT header,
            (SELECT COUNT(*) FROM analysis_positions p WHERE p.run_id=r.id) FROM analysis_runs r
            WHERE EXISTS (SELECT 1 FROM analysis_positions p WHERE p.run_id=r.id)",
        )?;
        let mut rows = query.query([])?;
        let mut saved = Vec::new();
        while let Some(row) = rows.next()? {
            let run: GameAnalysis = serde_json::from_str(&row.get::<_, String>(0)?)?;
            if run.focus_turn.is_none()
                && !matches!(
                    run.provenance.origin.scope,
                    Some(AnalysisScope::FocusedPosition { .. })
                )
            {
                saved.push(Saved {
                    run,
                    count: usize::try_from(row.get::<_, i64>(1)?)?,
                });
            }
        }
        Ok(saved)
    }

    pub fn select(
        &self,
        positions: &[AnalysisPosition],
        komis: &[Option<f32>],
    ) -> Result<Vec<Option<AnalysisCoverage>>> {
        self.select_profile(positions, komis, standard_profile())
    }
    pub fn select_profile(
        &self,
        positions: &[AnalysisPosition],
        komis: &[Option<f32>],
        profile: StandardProfile,
    ) -> Result<Vec<Option<AnalysisCoverage>>> {
        anyhow::ensure!(
            komis.is_empty() || komis.len() == positions.len(),
            "Missing game metadata"
        );
        let saved = self.headers()?;
        let reference = profile.reference.as_ref();
        Ok(positions
            .iter()
            .enumerate()
            .map(|(i, position)| {
                let komi = komis
                    .get(i)
                    .copied()
                    .flatten()
                    .map(f64::from)
                    .unwrap_or(profile.fallback_komi);
                saved
                    .iter()
                    .filter(|s| s.matches(position))
                    .map(|s| {
                        let r = &s.run.request;
                        let p = &s.run.provenance;
                        let suitable = r.rules == profile.rules
                            && r.komi == komi
                            && p.reliable()
                            && p.policy == POLICY
                            && matches!(
                                p.score_perspective.as_str(),
                                "Black" | "Black; reportAnalysisWinratesAs=BLACK"
                            )
                            && reference
                                .is_none_or(|standard| standard.identity().1 == p.identity().1);
                        let compatible = suitable
                            && r.max_visits == profile.visits
                            && reference.is_none_or(|standard| standard.reporting_compatible(p));
                        (suitable, compatible, s)
                    })
                    // Even an unmatched complete run stays accessible in Review.
                    // Break ties by stable identity, independent of age and budget.
                    .min_by_key(|(suitable, compatible, s)| {
                        (!s.complete(), !suitable, !compatible, &s.run.run_id)
                    })
                    .map(|(suitable, compatible, s)| AnalysisCoverage {
                        included: suitable
                            && (!profile.strict || (reference.is_some() && compatible)),
                        run_id: s.run.run_id.clone(),
                        completed: s.count,
                        total: s.run.total(),
                        compatible,
                        version_changed: reference
                            .is_some_and(|p| p.katago_version != s.run.provenance.katago_version),
                    })
            })
            .collect())
    }

    pub fn alternatives(&self, position: &AnalysisPosition) -> Result<Vec<serde_json::Value>> {
        Ok(self.headers()?.into_iter().filter(|s| s.matches(position)).map(|s| serde_json::json!({
            "id":s.run.run_id, "label":format!("Visit budget: {} · {} · {} · {}/{} · KataGo {} · {}",
                s.run.request.max_visits,s.run.request.rules,s.run.request.komi,s.count,s.run.total(),
                s.run.provenance.katago_version.as_deref().unwrap_or("?"),s.run.run_id.chars().take(8).collect::<String>())
        })).collect())
    }

    pub(crate) fn exclude_completed(
        &self,
        jobs: &mut Vec<GameAnalysis>,
        config: &KataGoConfiguration,
        stop: &AtomicBool,
    ) -> Result<()> {
        let saved = self.headers()?;
        let same_request = |s: &Saved, job: &GameAnalysis| {
            let r = &s.run.request;
            let j = &job.request;
            s.complete()
                && r.board_size == j.board_size
                && r.initial_player == j.initial_player
                && r.initial_stones == j.initial_stones
                && r.moves == j.moves
                && r.komi == j.komi
                && r.rules == j.rules
                && r.max_visits == j.max_visits
        };
        let skip = |job: &GameAnalysis| {
            saved.iter().any(|s| {
                same_request(s, job)
                    && (job.run_id == s.run.run_id
                        || job.provenance.reporting_compatible(&s.run.provenance))
            })
        };
        jobs.retain(|job| !skip(job));
        // Local preparation normally hashes files only. Query the engine on
        // explicit batch creation only if a rebuild could avoid repeating work.
        if jobs.iter().any(|job| {
            job.provenance.remote.is_none()
                && saved.iter().any(|s| {
                    if !same_request(s, job) || s.run.provenance.katago_version.is_none() {
                        return false;
                    }
                    let mut possible = job.provenance.clone();
                    possible.katago_version = s.run.provenance.katago_version.clone();
                    possible.reporting_compatible(&s.run.provenance)
                })
        }) {
            let version = StartedEngine::start(config, stop, &mut |_| {})?.version;
            for job in jobs.iter_mut() {
                job.provenance.record_version(&version);
            }
            jobs.retain(|job| !skip(job));
        }
        Ok(())
    }
}
