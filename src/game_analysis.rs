//! Persistent, one-game analysis with at most two requests active at a time.
use std::{collections::{BTreeMap, HashMap}, fs::File, io::Read, path::Path, sync::{atomic::{AtomicBool, Ordering}, mpsc::TryRecvError}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::{AnalysisRequest, AnalysisResult, AnalysisOutcome, Colour, EngineVersion, EngineWait, KataGoConfiguration, KataGoEngine, KataGoProcess, KataGoWorker, KataGoWorkerEvent};

/// Called while waiting for an engine, with what it is doing (`EngineWait`).
pub type Waiting<'a> = &'a mut dyn FnMut(&str);

/// Where a saved analysis came from, when Bermuda can identify that source.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisOrigin {
    #[serde(default)]
    pub canonical_game_hash: Option<String>,
    #[serde(default)]
    pub catalogue: Option<CatalogueReference>,
    #[serde(default)]
    pub study_path: Option<String>,
    #[serde(default)]
    pub original_sgf_path: Option<String>,
    /// `None` means an older or otherwise ambiguous run; do not infer scope.
    #[serde(default)]
    pub scope: Option<AnalysisScope>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogueReference {
    pub project_path: String,
    pub game_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnalysisScope {
    WholeGame,
    FocusedPosition { turn: u32 },
}

mod profile;
pub use profile::{StandardProfile, set_standard_profile, standard_profile};

const POLICY: u32 = 1;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Provenance {
    pub policy: u32,
    pub bermuda_version: String,
    pub executable: String,
    pub engine_sha256: String,
    pub network: String,
    pub network_sha256: String,
    pub config: String,
    pub config_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analytical_sha256: Option<String>,
    pub score_perspective: String,
    pub created_at: u64,
    /// Game identity and source context are descriptive and do not affect the
    /// engine/settings run key. Absent in older saved headers.
    #[serde(default)]
    pub origin: AnalysisOrigin,
    /// What the engine reported for `query_version`. Shown for local engines;
    /// part of a remote engine's identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub katago_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub katago_git_hash: Option<String>,
    /// Set for a remote engine, whose hash fields above are empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<RemoteEngine>,
}

/// A program that runs KataGo elsewhere (`KataGoEngine::Remote`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteEngine {
    /// The user's name for the engine.
    pub name: String,
    /// The `identity` section of the engine's `query_version` answer, if any,
    /// kept as reported.
    pub identity: Option<serde_json::Map<String, serde_json::Value>>,
}

impl Provenance {
    /// Record a local engine's reported version, keeping any already recorded.
    /// Returns whether anything changed. A remote engine's version is part of
    /// its identity, recorded when the run is prepared, and never changed.
    pub fn record_version(&mut self, version: &EngineVersion) -> bool {
        if self.remote.is_some() || self.katago_version.is_some() || version.version.is_none() { return false; }
        self.katago_version = version.version.clone();
        self.katago_git_hash = version.git_hash.clone();
        true
    }

    /// An incomplete remote run is usable only within its original session.
    pub fn incomplete_remote(&self) -> bool {
        self.remote.is_some() && !self.reliable()
    }

    /// Local file hashes or the reported remote version and hashes.
    pub fn identity(&self) -> (String, String, String) {
        let Some(remote) = &self.remote else {
            return (self.engine_sha256.clone(), self.network_sha256.clone(), self.config_sha256.clone());
        };
        let version = self.katago_version.clone().unwrap_or_default();
        match &remote.identity {
            Some(identity) => {
                let text = |key: &str| identity.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().trim().to_owned();
                (version, text("network_sha256"), text("analysis_config_sha256"))
            }
            None => (version, String::new(), String::new()),
        }
    }

    /// What differs between this remote run's engine and `current`'s, for messages.
    pub fn engine_change(&self, current: &Provenance) -> String {
        let shown = |version: &Option<String>| version.clone().unwrap_or_else(|| "not reported".into());
        let network = |p: &Provenance| match &p.remote {
            Some(RemoteEngine { identity: Some(_), .. }) => p.network.clone(),
            Some(RemoteEngine { name, identity: None }) => format!("not reported, engine \"{name}\""),
            None => p.network.clone(),
        };
        let short = |hash: &str| hash.chars().take(12).collect::<String>();
        let (_, old_network, old_config) = self.identity();
        let (_, new_network, new_config) = current.identity();
        let mut changes = Vec::new();
        if self.katago_version != current.katago_version {
            changes.push(format!("KataGo {} → {}", shown(&self.katago_version), shown(&current.katago_version)));
        }
        if old_network != new_network || (old_network.is_empty() && network(self) != network(current)) {
            let (old, new) = (network(self), network(current));
            changes.push(if old == new { format!("network {old}: SHA-256 {}… → {}…", short(&old_network), short(&new_network)) }
                else { format!("network {old} → {new}") });
        }
        if old_config != new_config { changes.push("analysis configuration".into()); }
        if changes.is_empty() { "engine identity".into() } else { changes.join("; ") }
    }

    /// The engine lines of a printable analysis record.
    pub fn engine_record(&self) -> String {
        let version = self.katago_version.as_deref().map(|v| format!("KataGo version: {v}\n")).unwrap_or_default();
        match &self.remote {
            None => format!("{version}Engine SHA-256: {}\nNetwork SHA-256: {}\nConfiguration SHA-256: {}",
                self.engine_sha256, self.network_sha256, self.config_sha256),
            Some(remote) => {
                let (_, network_sha256, config_sha256) = self.identity();
                let reported = |text: String| if text.is_empty() { "not reported".to_owned() } else { text };
                let warning = if self.incomplete_remote() { "\nIncomplete remote identity. Saved results cannot be resumed." } else { "" };
                match &remote.identity {
                    Some(_) => format!("{version}Remote engine: {}\nNetwork: {} (reported by the engine)\nNetwork SHA-256: {}\nConfiguration SHA-256: {}{warning}",
                        remote.name, self.network, network_sha256, reported(config_sha256)),
                    None => format!("{version}Remote engine: {}\nNetwork: not reported by the engine{warning}", remote.name),
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAnalysis {
    pub run_id: String,
    pub title: String,
    pub request: AnalysisRequest,
    pub provenance: Provenance,
    pub results: Vec<AnalysisResult>,
    #[serde(default, deserialize_with = "read_refinements")]
    pub refinements: Vec<CandidateRefinement>,
    /// None is a complete-game run; Some searches only this recorded position.
    #[serde(default)]
    pub focus_turn: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateRefinement {
    pub turn: u32,
    pub candidate: crate::katago::AnalysisCandidate,
    pub provenance: Provenance,
}

fn read_refinements<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<CandidateRefinement>, D::Error> {
    let rows = Vec::<Box<serde_json::value::RawValue>>::deserialize(d)?;
    Ok(rows.iter().filter_map(|row| serde_json::from_str(row.get()).ok()).collect())
}

impl GameAnalysis {
    pub(crate) fn validate_candidates(&mut self) {
        self.request.check_results(&mut self.results);
        self.refinements.retain_mut(|r| {
            let Some(root) = self.results.iter().find(|p| p.turn_number == r.turn) else { return false };
            r.candidate.validate(self.request.board_size, self.request.board_at(r.turn).as_ref(), root.current_player)
        });
    }

    pub fn total(&self) -> usize { if self.focus_turn.is_some() { 1 } else { self.request.moves.len() + 1 } }
    pub fn complete(&self) -> bool { self.results.len() == self.total() }
    fn next_turn(&self) -> usize { self.focus_turn.map(|t| t as usize).unwrap_or(self.results.len()) }

    /// Consecutive position estimates, signed for the player who moved.
    /// Negative changes are retained: these are estimates, not verdicts.
    pub fn decisions(&self) -> Vec<serde_json::Value> {
        self.results.windows(2).filter_map(|pair| {
            let before = &pair[0]; let after = &pair[1];
            if after.turn_number != before.turn_number + 1 { return None; }
            let mv = self.request.moves.get(before.turn_number as usize)?;
            let loss = (before.score_lead - after.score_lead) * if mv.colour == Colour::Black { 1.0 } else { -1.0 };
            let sign = if mv.colour == Colour::Black { 1.0 } else { -1.0 };
            let win_before = if mv.colour == Colour::Black { before.win_rate } else { 1.0 - before.win_rate };
            let win_after = if mv.colour == Colour::Black { after.win_rate } else { 1.0 - after.win_rate };
            Some(serde_json::json!({"move": after.turn_number, "player": mv.colour,
                "estimated_loss": loss, "actual_move": mv.vertex,
                "score_before": before.score_lead * sign, "score_after": after.score_lead * sign,
                "win_before": win_before, "win_after": win_after,
                "win_loss": (win_before - win_after) * 100.0,
                "already_unlikely": win_before <= 0.05}))
        }).collect()
    }
}

fn digest(bytes: &[u8]) -> String { Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect() }
fn file_digest(path: &Path, stop: &AtomicBool) -> Result<String> {
    let mut f = File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut hash = Sha256::new(); let mut buffer = [0u8; 65536];
    loop {
        if stop.load(Ordering::Relaxed) { bail!("Analysis paused while identifying engine files; start again to resume"); }
        let n = f.read(&mut buffer)?; if n == 0 { break; } hash.update(&buffer[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Identify a whole-game run. A remote engine is started to ask for its
/// identity, then closed: use `identify_run` to keep it for the analysis.
pub fn prepare(request: AnalysisRequest, title: String, config: &KataGoConfiguration, stop: &AtomicBool) -> Result<GameAnalysis> {
    Ok(identify_run(request, title, config, stop, None, &mut |_| {})?.0)
}

/// Identify a run for one position; see `prepare`.
pub fn prepare_position(request: AnalysisRequest, title: String, config: &KataGoConfiguration,
    stop: &AtomicBool, turn: u32) -> Result<GameAnalysis> {
    Ok(identify_run(request, title, config, stop, Some(turn), &mut |_| {})?.0)
}

/// Identify the run for a request and engine. A local engine is identified by
/// its files, without starting it. A remote engine is known only by what it
/// reports, so it is started and asked, and returned for the analysis to use;
/// `waiting` hears what it is doing meanwhile.
pub fn identify_run(request: AnalysisRequest, title: String, config: &KataGoConfiguration,
    stop: &AtomicBool, focus_turn: Option<u32>, waiting: Waiting) -> Result<(GameAnalysis, Option<StartedEngine>)> {
    if request.max_visits == 0 || !request.komi.is_finite() { bail!("Invalid analysis settings"); }
    if focus_turn.is_some_and(|turn| turn as usize > request.moves.len()) { bail!("Invalid analysis position"); }
    let (mut provenance, engine) = match &config.engine {
        KataGoEngine::Local { model, config: analysis_config } => (Provenance {
            policy: POLICY, bermuda_version: env!("CARGO_PKG_VERSION").into(),
            executable: config.executable.display().to_string(), engine_sha256: file_digest(&config.executable, stop)?,
            network: model.display().to_string(), network_sha256: file_digest(model, stop)?,
            config: analysis_config.display().to_string(), config_sha256: file_digest(analysis_config, stop)?,
            score_perspective: "Black; reportAnalysisWinratesAs=BLACK".into(),
            created_at: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            ..Default::default()
        }, None),
        KataGoEngine::Remote { name } => {
            if name.trim().is_empty() { bail!("Give the remote engine a name"); }
            let engine = StartedEngine::start(config, stop, waiting)?;
            let identity = engine.version.identity.clone();
            let network = identity.as_ref().and_then(|i| i.get("network")).and_then(serde_json::Value::as_str)
                .unwrap_or(name).to_owned();
            (Provenance {
                policy: POLICY, bermuda_version: env!("CARGO_PKG_VERSION").into(),
                executable: config.executable.display().to_string(), network,
                score_perspective: "Black; reportAnalysisWinratesAs=BLACK".into(),
                created_at: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                katago_version: engine.version.version.clone(), katago_git_hash: engine.version.git_hash.clone(),
                remote: Some(RemoteEngine { name: name.clone(), identity }),
                ..Default::default()
            }, Some(engine))
        }
    };
    if let KataGoEngine::Local { config, .. } = &config.engine {
        provenance.analytical_sha256 = profile::analytical_config(config, &provenance.config_sha256);
    }
    let mut run = prepare_with_provenance(request, title, provenance)?;
    if let Some(turn) = focus_turn {
        // Keep focused runs distinct from whole-game checkpoints, including turn 0.
        run.run_id = digest(&serde_json::to_vec(&("position", &run.run_id, turn))?);
        run.focus_turn = Some(turn);
        run.provenance.origin.scope = Some(AnalysisScope::FocusedPosition { turn });
    }
    let mut engine = engine;
    if let Some(started) = &mut engine { started.run_id = Some(run.run_id.clone()); }
    Ok((run, engine))
}

pub(crate) fn prepare_with_provenance(mut request: AnalysisRequest, title: String, provenance: Provenance) -> Result<GameAnalysis> {
    if request.max_visits == 0 || !request.komi.is_finite() { bail!("Invalid analysis settings"); }
    request.id.clear();
    let (engine, network, config) = provenance.identity();
    let key = match provenance.remote {
        None => serde_json::to_vec(&(&request, POLICY, &engine, &network, &config))?,
        // A weak run belongs to one live process. Never derive its ID from a label.
        Some(_) if provenance.incomplete_remote() => {
            let mut nonce = [0u8; 16];
            getrandom::fill(&mut nonce).map_err(|e| anyhow::anyhow!("Creating a fresh analysis ID: {e}"))?;
            serde_json::to_vec(&(&request, POLICY, "remote-session", nonce))?
        }
        // The engine kind keeps remote identities apart from local file hashes.
        Some(_) => serde_json::to_vec(&(&request, POLICY, "remote", &engine, &network, &config))?,
    };
    let mut provenance = provenance;
    provenance.origin.canonical_game_hash = Some(crate::canonical_hash_hex_for_analysis(&request)?);
    provenance.origin.scope = Some(AnalysisScope::WholeGame);
    Ok(GameAnalysis { run_id: digest(&key), title, request, provenance, results: Vec::new(), refinements: Vec::new(), focus_turn: None })
}

/// How long a remote engine may take to answer `query_version` (a cold start).
const IDENTIFY_TIMEOUT: Duration = Duration::from_secs(300);

/// An engine already started for a configuration, with what it reported for
/// `query_version`. Dropping it stops the engine.
pub struct StartedEngine {
    process: KataGoProcess,
    run_id: Option<String>,
    pub version: EngineVersion,
}

impl StartedEngine {
    /// Start the engine and wait for its answer to `query_version`.
    pub fn start(config: &KataGoConfiguration, stop: &AtomicBool, waiting: Waiting) -> Result<Self> {
        Self::start_with_timeout(config, stop, IDENTIFY_TIMEOUT, waiting)
    }

    /// Pausing or giving up stops the engine at once (`KataGoProcess`'s Drop).
    pub(crate) fn start_with_timeout(config: &KataGoConfiguration, stop: &AtomicBool, timeout: Duration,
        waiting: Waiting) -> Result<Self> {
        let mut process = KataGoProcess::start(config)?;
        process.request_identity()?;
        let started = Instant::now();
        let mut wait = EngineWait::new();
        loop {
            if let Some(status) = wait.status(process.messages().latest()) { waiting(&status); }
            if stop.load(Ordering::Relaxed) {
                bail!("Analysis paused while identifying the engine; start again to resume");
            }
            if started.elapsed() > timeout {
                bail!("The engine did not answer KataGo's version query within {} seconds", timeout.as_secs());
            }
            if let Some(version) = process.poll_identity(Duration::from_millis(50)).context("Identifying the engine")? {
                return Ok(Self { process, version, run_id: None });
            }
        }
    }
}

/// The engine to resume or deepen a saved run with. A local run uses the
/// files it was made with, as before. A remote run uses the current remote
/// engine wherever its program now is, as only its reported identity counts;
/// `None` if the current engine isn't remote.
pub fn configuration_for_run(provenance: &Provenance, current: Option<&KataGoConfiguration>, working: &Path) -> Option<KataGoConfiguration> {
    match &provenance.remote {
        None => Some(KataGoConfiguration::new(&provenance.executable, &provenance.network, &provenance.config, working)),
        Some(_) => current.filter(|config| config.remote_name().is_some()).cloned(),
    }
}

pub struct AnalysisStore { db: Connection }

/// Catalogue coverage of the preferred saved whole-game run, independent of the
/// installed engine. Counts the contiguous, reviewable prefix only.
#[derive(Debug, Clone, Serialize)]
pub struct AnalysisCoverage {
    pub compatible: bool,
    pub included: bool,
    pub version_changed: bool,
    pub run_id: String,
    pub completed: usize,
    pub total: usize,
}

impl AnalysisStore {
    pub fn coverage(path: &Path, positions: &[crate::katago::AnalysisPosition]) -> Result<Vec<Option<AnalysisCoverage>>> {
        Self::coverage_with_komi(path, positions, &[])
    }
    pub fn coverage_with_komi(path: &Path, positions: &[crate::katago::AnalysisPosition], komis: &[Option<f32>]) -> Result<Vec<Option<AnalysisCoverage>>> {
        if !path.is_file() { return Ok(vec![None; positions.len()]); }
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("BEGIN")?;
        let store = Self { db };
        store.select(positions, komis)
    }
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
          CREATE TABLE IF NOT EXISTS analysis_runs (id TEXT PRIMARY KEY, header TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS analysis_positions (run_id TEXT NOT NULL, turn INTEGER NOT NULL, result TEXT NOT NULL, PRIMARY KEY(run_id,turn));
          CREATE TABLE IF NOT EXISTS analysis_position_inbox (run_id TEXT NOT NULL, turn INTEGER NOT NULL, result TEXT NOT NULL, PRIMARY KEY(run_id,turn));
          CREATE TABLE IF NOT EXISTS analysis_candidates (run_id TEXT NOT NULL, turn INTEGER NOT NULL, vertex TEXT NOT NULL, result TEXT NOT NULL, PRIMARY KEY(run_id,turn,vertex));")?;
        Ok(Self { db })
    }
    /// A queue entry or a prepared request can start fresh, but a saved weak
    /// run must never acquire results from a second process.
    pub(crate) fn start_fresh(&self, job: &GameAnalysis, config: &KataGoConfiguration,
        stop: &AtomicBool, waiting: Waiting) -> Result<(GameAnalysis, Option<StartedEngine>)> {
        let exists: bool = self.db.query_row("SELECT EXISTS(SELECT 1 FROM analysis_runs WHERE id=?1)",
            [&job.run_id], |row| row.get(0))?;
        if exists || !job.results.is_empty() {
            bail!("Incomplete remote identity. Start a new analysis or clear the queue. Saved results are kept.");
        }
        let (mut checked, started) = identify_run(job.request.clone(), job.title.clone(), config, stop, job.focus_turn, waiting)?;
        // Reject visible changes even for an unstarted job. Always use the new
        // session's provenance and ID, regardless of which fields are missing.
        if job.provenance.identity() != checked.provenance.identity()
            || job.provenance.remote.as_ref().map(|r| &r.name) != checked.provenance.remote.as_ref().map(|r| &r.name) {
            bail!("Remote engine details changed. Start a new analysis or clear the queue.");
        }
        checked.provenance.origin = job.provenance.origin.clone();
        Ok((checked, started))
    }

    pub fn restore(&self, mut run: GameAnalysis) -> Result<GameAnalysis> {
        let inserted = self.db.execute("INSERT OR IGNORE INTO analysis_runs VALUES (?1,?2)", params![run.run_id, serde_json::to_string(&run)?])?;
        let header: String = self.db.query_row("SELECT header FROM analysis_runs WHERE id=?1", [&run.run_id], |r| r.get(0))?;
        let saved: GameAnalysis = serde_json::from_str(&header)?;
        if inserted == 0 && (run.provenance.remote.is_some() || saved.provenance.remote.is_some())
            && (run.provenance.remote.is_none() || saved.provenance.remote.is_none()
                || run.provenance.incomplete_remote() || saved.provenance.incomplete_remote()
                || run.provenance.identity() != saved.provenance.identity()
                || run.provenance.policy != saved.provenance.policy
                || run.provenance.score_perspective != saved.provenance.score_perspective) {
            bail!("Remote identity cannot be confirmed. Start a new analysis. Saved results are kept.");
        }
        // Keep original provenance when resuming the exact same input and settings.
        run.provenance = saved.provenance;
        self.read_results(run)
    }
    fn read_results(&self, mut run: GameAnalysis) -> Result<GameAnalysis> {
        run.results.clear();
        run.refinements.clear();
        let mut query = self.db.prepare("SELECT result FROM analysis_positions WHERE run_id=?1 ORDER BY turn")?;
        let rows = query.query_map([&run.run_id], |r| r.get::<_, String>(0))?;
        for row in rows { run.results.push(serde_json::from_str(&row?)?); }
        for (turn, result) in run.results.iter().enumerate() {
            if run.focus_turn.is_some() && turn > 0 { bail!("Invalid saved single-position analysis"); }
            validate_result(&run.request, run.focus_turn.map(|t| t as usize).unwrap_or(turn), result)?;
        }
        let mut query = self.db.prepare("SELECT turn,vertex,result FROM analysis_candidates WHERE run_id=?1 ORDER BY turn,vertex")?;
        let mut rows = query.query([&run.run_id])?;
        while let Some(row) = rows.next()? {
            let (Ok(turn), Ok(vertex), Ok(json)) = (row.get::<_, u32>(0), row.get::<_, String>(1), row.get::<_, String>(2)) else { continue };
            let Ok(refinement) = serde_json::from_str::<CandidateRefinement>(&json) else { continue };
            if refinement.turn == turn && serde_json::from_str(&vertex).ok() == Some(refinement.candidate.vertex) {
                run.refinements.push(refinement);
            }
        }
        run.validate_candidates();
        Ok(run)
    }
    /// Record the engine's reported version in a saved run's header. Only the
    /// version is filled in; the run's identity and results are unchanged.
    pub fn record_version(&self, run: &mut GameAnalysis, version: &crate::EngineVersion) -> Result<()> {
        if !run.provenance.record_version(version) { return Ok(()); }
        let header: String = self.db.query_row("SELECT header FROM analysis_runs WHERE id=?1", [&run.run_id], |r| r.get(0))?;
        let mut saved: GameAnalysis = serde_json::from_str(&header)?;
        if saved.provenance.record_version(version) {
            self.db.execute("UPDATE analysis_runs SET header=?2 WHERE id=?1", params![run.run_id, serde_json::to_string(&saved)?])?;
        }
        Ok(())
    }
    pub fn load(&self, run_id: &str) -> Result<GameAnalysis> {
        let header: String = self.db.query_row("SELECT header FROM analysis_runs WHERE id=?1", [run_id], |r| r.get(0))?;
        self.read_results(serde_json::from_str(&header)?)
    }
    /// Copy all selected runs from one SQLite read transaction, without touching
    /// the live checkpoints. Even an active batch cannot mix versions here.
    pub fn freeze_latest(path: &Path, positions: &[crate::katago::AnalysisPosition]) -> Result<Vec<Option<GameAnalysis>>> {
        Ok(Self::freeze_selected(path, positions, &[], standard_profile())?.0)
    }
    pub(crate) fn freeze_selected(path: &Path, positions: &[crate::katago::AnalysisPosition], komis: &[Option<f32>],
        profile: StandardProfile) -> Result<(Vec<Option<GameAnalysis>>, Vec<bool>)> {
        if !path.is_file() { return Ok((vec![None; positions.len()], vec![false; positions.len()])); }
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("BEGIN")?;
        let store = Self { db };
        let copied = (|| {
            let coverage = store.select_profile(positions, komis, profile)?;
            let different = coverage.iter().map(|s| s.as_ref().is_some_and(|c| !c.included)).collect();
            let runs = coverage.into_iter().map(|s| s.filter(|c| c.included)
                .map(|c| store.load(&c.run_id)).transpose()).collect::<Result<Vec<_>>>()?;
            Ok((runs, different))
        })();
        store.db.execute_batch("ROLLBACK")?;
        copied
    }
    /// Find the preferred whole game or newest focused report for the exact game history and scope.
    /// Reading saved evidence must not require installed engine files.
    pub fn latest_for_position(&self, position: &crate::katago::AnalysisPosition,
        focus_turn: Option<u32>) -> Result<Option<GameAnalysis>> {
        if focus_turn.is_none() {
            return self.latest_whole_game_ids(std::slice::from_ref(position))?.pop().flatten()
                .map(|id| self.load(&id)).transpose();
        }
        let mut query = self.db.prepare("SELECT header FROM analysis_runs r
            WHERE EXISTS (SELECT 1 FROM analysis_positions p WHERE p.run_id=r.id)")?;
        let rows = query.query_map([], |r| r.get::<_, String>(0))?;
        let mut latest: Option<GameAnalysis> = None;
        for row in rows {
            let run: GameAnalysis = serde_json::from_str(&row?)?;
            let request = &run.request;
            if run.focus_turn != focus_turn || request.board_size != position.board_size
                || request.initial_player != position.initial_player
                || request.initial_stones != position.initial_stones || request.moves != position.moves {
                continue;
            }
            if latest.as_ref().is_none_or(|previous|
                (run.provenance.created_at, &run.run_id) > (previous.provenance.created_at, &previous.run_id)) {
                latest = Some(run);
            }
        }
        latest.map(|run| self.load(&run.run_id)).transpose()
    }
    /// Scan headers once for a bounded report selection; load position data separately.
    pub fn latest_whole_game_ids(&self, positions: &[crate::katago::AnalysisPosition]) -> Result<Vec<Option<String>>> {
        Ok(self.select(positions, &[])?.into_iter().map(|s| s.map(|c| c.run_id)).collect())
    }

    fn save_candidate(&self, run: &GameAnalysis, refinement: &CandidateRefinement) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO analysis_candidates VALUES (?1,?2,?3,?4)",
            params![run.run_id, refinement.turn, serde_json::to_string(&refinement.candidate.vertex)?,
                serde_json::to_string(refinement)?])?;
        Ok(())
    }
    pub fn save_position(&self, run: &GameAnalysis, result: &AnalysisResult) -> Result<()> {
        if run.complete() { bail!("Analysis is already complete"); }
        validate_result(&run.request, run.next_turn(), result)?;
        let mut result = result.clone();
        result.check_position(&run.request);
        self.db.execute("INSERT INTO analysis_positions VALUES (?1,?2,?3)", params![run.run_id, result.turn_number, serde_json::to_string(&result)?])?;
        Ok(())
    }

    /// Completed replies beyond a gap are durable, but not yet part of the
    /// contiguous report. Existing readers and saved-run identities stay valid.
    fn completed_ahead(&self, run: &GameAnalysis) -> Result<BTreeMap<usize, AnalysisResult>> {
        let mut query = self.db.prepare("SELECT turn,result FROM analysis_position_inbox WHERE run_id=?1 ORDER BY turn")?;
        let rows = query.query_map([&run.run_id], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))?;
        let mut pending = BTreeMap::new();
        for row in rows {
            let (turn, json) = row?;
            let turn = turn as usize;
            let mut result: AnalysisResult = serde_json::from_str(&json)?;
            result.check_position(&run.request);
            validate_result(&run.request, turn, &result)?;
            if run.complete() || turn < run.next_turn() || run.focus_turn.is_some_and(|focus| turn != focus as usize) {
                bail!("Invalid pending analysis at position {turn}");
            }
            pending.insert(turn, result);
        }
        Ok(pending)
    }

    /// Store each full reply immediately and atomically advance any contiguous
    /// prefix. A crash cannot leave a result in neither table or in both tables.
    fn checkpoint_reply(&self, run: &mut GameAnalysis,
        pending: &mut BTreeMap<usize, AnalysisResult>, incoming: Option<AnalysisResult>,
    ) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        if let Some(mut result) = incoming {
            result.check_position(&run.request);
            let turn = result.turn_number as usize;
            validate_result(&run.request, turn, &result)?;
            if run.complete() || turn < run.next_turn() || pending.contains_key(&turn)
                || run.focus_turn.is_some_and(|focus| turn != focus as usize) {
                bail!("Duplicate or unexpected analysis at position {turn}");
            }
            tx.execute("INSERT INTO analysis_position_inbox VALUES (?1,?2,?3)",
                params![run.run_id, result.turn_number, serde_json::to_string(&result)?])?;
            pending.insert(turn, result);
        }
        let mut promoted = Vec::new();
        for offset in 0..run.total().saturating_sub(run.results.len()) {
            let turn = run.next_turn() + offset;
            let Some(result) = pending.get(&turn) else { break; };
            // Promote the original payload, even when a historical candidate was filtered on read.
            tx.execute("INSERT INTO analysis_positions SELECT run_id,turn,result FROM analysis_position_inbox WHERE run_id=?1 AND turn=?2",
                params![run.run_id, result.turn_number])?;
            tx.execute("DELETE FROM analysis_position_inbox WHERE run_id=?1 AND turn=?2", params![run.run_id, result.turn_number])?;
            promoted.push(turn);
        }
        tx.commit()?;
        for turn in promoted { run.results.push(pending.remove(&turn).expect("committed result")); }
        Ok(())
    }
}

/// Search AFTER the chosen move. Preserve all earlier moves for ko/history,
/// and keep the whole-game estimates separate from this focused investigation.
fn candidate_request(run: &GameAnalysis, turn: u32, vertex: crate::katago::AnalysisVertex, visits: u64) -> Result<AnalysisRequest> {
    let original = run.results.iter().find(|r| r.turn_number == turn).context("This position has not been analysed")?;
    let candidate = original.candidates.iter().find(|c| c.vertex == vertex);
    let previous_visits = run.refinements.iter().find(|r| r.turn == turn && r.candidate.vertex == vertex)
        .map(|r| r.candidate.visits).unwrap_or(candidate.map(|c| c.visits).unwrap_or(0));
    if visits <= previous_visits || !(10..=100_000).contains(&visits) {
        bail!("Choose more than {previous_visits} visits, up to 100000");
    }
    let mut request = run.request.clone();
    request.id = format!("candidate-{}-{turn}", run.run_id);
    request.moves.truncate(turn as usize);
    request.moves.push(crate::katago::AnalysisMove { colour: original.current_player, vertex });
    request.max_visits = visits;
    Ok(request)
}

fn candidate_from_reply(turn: u32, vertex: crate::katago::AnalysisVertex, result: &AnalysisResult,
    provenance: Provenance) -> CandidateRefinement {
    let mut line = vec![vertex];
    if !result.missing_preferences.reply && let Some(reply) = result.candidates.iter().max_by_key(|c| c.visits) {
        if reply.principal_variation.is_empty() { line.push(reply.vertex); }
        else { line.extend_from_slice(&reply.principal_variation); }
    }
    CandidateRefinement { turn, provenance, candidate: crate::katago::AnalysisCandidate {
        vertex, visits: result.visits, score_lead: result.score_lead, win_rate: result.win_rate,
        principal_variation: line,
    }}
}

pub fn analyse_candidate(run_id: &str, turn: u32, vertex: crate::katago::AnalysisVertex,
    visits: u64, config: &KataGoConfiguration, store: &AnalysisStore, stop: &AtomicBool) -> Result<GameAnalysis> {
    analyse_candidate_with(run_id, turn, vertex, visits, config, store, stop, &mut |_| {})
}

/// `analyse_candidate`, telling `waiting` what the engine is doing while it starts.
#[allow(clippy::too_many_arguments)]
pub fn analyse_candidate_with(run_id: &str, turn: u32, vertex: crate::katago::AnalysisVertex, visits: u64,
    config: &KataGoConfiguration, store: &AnalysisStore, stop: &AtomicBool, waiting: Waiting) -> Result<GameAnalysis> {
    let mut run = store.load(run_id)?;
    if run.provenance.incomplete_remote() {
        bail!("Incomplete remote identity. This saved analysis cannot be deepened.");
    }
    let request = candidate_request(&run, turn, vertex, visits)?;
    // Refuse to silently mix results from a changed engine, network or configuration.
    let (mut identified, engine) = identify_run(run.request.clone(), run.title.clone(), config, stop, run.focus_turn, waiting)?;
    if identified.provenance.incomplete_remote() {
        bail!("Incomplete remote identity. Cannot verify the engine for this candidate.");
    }
    if identified.run_id != run.run_id {
        if run.provenance.remote.is_some() && identified.provenance.remote.is_some() {
            bail!("The remote engine has changed since this analysis ({}). Reanalyse the game before deepening a candidate.",
                run.provenance.engine_change(&identified.provenance));
        }
        bail!("Engine, network or configuration changed. Reanalyse the game before deepening a candidate.");
    }
    if stop.load(Ordering::Relaxed) { bail!("Candidate analysis stopped; previous results retained"); }
    let mut wait = EngineWait::new();
    let worker = match engine {
        Some(engine) => {
            wait.answered(engine.process.messages().latest());
            KataGoWorker::with_process(engine.process)?
        }
        None => KataGoWorker::start(config)?,
    };
    worker.submit_latest(request.clone())?;
    let started = Instant::now();
    let result = loop {
        if let Some(status) = wait.status(worker.latest_message()) { waiting(&status); }
        if stop.load(Ordering::Relaxed) {
            worker.cancel_all()?;
            bail!("Candidate analysis stopped; previous results retained");
        }
        if started.elapsed() > Duration::from_secs(1800) { bail!("Candidate analysis timed out; previous results retained"); }
        match worker.try_recv() {
            Ok(KataGoWorkerEvent::Analysis { request_id, outcome }) => {
                if request_id != request.id { bail!("Unexpected candidate analysis response"); }
                match outcome {
                    AnalysisOutcome::Complete(result) => break result,
                    AnalysisOutcome::Terminated => bail!("Candidate analysis stopped; previous results retained"),
                }
            }
            Ok(KataGoWorkerEvent::Identified(version)) => { identified.provenance.record_version(&version); }
            Ok(KataGoWorkerEvent::Error { message, .. }) => bail!("{message}"),
            Err(TryRecvError::Disconnected) => bail!("KataGo worker disconnected"),
            Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(50)),
        }
    };
    validate_result(&request, request.moves.len(), &result)?;
    if stop.load(Ordering::Relaxed) { bail!("Candidate analysis stopped; previous results retained"); }
    let mut refinement = candidate_from_reply(turn, vertex, &result, identified.provenance);
    if !refinement.candidate.validate(request.board_size, request.board_at(turn).as_ref(), result.current_player.opponent()) {
        bail!("Invalid candidate analysis");
    }
    store.save_candidate(&run, &refinement)?;
    run.refinements.retain(|r| !(r.turn == turn && r.candidate.vertex == vertex));
    run.refinements.push(refinement);
    Ok(run)
}

fn validate_result(request: &AnalysisRequest, turn: usize, result: &AnalysisResult) -> Result<()> {
    if turn > request.moves.len() || result.turn_number as usize != turn || result.is_during_search
       || !result.score_lead.is_finite() || !result.win_rate.is_finite() || !(0.0..=1.0).contains(&result.win_rate) {
        bail!("Invalid or out-of-order saved analysis at position {turn}");
    }
    let expected = request.moves.get(turn).map(|m| m.colour)
        .or_else(|| request.moves.last().map(|m| m.colour.opponent())).unwrap_or(request.initial_player);
    if result.current_player != expected { bail!("KataGo side-to-move mismatch at position {turn}"); }
    Ok(())
}

/// Callback runs on the background thread; false means the owning UI has gone.
/// Completed positions are committed before progress is reported. Resume uses
/// exactly matching game history, settings, and file-content identities.
pub fn analyse_game(run: GameAnalysis, config: &KataGoConfiguration, store: &AnalysisStore,
    stop: &AtomicBool, progress: impl FnMut(&GameAnalysis, &str) -> bool) -> Result<GameAnalysis> {
    analyse_game_with(run, None, config, store, stop, progress, &mut |_| {})
}

/// `analyse_game`, using `engine` if it is already started for `config`, as
/// `identify_run` returns a remote engine. Without one, a remote engine is
/// started and identified again, and refused if it no longer matches the run
/// (for example after `prepare` and a change of network). The engine is closed when done,
/// and at once if the run is already complete. `waiting` hears what the
/// engine is doing while Bermuda waits for it.
pub fn analyse_game_with(mut run: GameAnalysis, engine: Option<StartedEngine>, config: &KataGoConfiguration,
    store: &AnalysisStore, stop: &AtomicBool, mut progress: impl FnMut(&GameAnalysis, &str) -> bool,
    waiting: Waiting) -> Result<GameAnalysis> {
    let engine = if run.provenance.incomplete_remote() && engine.is_none() {
        let (fresh, started) = store.start_fresh(&run, config, stop, waiting)?;
        run = fresh;
        started
    } else { engine };
    if let Some(started) = &engine {
        if started.run_id.as_ref() != Some(&run.run_id) {
            bail!("The started engine belongs to a different analysis. Saved results are kept.");
        }
    }
    run = store.restore(run)?;
    let mut pending = store.completed_ahead(&run)?;
    if !pending.is_empty() { store.checkpoint_reply(&mut run, &mut pending, None)?; }
    if !progress(&run, "Saved results loaded") || run.complete() || stop.load(Ordering::Relaxed) { return Ok(run); }
    // A separate process keeps interactive submit_latest/cancellation unchanged.
    // Engine thread and neural batch settings are still supplied by its config.
    let mut wait = EngineWait::new();
    let mut engine = match engine {
        Some(engine) => {
            store.record_version(&mut run, &engine.version)?;
            wait.answered(engine.process.messages().latest());
            engine.process
        }
        // A remote engine (or a remote run) is checked afresh, as a deeper
        // candidate is: its results must not be saved under another identity.
        None if run.provenance.remote.is_some() || matches!(config.engine, KataGoEngine::Remote { .. }) => {
            let (identified, engine) = identify_run(run.request.clone(), run.title.clone(), config, stop, run.focus_turn, waiting)?;
            if identified.provenance.incomplete_remote() {
                bail!("Incomplete remote identity. Cannot resume this analysis. Saved positions are kept.");
            }
            if identified.run_id != run.run_id {
                if run.provenance.remote.is_some() && identified.provenance.remote.is_some() {
                    bail!("The remote engine has changed since this analysis was identified ({}); saved positions are kept.",
                        run.provenance.engine_change(&identified.provenance));
                }
                bail!("Engine, network or configuration changed since this analysis was identified; saved positions are kept.");
            }
            let engine = engine.context("A remote engine was not started")?;
            store.record_version(&mut run, &engine.version)?;
            wait.answered(engine.process.messages().latest());
            engine.process
        }
        None => { let mut process = KataGoProcess::start(config)?; process.request_identity()?; process }
    };
    let limit = if run.focus_turn.is_some() { 1 } else { 2 };
    let end = run.focus_turn.map(|t| t as usize + 1).unwrap_or(run.total());
    let mut next = run.next_turn();
    let mut active: BTreeMap<usize, (AnalysisRequest, Instant)> = BTreeMap::new();
    let mut warnings = HashMap::new();
    let mut stopping_since = None;
    let mut notify_progress = true;
    loop {
        if stopping_since.is_none() && let Some(status) = wait.status(engine.messages().latest()) { waiting(&status); }
        if (stop.load(Ordering::Relaxed) || !notify_progress) && stopping_since.is_none() {
            stopping_since = Some(Instant::now());
            for (turn, (request, _)) in &active {
                // Even if the engine has just exited, drain any full replies it
                // already sent. Drop forcibly reaps an unresponsive engine.
                let _ = engine.control().terminate(&format!("pause-{turn}"), &request.id);
            }
        }
        if let Some(since) = stopping_since {
            if active.is_empty() || since.elapsed() >= Duration::from_secs(2) { break; }
        } else {
            while active.len() < limit && next < end && !stop.load(Ordering::Relaxed) {
                let turn = next;
                next += 1;
                if turn < run.next_turn() || pending.contains_key(&turn) { continue; }
                let mut request = run.request.clone();
                request.id = format!("whole-{}-{turn}", run.run_id);
                request.moves.truncate(turn);
                engine.send_analysis(&request)?;
                active.insert(turn, (request, Instant::now()));
            }
            if active.is_empty() { break; }
            for (turn, (_, started)) in &active {
                if started.elapsed() > Duration::from_secs(1800) {
                    bail!("Position {turn} timed out after 30 minutes; saved positions can be resumed");
                }
            }
        }
        let requests: Vec<_> = active.values().map(|(request, _)| request).collect();
        let response = engine.wait_for_any_analysis(&requests, &mut warnings, Duration::from_millis(50));
        if let Some(version) = engine.take_identified() { store.record_version(&mut run, &version)?; }
        let response = match response {
            Ok(response) => response,
            // Pausing an engine that exits instead of acknowledging cancellation
            // still retains everything checkpointed before it closed stdout.
            Err(_) if stopping_since.is_some() => break,
            Err(error) => return Err(error),
        };
        let Some((id, outcome)) = response else { continue; };
        let turn = *active.iter().find(|(_, (r, _))| r.id == id)
            .context("Unexpected whole-game response")?.0;
        active.remove(&turn);
        match outcome {
            AnalysisOutcome::Complete(result) => {
                validate_result(&run.request, turn, &result)?;
                // KataGo can return a partial final reply after terminate.
                if stopping_since.is_some() && result.visits < run.request.max_visits { continue; }
                wait.answered(engine.messages().latest());
                store.checkpoint_reply(&mut run, &mut pending, Some(result))?;
                if notify_progress { notify_progress = progress(&run, "Analysing"); }
            }
            AnalysisOutcome::Terminated if stopping_since.is_some() => {}
            AnalysisOutcome::Terminated => bail!("Position {turn} was terminated unexpectedly; saved positions can be resumed"),
        }
    }
    if run.complete() { engine.shutdown()?; }
    Ok(run)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::katago::{AnalysisMove, AnalysisVertex};
    fn fixture(dir: &Path) -> (KataGoConfiguration, AnalysisRequest) {
        for name in ["engine", "network", "config"] { std::fs::write(dir.join(name), name).unwrap(); }
        (KataGoConfiguration::new(dir.join("engine"), dir.join("network"), dir.join("config"), dir),
         AnalysisRequest { id: "test".into(), board_size: 19, rules: "japanese".into(), komi: 6.5,
             initial_stones: vec![], initial_player: Colour::Black,
             moves: vec![AnalysisMove { colour: Colour::Black, vertex: AnalysisVertex::Pass }, AnalysisMove { colour: Colour::White, vertex: AnalysisVertex::Pass }], max_visits: 10 })
    }
    fn result(turn: u32, score: f64) -> AnalysisResult {
        AnalysisResult { missing_preferences: Default::default(), id: "test".into(), turn_number: turn, current_player: if turn % 2 == 0 { Colour::Black } else { Colour::White }, score_lead: score, win_rate: 0.5, visits: 10, candidates: vec![], is_during_search: false, warnings: vec![] }
    }
    fn pass_candidate() -> crate::katago::AnalysisCandidate {
        crate::katago::AnalysisCandidate { vertex: AnalysisVertex::Pass, visits: 1,
            score_lead: -2.0, win_rate: 0.4, principal_variation: vec![AnalysisVertex::Pass] }
    }
    #[test]
    fn historical_candidate_damage_is_local_and_preserved_through_promotion() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, mut request) = fixture(temp.path());
        let point = |x| AnalysisVertex::Point(crate::katago::AnalysisPoint { x, y: 0 });
        request.moves[0].vertex = point(0);
        let store = AnalysisStore::open(&temp.path().join("test.sqlite3"))?;
        let mut run = store.restore(prepare(request, "Test".into(), &config, &AtomicBool::new(false))?)?;
        let mut saved = serde_json::json!(result(1, 3.0));
        let mut occupied = pass_candidate();
        occupied.vertex = point(0);
        occupied.visits = 50;
        let mut alternative = pass_candidate();
        alternative.principal_variation.push(point(0));
        let mut outside = pass_candidate();
        outside.vertex = point(19);
        saved["candidates"] = serde_json::json!([occupied, {"visits":2}, alternative, outside]);
        let original = saved.to_string();
        store.db.execute("INSERT INTO analysis_position_inbox VALUES (?1,1,?2)", params![run.run_id, original])?;
        let mut pending = store.completed_ahead(&run)?;
        assert_eq!(pending[&1].candidates, [crate::AnalysisCandidate {
            principal_variation: vec![], ..pass_candidate()
        }]);
        let mut first = result(0, 2.0);
        let mut invalid = pass_candidate();
        invalid.score_lead = f64::INFINITY;
        first.candidates = vec![invalid, pass_candidate()];
        store.checkpoint_reply(&mut run, &mut pending, Some(first))?;
        let reply = &run.results[1];
        assert!(reply.first_candidate().is_none() && reply.missing_preferences.review);
        let refinement = candidate_from_reply(0, point(0), reply, run.provenance.clone());
        assert_eq!(refinement.candidate.principal_variation, [point(0)]);
        store.save_candidate(&run, &refinement)?;
        let mut bad = refinement.clone();
        bad.candidate.vertex = AnalysisVertex::Pass;
        bad.candidate.win_rate = -0.1;
        store.save_candidate(&run, &bad)?;
        store.db.execute("INSERT INTO analysis_candidates VALUES (?1,1,'bad','{')", [&run.run_id])?;
        let loaded = store.load(&run.run_id)?;
        assert_eq!(loaded.results, run.results);
        assert_eq!(loaded.results[0].candidates, [pass_candidate()]);
        assert!(loaded.results[0].first_candidate().is_none());
        assert_eq!(loaded.refinements.len(), 1);
        assert_eq!(loaded.refinements[0].candidate, refinement.candidate);
        let stored: String = store.db.query_row("SELECT result FROM analysis_positions WHERE turn=1", [], |r| r.get(0))?;
        assert_eq!(stored, original);
        assert_eq!(store.db.query_row("SELECT count(*) FROM analysis_candidates", [], |r| r.get::<_, i64>(0))?, 3);
        Ok(())
    }

    #[test]
    fn decisions_keep_player_perspective_and_already_unlikely_context() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = fixture(temp.path());
        let mut run = prepare(request, "Context".into(), &config, &AtomicBool::new(false))?;
        let mut before = result(0, 20.0); before.win_rate = 0.8;
        let mut middle = result(1, 30.0); middle.win_rate = 0.99;
        let mut after = result(2, 100.0); after.win_rate = 0.999;
        run.results = vec![before, middle, after];
        let decisions = run.decisions();
        assert_eq!(decisions[0]["player"], "Black");
        assert_eq!(decisions[0]["estimated_loss"], -10.0);
        assert_eq!(decisions[1]["player"], "White");
        assert_eq!(decisions[1]["estimated_loss"], 70.0);
        assert_eq!(decisions[1]["score_before"], -30.0);
        assert_eq!(decisions[1]["score_after"], -100.0);
        assert!((decisions[1]["win_before"].as_f64().unwrap() - 0.01).abs() < 1e-10);
        assert!((decisions[1]["win_loss"].as_f64().unwrap() - 0.9).abs() < 1e-10);
        assert_eq!(decisions[1]["already_unlikely"], true);
        assert_eq!(decisions[1]["actual_move"], "Pass");
        // Late 70-point loss is not a five-percentage-point turning point.
        assert!(decisions[1]["win_loss"].as_f64().unwrap() < 5.0);
        Ok(())
    }

    #[test]
    fn reporting_profile_preserves_exact_checkpoints_and_complete_standard_runs() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, mut request) = fixture(temp.path());
        request.max_visits = 1024;
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("runs.sqlite3"))?;
        let position = crate::katago::AnalysisPosition {
            board_size: request.board_size, initial_stones: request.initial_stones.clone(),
            initial_player: request.initial_player, moves: request.moves.clone(), current_player: Colour::Black,
        };
        let prepare_run = |request| -> Result<GameAnalysis> {
            let mut run = prepare(request, "Game".into(), &config, &stop)?;
            run.provenance.katago_version = Some("1.16".into());
            Ok(run)
        };
        let config_path = temp.path().join("config");
        std::fs::write(&config_path, "numAnalysisThreads=1\nrootNoiseEnabled=false")?;
        let base = store.restore(prepare_run(request.clone())?)?;
        for t in 0..3 { store.save_position(&store.load(&base.run_id)?, &result(t, 0.0))?; }
        let profile = StandardProfile { visits: 1024, reference: Some(base.provenance.clone()), ..Default::default() };
        let choose = |profile, komi| -> Result<AnalysisCoverage> {
            Ok(store.select_profile(std::slice::from_ref(&position), &[komi], profile)?.remove(0).unwrap())
        };
        let mut deep = request.clone();
        deep.max_visits = 10000;
        let mut investigation = prepare_run(deep)?;
        investigation.provenance.created_at += 1;
        let investigation = store.restore(investigation)?;
        store.save_position(&investigation, &result(0, 1.0))?;
        let prefer_partial = StandardProfile { visits: 10000, ..profile.clone() };
        let chosen = choose(prefer_partial.clone(), None)?;
        assert_eq!(chosen.run_id, base.run_id);
        assert!(chosen.included && !chosen.compatible);
        assert!(!choose(StandardProfile { strict: true, ..prefer_partial }, None)?.included);
        for t in 1..3 { store.save_position(&store.load(&investigation.run_id)?, &result(t, 1.0))?; }
        assert_eq!(choose(profile.clone(), None)?.run_id, base.run_id);
        assert_eq!(store.alternatives(&position)?.len(), 2);
        assert!(!choose(profile.clone(), Some(7.5))?.included);
        assert!(!choose(StandardProfile { rules: "aga".into(), ..profile.clone() }, None)?.included);
        assert_eq!(choose(StandardProfile { visits: 10000, ..profile.clone() }, None)?.run_id, investigation.run_id);

        std::fs::write(&config.executable, "GPU rebuild")?;
        std::fs::write(&config_path, "numAnalysisThreads=4\nrootNoiseEnabled=false")?;
        let rebuilt = store.restore(prepare_run(request.clone())?)?;
        assert_ne!(base.run_id, rebuilt.run_id);
        assert!(rebuilt.results.is_empty());
        assert!(base.provenance.reporting_compatible(&rebuilt.provenance));
        let mut other = rebuilt.provenance.clone();
        other.katago_version = Some("1.17".into());
        let changed = choose(StandardProfile { reference: Some(other.clone()), ..profile.clone() }, None)?;
        assert!(changed.included && !changed.compatible && changed.version_changed);
        other.katago_version = None;
        assert!(!base.provenance.reporting_compatible(&other));
        other = base.provenance.clone();
        other.network_sha256.clear();
        assert!(!other.reporting_compatible(&other));
        other = base.provenance.clone();
        other.policy += 1;
        assert!(!base.provenance.reporting_compatible(&other));
        other = base.provenance.clone();
        other.score_perspective = "White".into();
        assert!(!base.provenance.reporting_compatible(&other));
        std::fs::write(&config_path, "numAnalysisThreads=4\nrootNoiseEnabled=true")?;
        assert!(!base.provenance.reporting_compatible(&prepare_run(request.clone())?.provenance));
        std::fs::write(&config_path, "numAnalysisThreads=4\nrootNoiseEnabled=false")?;
        std::fs::write(temp.path().join("network"), "other model")?;
        assert!(!base.provenance.reporting_compatible(&prepare_run(request)?.provenance));
        assert!(store.load(&base.run_id)?.complete());
        Ok(())
    }

    #[test]
    fn catalogue_coverage_prefers_complete_whole_game_without_an_engine() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("analysis.sqlite3");
        let (config, request) = fixture(temp.path());
        let position = crate::katago::AnalysisPosition {
            board_size: request.board_size, initial_stones: request.initial_stones.clone(),
            initial_player: request.initial_player, moves: request.moves.clone(), current_player: Colour::Black,
        };
        assert!(AnalysisStore::coverage(&path, &[position.clone()])?[0].is_none());
        assert!(!path.exists(), "Listing games must not create an analysis database");
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&path)?;
        let mut older = prepare(request.clone(), "Game".into(), &config, &stop)?;
        older.provenance.created_at = 1;
        older = store.restore(older)?;
        for turn in 0..older.total() {
            store.save_position(&older, &result(turn as u32, 2.0))?;
            older = store.restore(older)?;
        }
        let coverage = AnalysisStore::coverage(&path, &[position.clone()])?[0].clone().unwrap();
        assert_eq!(coverage.completed, coverage.total);
        let mut changed = request.clone(); changed.max_visits += 100;
        let mut newer = prepare(changed, "New run".into(), &config, &stop)?;
        newer.provenance.created_at = 2;
        newer = store.restore(newer)?;
        // Merely identifying a run does not hide the previous saved results.
        assert_eq!(AnalysisStore::coverage(&path, &[position.clone()])?[0].as_ref().unwrap().run_id, older.run_id);
        store.save_position(&newer, &result(0, 3.0))?;
        let focused = store.restore(prepare_position(request, "Position".into(), &config, &stop, 1)?)?;
        store.save_position(&focused, &result(1, 4.0))?;
        std::fs::remove_file(&config.executable)?;
        std::fs::remove_file(temp.path().join("network"))?;
        let mut different = position.clone(); different.moves.pop();
        let coverage = AnalysisStore::coverage(&path, &[position.clone(), different, position])?;
        for saved in [&coverage[0], &coverage[2]] {
            let saved = saved.as_ref().unwrap();
            assert_eq!(saved.run_id, older.run_id);
            assert_eq!(saved.completed, older.total());
            assert_eq!(saved.total, newer.total());
        }
        assert!(coverage[1].is_none());
        Ok(())
    }

    #[test]
    fn saved_report_discovery_matches_history_and_scope_without_engine_files() -> Result<()> {
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path());
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let mut older = prepare(request.clone(), "Game".into(), &config, &stop)?;
        older.provenance.created_at = 1;
        older = store.restore(older)?;
        store.save_position(&older, &result(0, 2.0))?;
        let mut changed = request.clone(); changed.max_visits = 100;
        let mut newer = prepare(changed, "Game".into(), &config, &stop)?;
        newer.provenance.created_at = 2;
        newer = store.restore(newer)?;
        store.save_position(&newer, &result(0, 3.0))?;
        let focused = store.restore(prepare_position(request.clone(), "Game".into(), &config, &stop, 1)?)?;
        store.save_position(&focused, &result(1, 4.0))?;
        let mut position = crate::katago::AnalysisPosition {
            board_size: request.board_size, initial_stones: request.initial_stones.clone(),
            initial_player: request.initial_player, moves: request.moves.clone(),
            current_player: Colour::Black,
        };
        std::fs::remove_file(&config.executable)?;
        std::fs::remove_file(temp.path().join("network"))?;
        std::fs::remove_file(temp.path().join("config"))?;
        assert_eq!(store.latest_for_position(&position, None)?.unwrap().run_id, older.run_id.clone().min(newer.run_id.clone()));
        assert_eq!(store.latest_whole_game_ids(&[position.clone()])?, vec![Some(older.run_id.clone().min(newer.run_id.clone()))]);
        assert_eq!(store.latest_for_position(&position, Some(1))?.unwrap().run_id, focused.run_id);
        assert!(store.latest_for_position(&position, Some(0))?.is_none());
        position.moves.pop();
        assert!(store.latest_for_position(&position, None)?.is_none());
        assert_eq!(store.latest_whole_game_ids(&[position])?, vec![None]);
        Ok(())
    }
    #[test]
    fn candidate_search_keeps_history_side_to_move_and_black_perspective() -> Result<()> {
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path());
        let mut run = prepare(request, "Game".into(), &config, &AtomicBool::new(false))?;
        run.results = vec![result(0, 2.0), result(1, 4.0)];
        run.results[1].candidates.push(pass_candidate());
        let request = candidate_request(&run, 1, AnalysisVertex::Pass, 1000)?;
        assert_eq!(request.moves.len(), 2);
        assert_eq!(request.moves[0], run.request.moves[0]);
        assert_eq!(request.moves[1].colour, Colour::White);
        assert_eq!(request.moves[1].vertex, AnalysisVertex::Pass);
        assert_eq!(request.max_visits, 1000);
        assert_eq!(request.komi, run.request.komi);
        assert!(candidate_request(&run, 1, AnalysisVertex::Pass, 1).is_err());
        let mut reply = result(2, 6.0);
        reply.win_rate = 0.8; reply.visits = 1000;
        reply.candidates.push(pass_candidate());
        let refined = candidate_from_reply(1, AnalysisVertex::Pass, &reply, run.provenance.clone());
        assert_eq!(refined.candidate.score_lead, 6.0); // no sign flip for White's candidate
        assert_eq!(refined.candidate.win_rate, 0.8);
        assert_eq!(refined.candidate.principal_variation, vec![AnalysisVertex::Pass, AnalysisVertex::Pass]);
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn candidate_search_persists_separately_and_preserves_results_on_cancel_or_changed_engine() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path());
        std::fs::write(&config.executable, r#"#!/usr/bin/env python3
import sys,json
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action'): continue
 with open('candidate-request.json','w') as f: json.dump(r,f)
 print(json.dumps({'id':r['id'],'turnNumber':len(r['moves']),'isDuringSearch':False,'rootInfo':{'currentPlayer':'B','visits':r['maxVisits'],'scoreLead':6,'winrate':0.8},'moveInfos':[{'move':'D4','visits':r['maxVisits'],'scoreLead':6,'winrate':0.8,'pv':['D4','pass']}]}),flush=True)
"#)?;
        std::fs::set_permissions(&config.executable, std::fs::Permissions::from_mode(0o755))?;
        let stop = AtomicBool::new(false);
        let mut run = prepare(request, "Game".into(), &config, &stop)?;
        let path = temp.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&path)?;
        run = store.restore(run)?;
        let first = result(0, 2.0);
        store.save_position(&run, &first)?; run.results.push(first);
        let mut second = result(1, 4.0); second.candidates.push(pass_candidate());
        store.save_position(&run, &second)?; run.results.push(second);
        let refined = analyse_candidate(&run.run_id, 1, AnalysisVertex::Pass, 1000, &config, &store, &stop)?;
        assert_eq!(refined.results, run.results);
        assert_eq!(refined.decisions(), run.decisions());
        assert_eq!(refined.refinements[0].candidate.visits, 1000);
        assert_eq!(refined.refinements[0].candidate.score_lead, 6.0);
        assert_eq!(refined.refinements[0].candidate.principal_variation.len(), 3);
        let sent: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(temp.path().join("candidate-request.json"))?)?;
        assert_eq!(sent["moves"], serde_json::json!([["B","pass"],["W","pass"]]));
        assert_eq!(sent["maxVisits"], 1000);
        drop(store);
        let store = AnalysisStore::open(&path)?;
        assert_eq!(store.load(&run.run_id)?.refinements[0].candidate, refined.refinements[0].candidate);
        stop.store(true, Ordering::Relaxed);
        assert!(analyse_candidate(&run.run_id, 1, AnalysisVertex::Pass, 2000, &config, &store, &stop).is_err());
        stop.store(false, Ordering::Relaxed);
        std::fs::write(temp.path().join("network"), "changed network")?;
        assert!(analyse_candidate(&run.run_id, 1, AnalysisVertex::Pass, 2000, &config, &store, &stop).is_err());
        assert_eq!(store.load(&run.run_id)?.refinements[0].candidate, refined.refinements[0].candidate);
        Ok(())
    }
    #[test]
    fn reopens_partial_results_and_separates_settings_and_networks() -> Result<()> {
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path()); let stop = AtomicBool::new(false);
        let run = prepare(request.clone(), "Game".into(), &config, &stop)?;
        let path = temp.path().join("analysis.sqlite3");
        {
            let store = AnalysisStore::open(&path)?;
            let mut run = store.restore(run.clone())?;
            store.save_position(&run, &result(0, 2.0))?; run.results.push(result(0, 2.0));
            assert!(store.save_position(&run, &result(2, 3.0)).is_err());
            store.save_position(&run, &result(1, -1.0))?;
        }
        let store = AnalysisStore::open(&path)?;
        let restored = store.restore(run.clone())?; assert_eq!(restored.results.len(), 2); assert!(!restored.complete());
        assert_eq!(restored.decisions()[0]["estimated_loss"], 3.0);
        let mut changed = request.clone(); changed.komi = 7.5;
        assert_ne!(prepare(changed, "Game".into(), &config, &stop)?.run_id, run.run_id);
        let mut changed = request.clone(); changed.max_visits = 20;
        assert_ne!(prepare(changed, "Game".into(), &config, &stop)?.run_id, run.run_id);
        std::fs::write(temp.path().join("network"), "new network")?;
        let different = prepare(request, "Game".into(), &config, &stop)?;
        assert_ne!(different.run_id, run.run_id); assert!(store.restore(different)?.results.is_empty());
        Ok(())
    }
    #[test]
    fn score_changes_have_the_movers_perspective_and_keep_negative_values() -> Result<()> {
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path());
        let mut run = prepare(request, "Game".into(), &config, &AtomicBool::new(false))?;
        run.results = vec![result(0, 2.0), result(1, 4.0), result(2, 7.0)];
        assert_eq!(run.decisions()[0]["estimated_loss"], -2.0);
        assert_eq!(run.decisions()[1]["estimated_loss"], 3.0);
        assert!(run.complete()); Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn single_position_search_saves_only_requested_turn_and_supports_deeper_candidates() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path());
        std::fs::write(&config.executable, r#"#!/usr/bin/env python3
import sys,json
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action'): continue
 turn=len(r['moves'])
 player=('W' if r['moves'][-1][0]=='B' else 'B') if turn else r['initialPlayer']
 with open('position-requests.txt','a') as f: f.write(str(turn)+'\n')
 print(json.dumps({'id':r['id'],'turnNumber':turn,'isDuringSearch':False,'rootInfo':{'currentPlayer':player,'visits':r['maxVisits'],'scoreLead':3,'winrate':0.6},'moveInfos':[{'move':'pass','visits':r['maxVisits'],'scoreLead':3,'winrate':0.6,'pv':['pass']}]}),flush=True)
"#)?;
        std::fs::set_permissions(&config.executable, std::fs::Permissions::from_mode(0o755))?;
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let whole = prepare(request.clone(), "Game".into(), &config, &stop)?;
        let single = prepare_position(request.clone(), "Game".into(), &config, &stop, 1)?;
        assert_ne!(single.run_id, whole.run_id);
        assert_ne!(single.run_id, prepare_position(request.clone(), "Game".into(), &config, &stop, 0)?.run_id);
        assert!(prepare_position(request, "Game".into(), &config, &stop, 3).is_err());
        let complete = analyse_game(single.clone(), &config, &store, &stop, |_, _| true)?;
        assert!(complete.complete());
        assert_eq!(complete.total(), 1);
        assert_eq!(complete.results.len(), 1);
        assert_eq!(complete.results[0].turn_number, 1);
        assert!(complete.decisions().is_empty());
        assert_eq!(std::fs::read_to_string(temp.path().join("position-requests.txt"))?, "1\n");
        let refined = analyse_candidate(&single.run_id, 1, AnalysisVertex::Pass, 100, &config, &store, &stop)?;
        assert_eq!(refined.refinements[0].turn, 1);
        assert_eq!(refined.refinements[0].candidate.visits, 100);
        assert_eq!(refined.results, complete.results);
        assert_eq!(std::fs::read_to_string(temp.path().join("position-requests.txt"))?, "1\n2\n");
        // A player's idea need not appear in the engine's candidate list.
        let idea = AnalysisVertex::Point(crate::katago::AnalysisPoint { x: 3, y: 15 });
        let investigated = analyse_candidate(&single.run_id, 1, idea, 100, &config, &store, &stop)?;
        let own = investigated.refinements.iter().find(|r| r.candidate.vertex == idea).unwrap();
        assert_eq!(own.candidate.principal_variation[0], idea);
        assert_eq!(own.candidate.visits, 100);
        assert_eq!(investigated.results, complete.results);
        assert_eq!(std::fs::read_to_string(temp.path().join("position-requests.txt"))?, "1\n2\n2\n");
        // Reload the completed position without starting the engine again.
        std::fs::remove_file(&config.executable)?;
        let restored = analyse_game(single, &config, &store, &stop, |_, _| true)?;
        assert!(restored.complete());
        assert_eq!(restored.refinements[0].candidate, refined.refinements[0].candidate);
        assert!(restored.refinements.iter().any(|r| r.candidate.vertex == idea));
        assert!(store.restore(whole)?.results.is_empty());
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn engine_run_resumes_after_pause_and_reuses_complete_results_without_engine() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path());
        std::fs::write(&config.executable, r#"#!/usr/bin/env python3
import sys,json
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action'): continue
 turn=len(r['moves'])
 with open('requests.txt','a') as f: f.write(str(turn)+'\n')
 print(json.dumps({'id':r['id'],'turnNumber':turn,'isDuringSearch':False,'rootInfo':{'currentPlayer':'B' if turn%2==0 else 'W','visits':10,'scoreLead':2-turn,'winrate':0.5},'moveInfos':[{'move':'pass','visits':10,'scoreLead':2-turn,'winrate':0.5,'pv':['pass']}]}),flush=True)
"#)?;
        std::fs::set_permissions(&config.executable, std::fs::Permissions::from_mode(0o755))?;
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Game".into(), &config, &stop)?;
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let partial = analyse_game(run.clone(), &config, &store, &stop, |r, _| { if r.results.len() == 1 { stop.store(true, Ordering::Relaxed); } true })?;
        // A second full reply may already have arrived when Pause is observed.
        assert!((1..=2).contains(&partial.results.len()));
        stop.store(false, Ordering::Relaxed);
        let complete = analyse_game(run.clone(), &config, &store, &stop, |_, _| true)?;
        assert!(complete.complete());
        assert_eq!(std::fs::read_to_string(temp.path().join("requests.txt"))?, "0\n1\n2\n");
        std::fs::remove_file(&config.executable)?;
        assert!(analyse_game(run, &config, &store, &stop, |_, _| true)?.complete());
        Ok(())
    }

    #[cfg(unix)]
    fn concurrent_fixture(path: &Path) -> Result<(KataGoConfiguration, AnalysisRequest)> {
        use std::os::unix::fs::PermissionsExt;
        let (config, request) = fixture(path);
        std::fs::write(&config.executable, r#"#!/usr/bin/env python3
import sys,json,signal
from pathlib import Path
signal.alarm(8) # A serial client cannot satisfy the normal two-request barrier.
mode=Path('mode.txt').read_text().strip() if Path('mode.txt').exists() else 'normal'
pending={}
def event(kind,turn):
 with open('events.txt','a') as f: f.write(f'{kind} {turn}\n')
def reply(r,visits=None,turn=None):
 t=len(r['moves'])
 print(json.dumps({'id':r['id'],'turnNumber':t if turn is None else turn,'isDuringSearch':False,
  'rootInfo':{'currentPlayer':'B' if t%2==0 else 'W','visits':r['maxVisits'] if visits is None else visits,'scoreLead':2-t,'winrate':0.5},
  'moveInfos':[{'move':'pass','visits':10,'scoreLead':2-t,'winrate':0.5,'pv':['pass']}]}),flush=True)
 event('done',t)
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action'):
  if mode=='unresponsive': continue
  print(json.dumps(r),flush=True)
  old=pending.pop(r.get('terminateId'),None)
  if old:
   event('cancel',len(old['moves']))
   if mode=='pause_prefix': reply(old,visits=1)
   else: print(json.dumps({'id':old['id'],'noResults':True}),flush=True)
  continue
 t=len(r['moves']); event('request',t); pending[r['id']]=r
 if mode=='unresponsive': continue
 if mode=='unknown':
  print(json.dumps({'id':'not-submitted','error':'unexpected'}),flush=True); continue
 if mode=='short': reply(r,visits=1); pending.pop(r['id']); continue
 if mode=='wrong_turn': reply(r,turn=t+1); pending.pop(r['id']); continue
 if mode=='pause_prefix':
  if t==0: reply(r); pending.pop(r['id'])
  continue
 if mode in ('pause_gap','crash_gap'):
  if t==1:
   reply(r); pending.pop(r['id'])
   if mode=='crash_gap':
    first=next(iter(pending.values()))
    print(json.dumps({'id':first['id'],'error':'deliberate failure'}),flush=True)
  continue
 if len(pending)==2 or t==2:
  for q in reversed(list(pending.values())):
   print(json.dumps({'id':q['id'],'warning':f'warning-{len(q["moves"])}'}),flush=True)
   reply(q); pending.pop(q['id'])
"#)?;
        std::fs::set_permissions(&config.executable, std::fs::Permissions::from_mode(0o755))?;
        Ok((config, request))
    }

    #[cfg(unix)]
    #[test]
    fn concurrent_replies_are_bounded_ordered_and_keep_their_warnings() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = concurrent_fixture(temp.path())?;
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Concurrent".into(), &config, &stop)?;
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let complete = analyse_game(run, &config, &store, &stop, |run, _| {
            assert!(run.results.iter().enumerate().all(|(turn, result)| result.turn_number as usize == turn));
            true
        })?;
        assert!(complete.complete());
        assert_eq!(store.load(&complete.run_id)?.results, complete.results);
        for result in &complete.results {
            assert_eq!(result.warnings, vec![format!("KataGo warning: warning-{}", result.turn_number)]);
        }
        let events = std::fs::read_to_string(temp.path().join("events.txt"))?;
        let mut active = std::collections::HashSet::new();
        let mut maximum = 0;
        for line in events.lines() {
            let (kind, turn) = line.split_once(' ').unwrap();
            if kind == "request" { assert!(active.insert(turn)); maximum = maximum.max(active.len()); }
            else { assert!(active.remove(turn)); }
        }
        assert_eq!(maximum, 2);
        assert!(active.is_empty());
        assert!(store.completed_ahead(&complete)?.is_empty());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn pause_preserves_reply_beyond_gap_and_restart_does_not_resubmit_it() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = concurrent_fixture(temp.path())?;
        std::fs::write(temp.path().join("mode.txt"), "pause_gap")?;
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Pause gap".into(), &config, &stop)?;
        let path = temp.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&path)?;
        let paused = analyse_game(run.clone(), &config, &store, &stop, |_, stage| {
            if stage == "Analysing" { stop.store(true, Ordering::Relaxed); }
            true
        })?;
        assert!(paused.results.is_empty());
        assert_eq!(store.completed_ahead(&paused)?.keys().copied().collect::<Vec<_>>(), vec![1]);
        drop(store);
        let store = AnalysisStore::open(&path)?;
        std::fs::write(temp.path().join("mode.txt"), "normal")?;
        stop.store(false, Ordering::Relaxed);
        let complete = analyse_game(run, &config, &store, &stop, |_, _| true)?;
        assert!(complete.complete());
        let events = std::fs::read_to_string(temp.path().join("events.txt"))?;
        assert_eq!(events.lines().filter(|line| *line == "request 1").count(), 1);
        assert_eq!(events.lines().filter(|line| *line == "request 0").count(), 2);
        assert!(events.contains("cancel 0"));
        assert!(store.completed_ahead(&complete)?.is_empty());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn engine_failure_keeps_completed_reply_beyond_gap() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = concurrent_fixture(temp.path())?;
        std::fs::write(temp.path().join("mode.txt"), "crash_gap")?;
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Crash gap".into(), &config, &stop)?;
        let path = temp.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&path)?;
        let error = analyse_game(run.clone(), &config, &store, &stop, |_, _| true).unwrap_err();
        assert!(error.to_string().contains("deliberate failure"));
        assert!(store.load(&run.run_id)?.results.is_empty());
        assert_eq!(store.completed_ahead(&run)?.len(), 1);
        drop(store);
        let store = AnalysisStore::open(&path)?;
        std::fs::write(temp.path().join("mode.txt"), "normal")?;
        assert!(analyse_game(run, &config, &store, &stop, |_, _| true)?.complete());
        let events = std::fs::read_to_string(temp.path().join("events.txt"))?;
        assert_eq!(events.lines().filter(|line| *line == "request 1").count(), 1);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn pause_discards_partial_replies_and_false_callback_stops_submission() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = concurrent_fixture(temp.path())?;
        std::fs::write(temp.path().join("mode.txt"), "pause_prefix")?;
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Pause prefix".into(), &config, &stop)?;
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let paused = analyse_game(run, &config, &store, &stop, |run, _| run.results.is_empty())?;
        assert_eq!(paused.results.len(), 1);
        assert!(store.completed_ahead(&paused)?.is_empty());
        let events = std::fs::read_to_string(temp.path().join("events.txt"))?;
        assert!(events.contains("cancel 1"));
        assert!(!events.contains("request 2"));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn invalid_concurrent_replies_do_not_become_checkpoints() -> Result<()> {
        for mode in ["unknown", "wrong_turn"] {
            let temp = tempfile::tempdir()?;
            let (config, request) = concurrent_fixture(temp.path())?;
            std::fs::write(temp.path().join("mode.txt"), mode)?;
            let stop = AtomicBool::new(false);
            let run = prepare(request, mode.into(), &config, &stop)?;
            let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
            assert!(analyse_game(run.clone(), &config, &store, &stop, |_, _| true).is_err());
            assert!(store.load(&run.run_id)?.results.is_empty());
            assert!(store.completed_ahead(&run)?.is_empty());
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn normal_engine_completion_can_use_its_own_lower_limit() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = concurrent_fixture(temp.path())?;
        std::fs::write(temp.path().join("mode.txt"), "short")?;
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Engine limit".into(), &config, &stop)?;
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let complete = analyse_game(run, &config, &store, &stop, |_, _| true)?;
        assert!(complete.complete());
        assert!(complete.results.iter().all(|r| r.visits == 1));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn pause_reaps_an_engine_that_never_replies() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = concurrent_fixture(temp.path())?;
        std::fs::write(temp.path().join("mode.txt"), "unresponsive")?;
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Unresponsive".into(), &config, &stop)?;
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let events = temp.path().join("events.txt");
        let started = Instant::now();
        let paused = std::thread::scope(|scope| {
            scope.spawn(|| {
                while started.elapsed() < Duration::from_secs(3) {
                    if std::fs::read_to_string(&events).unwrap_or_default().contains("request 1") { break; }
                    thread::sleep(Duration::from_millis(10));
                }
                stop.store(true, Ordering::Relaxed);
            });
            analyse_game(run, &config, &store, &stop, |_, _| true)
        })?;
        assert!(started.elapsed() < Duration::from_secs(6));
        assert!(paused.results.is_empty());
        assert!(std::fs::read_to_string(events)?.contains("request 1"));
        Ok(())
    }
    #[test]
    fn local_run_identity_is_pinned() -> Result<()> {
        // Saved analysis is found by this id: it must never change for local engines.
        let temp = tempfile::tempdir()?; let (config, request) = fixture(temp.path());
        let stop = AtomicBool::new(false);
        let run = prepare(request.clone(), "Game".into(), &config, &stop)?;
        assert_eq!(run.run_id, "f9d30559cf70dc751a356e511801a97fd88fc4930b51716efd957e2a611a6e6a");
        assert_eq!(prepare_position(request, "Game".into(), &config, &stop, 1)?.run_id, "0d7eb00cd20ad2f818aa315606a8febc41ff9e24ec8ab863a2284bcd732abdc8");
        Ok(())
    }
    #[test]
    fn provenance_saved_before_versions_were_recorded_still_loads() -> Result<()> {
        let saved: Provenance = serde_json::from_str(r#"{"policy":1,"bermuda_version":"0.8.4",
            "executable":"/usr/bin/katago","engine_sha256":"e","network":"/n.bin.gz","network_sha256":"n",
            "config":"/a.cfg","config_sha256":"c","score_perspective":"Black; reportAnalysisWinratesAs=BLACK",
            "created_at":1796324911}"#)?;
        assert_eq!(saved.engine_sha256, "e");
        assert!(saved.katago_version.is_none() && saved.katago_git_hash.is_none());
        assert!(saved.origin.canonical_game_hash.is_none() && saved.origin.scope.is_none());
        // Runs without a version are saved as before.
        assert!(!serde_json::to_string(&saved)?.contains("katago_version"));
        Ok(())
    }

    #[test]
    fn run_origin_is_created_persisted_and_reopened() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = fixture(temp.path());
        let expected_hash = crate::canonical_hash_hex_for_analysis(&request)?;
        let mut run = prepare(request.clone(), "Game".into(), &config, &AtomicBool::new(false))?;
        run.provenance.origin.catalogue = Some(CatalogueReference {
            project_path: "/disposable/project".into(), game_id: 42,
        });
        run.provenance.origin.study_path = Some("/disposable/study.sgf".into());
        run.provenance.origin.original_sgf_path = Some("/disposable/original.sgf".into());
        let expected_origin = run.provenance.origin.clone();
        let path = temp.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&path)?;
        let run = store.restore(run)?;
        store.save_position(&run, &result(0, 1.0))?;
        drop(store);

        let reopened = AnalysisStore::open(&path)?.load(&run.run_id)?;
        assert_eq!(reopened.provenance.origin, expected_origin);
        assert_eq!(reopened.provenance.origin.canonical_game_hash.as_deref(), Some(expected_hash.as_str()));
        assert_eq!(reopened.provenance.origin.scope, Some(AnalysisScope::WholeGame));

        let focused = prepare_position(request.clone(), "Focused".into(), &config, &AtomicBool::new(false), 1)?;
        assert_eq!(focused.provenance.origin.canonical_game_hash.as_deref(), Some(expected_hash.as_str()));
        assert_eq!(focused.provenance.origin.scope, Some(AnalysisScope::FocusedPosition { turn: 1 }));
        let focused_store = AnalysisStore::open(&path)?;
        let focused = focused_store.restore(focused)?;
        let focused_id = focused.run_id.clone();
        drop(focused_store);
        let reopened_focused = AnalysisStore::open(&path)?.load(&focused_id)?;
        assert_eq!(reopened_focused.provenance.origin.canonical_game_hash.as_deref(), Some(expected_hash.as_str()));
        assert_eq!(reopened_focused.provenance.origin.scope, Some(AnalysisScope::FocusedPosition { turn: 1 }));
        Ok(())
    }

    #[test]
    fn old_saved_run_headers_without_origin_remain_readable() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (config, request) = fixture(temp.path());
        let path = temp.path().join("analysis.sqlite3");
        let store = AnalysisStore::open(&path)?;
        let mut run = prepare(request, "Legacy".into(), &config, &AtomicBool::new(false))?;
        run.provenance.origin = AnalysisOrigin::default();
        run = store.restore(run)?;
        store.save_position(&run, &result(0, 1.0))?;
        let header: String = store.db.query_row("SELECT header FROM analysis_runs WHERE id=?1", [&run.run_id], |r| r.get(0))?;
        let mut value: serde_json::Value = serde_json::from_str(&header)?;
        value["provenance"].as_object_mut().unwrap().remove("origin");
        store.db.execute("UPDATE analysis_runs SET header=?2 WHERE id=?1", params![run.run_id, value.to_string()])?;
        drop(store);

        let reopened = AnalysisStore::open(&path)?.load(&run.run_id)?;
        assert_eq!(reopened.results.len(), 1);
        assert_eq!(reopened.provenance.origin, AnalysisOrigin::default());
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn records_the_reported_version_without_changing_the_run() -> Result<()> {
        let temp = tempfile::tempdir()?; let (_, request) = fixture(temp.path());
        let executable = crate::katago::fake_engine::install(temp.path(), "fake", r#"#!/usr/bin/env python3
import sys,json
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action')=='query_version':
  print(json.dumps({'id':r['id'],'action':'query_version','version':'1.18.1','git_hash':'abc'}),flush=True)
  continue
 if r.get('action'): continue
 turn=len(r['moves'])
 print(json.dumps({'id':r['id'],'turnNumber':turn,'isDuringSearch':False,'rootInfo':{'currentPlayer':'B' if turn%2==0 else 'W','visits':10,'scoreLead':1,'winrate':0.5},'moveInfos':[{'move':'pass','visits':10,'scoreLead':1,'winrate':0.5,'pv':['pass']}]}),flush=True)
"#);
        let config = KataGoConfiguration::new(executable, temp.path().join("network"), temp.path().join("config"), temp.path());
        let stop = AtomicBool::new(false);
        let run = prepare(request, "Game".into(), &config, &stop)?;
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let complete = analyse_game(run.clone(), &config, &store, &stop, |_, _| true)?;
        assert!(complete.complete());
        assert_eq!(complete.run_id, run.run_id);
        assert_eq!(complete.provenance.katago_version.as_deref(), Some("1.18.1"));
        let saved = store.load(&run.run_id)?;
        assert_eq!(saved.provenance.katago_version.as_deref(), Some("1.18.1"));
        assert_eq!(saved.provenance.katago_git_hash.as_deref(), Some("abc"));
        assert_eq!(saved.provenance.engine_sha256, run.provenance.engine_sha256);
        assert_eq!(saved.results.len(), 3);
        // Deeper candidates record the version too.
        let refined = analyse_candidate(&run.run_id, 1, AnalysisVertex::Pass, 100, &config, &store, &stop)?;
        assert_eq!(refined.refinements[0].provenance.katago_version.as_deref(), Some("1.18.1"));
        Ok(())
    }

    /// A fake remote engine at `dir/program`. It answers `query_version` with
    /// `dir/answer.json` (`null`: no answer), notes each start and close in
    /// `starts.txt` (with its process id), and each analysed position in
    /// `requests.txt`.
    #[cfg(unix)]
    pub(crate) fn remote_fixture(dir: &Path, program: &str, name: &str, answer: serde_json::Value) -> KataGoConfiguration {
        let executable = crate::katago::fake_engine::install(dir, program, r#"#!/usr/bin/env python3
import sys,json
import os
open('starts.txt','a').write('start %d\n' % os.getpid())
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action')=='query_version':
  a=json.load(open('answer.json'))
  if a is not None: print(json.dumps(dict(a,id=r['id'],action='query_version')),flush=True)
  continue
 if r.get('action'): continue
 turn=len(r['moves'])
 with open('requests.txt','a') as f: f.write(str(turn)+'\n')
 print(json.dumps({'id':r['id'],'turnNumber':turn,'isDuringSearch':False,'rootInfo':{'currentPlayer':'B' if turn%2==0 else 'W','visits':r['maxVisits'],'scoreLead':1,'winrate':0.5},'moveInfos':[{'move':'pass','visits':r['maxVisits'],'scoreLead':1,'winrate':0.5,'pv':['pass']}]}),flush=True)
"#);
        set_answer(dir, answer);
        KataGoConfiguration::remote(executable, name, dir)
    }
    #[cfg(unix)]
    pub(crate) fn set_answer(dir: &Path, answer: serde_json::Value) {
        std::fs::write(dir.join("answer.json"), answer.to_string()).unwrap();
    }
    #[cfg(unix)]
    pub(crate) fn reported(version: &str, network_sha256: &str, config_sha256: &str, forwarder: &str, revision: &str) -> serde_json::Value {
        serde_json::json!({"version": version, "git_hash": "abc", "identity": {"network": "kata1-b18",
            "network_sha256": network_sha256, "analysis_config_sha256": config_sha256,
            "forwarder": forwarder, "server_revision": revision}})
    }
    /// How many engines the fake has started, once all of them have exited
    /// (closed, or stopped by Bermuda).
    #[cfg(unix)]
    fn engines_started(dir: &Path) -> usize {
        let deadline = Instant::now() + Duration::from_secs(10);
        let text = std::fs::read_to_string(dir.join("starts.txt")).unwrap_or_default();
        let pids: Vec<&str> = text.lines().filter_map(|line| line.strip_prefix("start ")).collect();
        // Bermuda waits for the engines it stops, so a stopped one is gone.
        let running = || pids.iter().any(|pid| std::process::Command::new("kill").args(["-0", pid])
            .stderr(std::process::Stdio::null()).status().is_ok_and(|status| status.success()));
        while running() {
            assert!(Instant::now() < deadline, "an engine is still running: {text}");
            thread::sleep(Duration::from_millis(20));
        }
        pids.len()
    }
    #[cfg(unix)]
    #[test]
    fn remote_identity_uses_what_the_engine_reports() -> Result<()> {
        let temp = tempfile::tempdir()?; let (_, request) = fixture(temp.path());
        let stop = AtomicBool::new(false);
        let id = |program: &str, name: &str, answer: serde_json::Value| -> Result<GameAnalysis> {
            let config = remote_fixture(temp.path(), program, name, answer);
            prepare(request.clone(), "Game".into(), &config, &stop)
        };
        let base = id("forwarder", "cloud", reported("1.18.1", "net", "cfg", "forwarder 0.1", "r1"))?;
        assert!(base.provenance.engine_sha256.is_empty() && base.provenance.network_sha256.is_empty());
        assert_eq!(base.provenance.network, "kata1-b18");
        assert_eq!(base.provenance.katago_version.as_deref(), Some("1.18.1"));
        assert_eq!(base.provenance.identity(), ("1.18.1".into(), "net".into(), "cfg".into()));
        // The program's path, the forwarder, the server and the name are not the engine.
        for (program, name, answer) in [
            ("moved/forwarder", "cloud", reported("1.18.1", "net", "cfg", "forwarder 0.1", "r1")),
            ("forwarder", "cloud", reported("1.18.1", "net", "cfg", "forwarder 0.2", "r1")),
            ("forwarder", "cloud", reported("1.18.1", "net", "cfg", "forwarder 0.1", "r2")),
            ("forwarder", "GPU box", reported("1.18.1", "net", "cfg", "forwarder 0.1", "r1")),
        ] {
            std::fs::create_dir_all(temp.path().join("moved"))?;
            assert_eq!(id(program, name, answer)?.run_id, base.run_id, "{program} {name}");
        }
        // KataGo's version, the network and the analysis configuration are.
        for answer in [reported("1.18.2", "net", "cfg", "forwarder 0.1", "r1"),
            reported("1.18.1", "other", "cfg", "forwarder 0.1", "r1"),
            reported("1.18.1", "net", "other", "forwarder 0.1", "r1")] {
            assert_ne!(id("forwarder", "cloud", answer)?.run_id, base.run_id);
        }
        // A local engine with the same values cannot share the run.
        let mut local = base.provenance.clone(); local.remote = None;
        (local.engine_sha256, local.network_sha256, local.config_sha256) = base.provenance.identity();
        assert_ne!(prepare_with_provenance(request.clone(), "Game".into(), local)?.run_id, base.run_id);
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn incomplete_remote_identity_never_reuses_a_run() -> Result<()> {
        let temp = tempfile::tempdir()?; let (_, request) = fixture(temp.path());
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("runs.sqlite3"))?;
        for answer in [
            serde_json::json!({"error":"Unknown action"}),
            serde_json::json!({"version":"1.18.1"}),
            serde_json::json!({"version":"1.18.1","identity":{"network":"n"}}),
            serde_json::json!({"version":"1.18.1","identity":{"network":"n","network_sha256":"net"}}),
            reported("", "net", "cfg", "f", "r"),
            reported("1.18.1", "net", " ", "f", "r"),
        ] {
            let config = remote_fixture(temp.path(), "wrapper", "cloud", answer);
            let identify = || identify_run(request.clone(), "Game".into(), &config, &stop, None, &mut |_| {});
            let (first, engine) = identify()?;
            assert!(first.provenance.incomplete_remote());
            assert!(!first.provenance.reporting_compatible(&first.provenance));
            let partial = analyse_game_with(first, engine, &config, &store, &stop,
                |r, _| r.results.is_empty(), &mut |_| {})?;
            assert!(!partial.results.is_empty() && !partial.complete());
            let starts = std::fs::read(temp.path().join("starts.txt"))?;
            assert!(store.restore(partial.clone()).is_err());
            assert!(analyse_game(partial.clone(), &config, &store, &stop, |_, _| true).is_err());
            assert!(analyse_candidate(&partial.run_id, 0, crate::katago::AnalysisVertex::Pass, 100,
                &config, &store, &stop).unwrap_err().to_string().contains("Incomplete remote identity"));
            assert_eq!(std::fs::read(temp.path().join("starts.txt"))?, starts);
            let (next, engine) = identify()?;
            assert_ne!(partial.run_id, next.run_id);
            let complete = analyse_game_with(next, engine, &config, &store, &stop, |_, _| true, &mut |_| {})?;
            assert!(store.load(&complete.run_id)?.complete());
            assert_eq!(store.load(&partial.run_id)?.results.len(), partial.results.len());
        }
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn remote_engine_that_never_answers_or_is_paused_is_closed() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let config = remote_fixture(temp.path(), "silent", "cloud", serde_json::Value::Null);
        let error = StartedEngine::start_with_timeout(&config, &AtomicBool::new(false), Duration::from_secs(1), &mut |_| {}).err().unwrap();
        assert!(error.to_string().contains("did not answer KataGo's version query"), "{error}");
        let error = StartedEngine::start(&config, &AtomicBool::new(true), &mut |_| {}).err().unwrap();
        assert!(error.to_string().contains("paused while identifying"), "{error}");
        // Both engines are stopped; one paused at once may not have started its script.
        assert!((1..=2).contains(&engines_started(temp.path())));
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn remote_run_starts_once_resumes_and_closes_at_once_when_complete() -> Result<()> {
        let temp = tempfile::tempdir()?; let (_, request) = fixture(temp.path());
        let config = remote_fixture(temp.path(), "forwarder", "cloud", reported("1.18.1", "net", "cfg", "f", "r1"));
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let analyse = |stop_after: Option<usize>| -> Result<GameAnalysis> {
            let (run, engine) = identify_run(request.clone(), "Game".into(), &config, &stop, None, &mut |_| {})?;
            assert!(engine.is_some());
            analyse_game_with(run, engine, &config, &store, &stop, |r, _| {
                if Some(r.results.len()) == stop_after { stop.store(true, Ordering::Relaxed); } true }, &mut |_| {})
        };
        let partial = analyse(Some(1))?;
        // A second full reply may already have arrived when Pause is observed.
        assert!((1..=2).contains(&partial.results.len()));
        assert_eq!(engines_started(temp.path()), 1);
        stop.store(false, Ordering::Relaxed);
        // Moving the program and a new server revision don't lose the saved positions.
        let config = remote_fixture(temp.path(), "forwarder-2", "cloud", reported("1.18.1", "net", "cfg", "f", "r2"));
        let (run, engine) = identify_run(request.clone(), "Game".into(), &config, &stop, None, &mut |_| {})?;
        let complete = analyse_game_with(run, engine, &config, &store, &stop, |_, _| true, &mut |_| {})?;
        assert!(complete.complete() && complete.run_id == partial.run_id);
        assert_eq!(std::fs::read_to_string(temp.path().join("requests.txt"))?, "0\n1\n2\n");
        assert_eq!(engines_started(temp.path()), 2);
        // Complete: the engine is started to identify the run, then closed unused.
        let (run, engine) = identify_run(request.clone(), "Game".into(), &config, &stop, None, &mut |_| {})?;
        assert!(analyse_game_with(run, engine, &config, &store, &stop, |_, _| true, &mut |_| {})?.complete());
        assert_eq!(engines_started(temp.path()), 3);
        assert_eq!(std::fs::read_to_string(temp.path().join("requests.txt"))?, "0\n1\n2\n");
        // A changed network starts a new run; the earlier one is kept.
        set_answer(temp.path(), reported("1.18.1", "other", "cfg", "f", "r2"));
        let (run, engine) = identify_run(request.clone(), "Game".into(), &config, &stop, None, &mut |_| {})?;
        assert_ne!(run.run_id, partial.run_id);
        assert!(analyse_game_with(run, engine, &config, &store, &stop, |_, _| true, &mut |_| {})?.complete());
        assert!(store.load(&partial.run_id)?.complete());
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn analyse_game_rechecks_a_remote_engine_started_afresh() -> Result<()> {
        let temp = tempfile::tempdir()?; let (local, request) = fixture(temp.path());
        let config = remote_fixture(temp.path(), "forwarder", "cloud", reported("1.18.1", "net", "cfg", "f", "r1"));
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        // `prepare` closes the engine it identified; the network changes before the analysis.
        let run = prepare(request.clone(), "Game".into(), &config, &stop)?;
        set_answer(temp.path(), reported("1.18.1", "other", "cfg", "f", "r1"));
        let error = analyse_game(run.clone(), &config, &store, &stop, |_, _| true).err().unwrap();
        assert!(error.to_string().contains("remote engine has changed"), "{error}");
        assert!(!temp.path().join("requests.txt").exists());
        assert!(store.restore(run.clone())?.results.is_empty());
        // A local engine can't continue a remote run, nor a remote engine a local one.
        assert!(analyse_game(run.clone(), &local, &store, &stop, |_, _| true).is_err());
        let local_run = prepare(request.clone(), "Game".into(), &local, &stop)?;
        assert!(analyse_game(local_run, &config, &store, &stop, |_, _| true).is_err());
        assert!(!temp.path().join("requests.txt").exists());
        // The same engine again: analysed, with one engine for the check and the analysis.
        set_answer(temp.path(), reported("1.18.1", "net", "cfg", "f", "r2"));
        let before = engines_started(temp.path());
        assert!(analyse_game(run, &config, &store, &stop, |_, _| true)?.complete());
        assert_eq!(engines_started(temp.path()), before + 1);
        assert_eq!(std::fs::read_to_string(temp.path().join("requests.txt"))?, "0\n1\n2\n");
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn deeper_candidates_need_the_same_remote_engine() -> Result<()> {
        let temp = tempfile::tempdir()?; let (_, request) = fixture(temp.path());
        let config = remote_fixture(temp.path(), "forwarder", "cloud", reported("1.18.1", "net", "cfg", "f", "r1"));
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3"))?;
        let (run, engine) = identify_run(request.clone(), "Game".into(), &config, &stop, Some(1), &mut |_| {})?;
        let run = analyse_game_with(run, engine, &config, &store, &stop, |_, _| true, &mut |_| {})?;
        let refined = analyse_candidate(&run.run_id, 1, AnalysisVertex::Pass, 100, &config, &store, &stop)?;
        assert_eq!(refined.refinements[0].candidate.visits, 100);
        assert!(refined.refinements[0].provenance.remote.is_some());
        set_answer(temp.path(), reported("1.18.1", "other", "cfg", "f", "r1"));
        let error = analyse_candidate(&run.run_id, 1, AnalysisVertex::Pass, 200, &config, &store, &stop).err().unwrap();
        assert!(error.to_string().starts_with("The remote engine has changed since this analysis (network kata1-b18: SHA-256 net… → other…)"), "{error}");
        assert_eq!(store.load(&run.run_id)?.refinements[0].candidate.visits, 100);
        Ok(())
    }
    #[test]
    fn saved_runs_are_resumed_with_their_kind_of_engine() {
        let working = Path::new("/work");
        let local = Provenance { executable: "/k".into(), network: "/n".into(), config: "/c".into(), ..Default::default() };
        let remote = Provenance { remote: Some(RemoteEngine { name: "cloud".into(), identity: None }), ..Default::default() };
        let current_local = KataGoConfiguration::new("/k2", "/n2", "/c2", working);
        let current_remote = KataGoConfiguration::remote("/moved/forwarder", "cloud", working);
        let expected = KataGoConfiguration::new("/k", "/n", "/c", working);
        assert_eq!(configuration_for_run(&local, Some(&current_remote), working), Some(expected.clone()));
        assert_eq!(configuration_for_run(&local, None, working), Some(expected));
        assert_eq!(configuration_for_run(&remote, Some(&current_remote), working), Some(current_remote));
        assert_eq!(configuration_for_run(&remote, Some(&current_local), working), None);
        assert_eq!(configuration_for_run(&remote, None, working), None);
    }
    #[test]
    fn engine_changes_are_described() {
        let remote = |version: &str, name: &str, identity: Option<serde_json::Value>| Provenance {
            katago_version: Some(version.into()),
            network: identity.as_ref().map(|i| i["network"].as_str().unwrap().to_owned()).unwrap_or(name.into()),
            remote: Some(RemoteEngine { name: name.into(), identity: identity.map(|i| i.as_object().unwrap().clone()) }),
            ..Default::default() };
        let with = |network: &str, sha: &str, config: &str| Some(serde_json::json!({"network": network, "network_sha256": sha, "analysis_config_sha256": config}));
        let base = remote("1.18.1", "cloud", with("kata1-b18", "aaaa", "c"));
        assert_eq!(base.engine_change(&remote("1.18.2", "cloud", with("kata1-b28", "bbbb", "c"))),
            "KataGo 1.18.1 → 1.18.2; network kata1-b18 → kata1-b28");
        assert_eq!(base.engine_change(&remote("1.18.1", "cloud", with("kata1-b18", "aaaa", "d"))), "analysis configuration");
        assert_eq!(base.engine_change(&remote("1.18.1", "cloud", None)),
            "network kata1-b18 → not reported, engine \"cloud\"; analysis configuration");
        assert_eq!(remote("1.18.1", "a", None).engine_change(&remote("1.18.1", "b", None)),
            "network not reported, engine \"a\" → not reported, engine \"b\"");
    }
    #[test]
    fn printable_record_describes_the_engine() {
        let local = Provenance { engine_sha256: "e".into(), network_sha256: "n".into(), config_sha256: "c".into(), ..Default::default() };
        assert_eq!(local.engine_record(), "Engine SHA-256: e\nNetwork SHA-256: n\nConfiguration SHA-256: c");
        let remote = Provenance { katago_version: Some("1.18.1".into()), network: "kata1-b18".into(),
            remote: Some(RemoteEngine { name: "cloud".into(), identity: serde_json::json!({"network_sha256": "n"}).as_object().cloned() }),
            ..Default::default() };
        assert_eq!(remote.engine_record(), "KataGo version: 1.18.1\nRemote engine: cloud\nNetwork: kata1-b18 (reported by the engine)\nNetwork SHA-256: n\nConfiguration SHA-256: not reported\nIncomplete remote identity. Saved results cannot be resumed.");
    }
}
