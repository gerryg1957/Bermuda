use std::{
    collections::HashMap,
    ffi::OsStr,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Arc, Mutex, mpsc::{self, Receiver, RecvTimeoutError}},
    thread::{self, JoinHandle},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::{Colour, replay::PositionState};

/// Zero-based board coordinate used by Bermuda analysis results.
///
/// `x` increases from left to right and `y` from the lower edge upwards.
/// This type deliberately does not expose KataGo's textual GTP coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisPoint {
    pub x: u8,
    pub y: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnalysisVertex {
    Point(AnalysisPoint),
    Pass,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisCandidate {
    /// Original moveInfos.order. Focused root estimates have no rank.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "read_order")]
    pub order: Option<u32>,
    pub vertex: AnalysisVertex,
    pub visits: u64,

    /// Score lead from Black's perspective when produced by `KataGoProcess`.
    pub score_lead: f64,

    /// Win probability for Black when produced by `KataGoProcess`.
    pub win_rate: f64,

    #[serde(default, deserialize_with = "read_line")]
    pub principal_variation: Vec<AnalysisVertex>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredResult")]
pub struct AnalysisResult {
    pub id: String,
    pub turn_number: u32,
    pub current_player: Colour,

    /// Score lead from Black's perspective when produced by `KataGoProcess`.
    pub score_lead: f64,

    /// Win probability for Black when produced by `KataGoProcess`.
    pub win_rate: f64,

    pub visits: u64,
    #[serde(default, skip_serializing_if = "MissingPreferences::none")]
    pub missing_preferences: MissingPreferences,
    pub candidates: Vec<AnalysisCandidate>,
    pub is_during_search: bool,
    pub warnings: Vec<String>,
}

/// Keep legacy rejection flags readable. Only first applies to historical
/// source order. New responses must never fall back to source order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MissingPreferences {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unavailable: bool,
    pub first: bool,
    pub review: bool,
    pub reply: bool,
}

impl MissingPreferences {
    fn none(&self) -> bool {
        *self == Self::default()
    }
}

fn read_order<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    let raw = Box::<serde_json::value::RawValue>::deserialize(d)?;
    Ok(serde_json::from_str(raw.get()).ok())
}

fn read_line<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let raw = Box::<serde_json::value::RawValue>::deserialize(deserializer)?;
    Ok(serde_json::from_str(raw.get()).unwrap_or_default())
}

// Decode entries independently, including numbers outside f64's range.
#[derive(Deserialize)]
struct StoredResult {
    id: String,
    turn_number: u32,
    current_player: Colour,
    score_lead: f64,
    win_rate: f64,
    visits: u64,
    candidates: Vec<Box<serde_json::value::RawValue>>,
    #[serde(default)]
    missing_preferences: MissingPreferences,
    is_during_search: bool,
    warnings: Vec<String>,
}

impl From<StoredResult> for AnalysisResult {
    fn from(raw: StoredResult) -> Self {
        let mut result = Self {
            id: raw.id,
            turn_number: raw.turn_number,
            current_player: raw.current_player,
            score_lead: raw.score_lead,
            win_rate: raw.win_rate,
            visits: raw.visits,
            candidates: Vec::new(),
            missing_preferences: raw.missing_preferences,
            is_during_search: raw.is_during_search,
            warnings: raw.warnings,
        };
        result.decode_candidates(raw.candidates, false, |json| serde_json::from_str(json).ok());
        result
    }
}

impl AnalysisResult {
    pub(crate) fn check_position(&mut self, request: &AnalysisRequest) {
        if !self.candidates.is_empty() {
            self.validate_candidates(request.board_size, request.board_at(self.turn_number).as_ref());
        }
    }

    /// Index in the original validated array, before any presentation sorting
    /// or focused-search overlays.
    pub fn preferred_index(&self) -> Option<usize> {
        if self.missing_preferences.unavailable {
            return None;
        }
        if self.candidates.iter().any(|c| c.order.is_some()) {
            let mut leaders = self.candidates.iter().enumerate()
                .filter_map(|(i, c)| (c.order == Some(0)).then_some(i));
            let index = leaders.next()?;
            return leaders.next().is_none().then_some(index);
        }
        // Historical payloads retained engine array order, including through
        // checkpoint promotion. Never promote a survivor of a rejected first move.
        (!self.missing_preferences.first && !self.candidates.is_empty()).then_some(0)
    }

    pub fn preferred_candidate(&self) -> Option<&AnalysisCandidate> {
        self.preferred_index().map(|i| &self.candidates[i])
    }

    fn decode_candidates(
        &mut self,
        entries: Vec<Box<serde_json::value::RawValue>>,
        live: bool,
        decode: impl Fn(&str) -> Option<AnalysisCandidate>,
    ) {
        // Inspect ranks independently so even an otherwise broken duplicate
        // zero counts. An explicit null or malformed rank is not legacy data.
        #[derive(Deserialize, Default)]
        #[serde(untagged)]
        enum Rank {
            Valid(u32),
            Invalid(serde::de::IgnoredAny),
            #[default]
            Missing,
        }
        #[derive(Deserialize)]
        struct Evidence {
            #[serde(default)]
            order: Rank,
        }
        let mut ranked = live;
        let mut zeros = 0;
        for (index, entry) in entries.iter().enumerate() {
            if !entry.get().starts_with('{') {
                self.missing_preferences.first |= index == 0;
                continue;
            }
            let order = match serde_json::from_str::<Evidence>(entry.get()) {
                Ok(Evidence { order: Rank::Missing }) => None,
                Ok(Evidence { order: Rank::Valid(n) }) => {
                    ranked = true;
                    zeros += usize::from(n == 0);
                    Some(n)
                }
                Err(_) => {
                    // Conflicting order fields cannot establish a unique leader.
                    self.missing_preferences.unavailable = true;
                    None
                }
                Ok(Evidence { order: Rank::Invalid(_) }) => {
                    ranked = true;
                    None
                }
            };
            if let Some(mut candidate) = decode(entry.get()) {
                candidate.order = order;
                self.candidates.push(candidate);
            } else if index == 0 {
                self.missing_preferences.first = true;
            }
        }
        self.missing_preferences.unavailable |= ranked
            && (zeros != 1 || !self.candidates.iter().any(|c| c.order == Some(0)));
    }

    pub(crate) fn validate_candidates(&mut self, size: u8, board: Option<&crate::Board>) {
        let mut seen = Vec::new();
        let player = self.current_player;
        self.candidates.retain_mut(|c| {
            let valid = c.validate(size, board, player) && !seen.contains(&c.vertex);
            if valid {
                seen.push(c.vertex);
            } else {
                self.missing_preferences.first |= seen.is_empty();
                self.missing_preferences.unavailable |= c.order == Some(0);
            }
            valid
        });
    }
}

impl AnalysisVertex {
    fn board_point(self, size: u8) -> Option<Option<u16>> {
        match self {
            Self::Pass => Some(None),
            Self::Point(p) if p.x < size && p.y < size => Some(Some(
                u16::from(size - 1 - p.y) * u16::from(size) + u16::from(p.x),
            )),
            _ => None,
        }
    }
}

impl AnalysisRequest {
    fn initial_board(&self) -> Option<crate::Board> {
        let mut board = crate::Board::new(self.board_size).ok()?;
        for stone in &self.initial_stones {
            let point = AnalysisVertex::Point(stone.point).board_point(self.board_size)??;
            board.set_setup(stone.colour, point).ok()?;
        }
        Some(board)
    }

    pub(crate) fn board_at(&self, turn: u32) -> Option<crate::Board> {
        self.advance(self.initial_board()?, 0, turn)
    }

    // Saved whole-game results are ordered. Replay each recorded move once.
    pub(crate) fn check_results(&self, results: &mut [AnalysisResult]) {
        let mut board = self.initial_board();
        let mut previous = 0;
        for result in results {
            board = board.and_then(|b| self.advance(b, previous, result.turn_number));
            result.validate_candidates(self.board_size, board.as_ref());
            previous = result.turn_number;
        }
    }

    fn advance(&self, mut board: crate::Board, start: u32, end: u32) -> Option<crate::Board> {
        for mv in self.moves.get(start as usize..end as usize)? {
            board.play_archival(crate::Move {
                colour: mv.colour,
                point: mv.vertex.board_point(self.board_size)?,
            }).ok()?;
        }
        Some(board)
    }
}

impl AnalysisCandidate {
    pub(crate) fn validate(
        &mut self,
        size: u8,
        board: Option<&crate::Board>,
        player: Colour,
    ) -> bool {
        if self.visits == 0 || !self.score_lead.is_finite() || !(0.0..=1.0).contains(&self.win_rate)
        {
            return false;
        }
        let mut position = board.cloned();
        let mut colour = player;
        let mut legal = |vertex: AnalysisVertex| {
            let Some(point) = vertex.board_point(size) else {
                return false;
            };
            let ok = position
                .as_mut()
                .is_none_or(|b| b.play(crate::Move { colour, point }).is_ok());
            colour = colour.opponent();
            ok
        };
        if !legal(self.vertex) {
            return false;
        }
        if let Some((&first, rest)) = self.principal_variation.split_first()
            && (first != self.vertex || !rest.iter().copied().all(legal))
        {
            self.principal_variation.clear();
        }
        true
    }
}

/// Where the network and analysis configuration come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KataGoEngine {
    /// KataGo on this computer, with these files.
    Local { model: PathBuf, config: PathBuf },
    /// A program that runs KataGo elsewhere, with its own network and
    /// configuration, and speaks KataGo's analysis protocol. The name is the
    /// user's, shown with the analysis.
    Remote { name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KataGoConfiguration {
    pub executable: PathBuf,
    pub engine: KataGoEngine,
    pub working_directory: PathBuf,
}

impl KataGoConfiguration {
    /// KataGo on this computer.
    pub fn new(
        executable: impl Into<PathBuf>,
        model: impl Into<PathBuf>,
        config: impl Into<PathBuf>,
        working_directory: impl Into<PathBuf>,
    ) -> Self {
        Self {
            executable: executable.into(),
            engine: KataGoEngine::Local {
                model: model.into(),
                config: config.into(),
            },
            working_directory: working_directory.into(),
        }
    }

    /// A program that runs KataGo elsewhere.
    pub fn remote(
        executable: impl Into<PathBuf>,
        name: impl Into<String>,
        working_directory: impl Into<PathBuf>,
    ) -> Self {
        Self {
            executable: executable.into(),
            engine: KataGoEngine::Remote { name: name.into() },
            working_directory: working_directory.into(),
        }
    }

    /// The user's name for a remote engine; `None` for a local one.
    pub fn remote_name(&self) -> Option<&str> {
        match &self.engine {
            KataGoEngine::Local { .. } => None,
            KataGoEngine::Remote { name } => Some(name),
        }
    }

    /// Arguments for KataGo's analysis engine. A remote engine chooses its
    /// own network and configuration, but must pass the override on.
    fn analysis_arguments(&self) -> Vec<&OsStr> {
        let mut arguments = vec![OsStr::new("analysis")];
        if let KataGoEngine::Local { model, config } = &self.engine {
            arguments.extend([OsStr::new("-model"), model.as_os_str()]);
            arguments.extend([OsStr::new("-config"), config.as_os_str()]);
        }
        arguments.extend([
            OsStr::new("-override-config"),
            OsStr::new("reportAnalysisWinratesAs=BLACK"),
        ]);
        arguments
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisMove {
    pub colour: Colour,
    pub vertex: AnalysisVertex,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisStone {
    pub colour: Colour,
    pub point: AnalysisPoint,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisRequest {
    pub id: String,
    pub board_size: u8,
    pub rules: String,
    pub komi: f64,
    pub initial_stones: Vec<AnalysisStone>,
    pub initial_player: Colour,
    pub moves: Vec<AnalysisMove>,
    pub max_visits: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalysisPosition {
    pub board_size: u8,
    pub initial_stones: Vec<AnalysisStone>,
    pub initial_player: Colour,
    pub moves: Vec<AnalysisMove>,
    pub current_player: Colour,
}

/// Converts Bermuda replay states into the position/history representation
/// needed for KataGo analysis.
///
/// Position zero supplies the already-resolved initial board after all setup
/// edits. Subsequent states supply the real moves that reached the requested
/// position.
pub fn analysis_position_from_states(
    positions: &[PositionState],
    move_number: usize,
) -> Result<AnalysisPosition> {
    let initial = positions
        .first()
        .context("cannot analyse an empty Bermuda position sequence")?;

    if initial.occurrence.move_number != 0 {
        bail!(
            "Bermuda analysis position sequence starts at move {}, not move 0",
            initial.occurrence.move_number
        );
    }

    let current = positions.get(move_number).with_context(|| {
        format!(
            "requested analysis move {move_number}, but replay contains only {} moves",
            positions.len().saturating_sub(1)
        )
    })?;

    let board_size = initial.board.size();
    let point_count = u16::from(board_size) * u16::from(board_size);

    let mut initial_stones = Vec::new();

    for point in 0..point_count {
        if let Some(colour) = initial.board.colour_at(point) {
            initial_stones.push(AnalysisStone {
                colour,
                point: analysis_point_from_core(point, board_size)?,
            });
        }
    }

    let mut moves = Vec::with_capacity(move_number);

    for (index, state) in positions.iter().enumerate().skip(1).take(move_number) {
        if state.occurrence.move_number != index {
            bail!(
                "Bermuda analysis replay position {index} reports move number {}",
                state.occurrence.move_number
            );
        }

        if state.board.size() != board_size {
            bail!("Bermuda analysis replay changes board size at move {index}");
        }

        let mv = state.last_move.with_context(|| {
            format!("Bermuda analysis replay position {index} has no producing move")
        })?;

        let vertex = match mv.point {
            Some(point) => AnalysisVertex::Point(analysis_point_from_core(point, board_size)?),
            None => AnalysisVertex::Pass,
        };

        moves.push(AnalysisMove {
            colour: mv.colour,
            vertex,
        });
    }

    Ok(AnalysisPosition {
        board_size,
        initial_stones,
        initial_player: initial.occurrence.side_to_move,
        moves,
        current_player: current.occurrence.side_to_move,
    })
}

fn analysis_point_from_core(point: u16, board_size: u8) -> Result<AnalysisPoint> {
    let size = u16::from(board_size);
    let point_count = size * size;

    if point >= point_count {
        bail!("Bermuda point {point} lies outside a {board_size}x{board_size} board");
    }

    Ok(AnalysisPoint {
        x: (point % size) as u8,
        // Stored SGF rows are top-down; AnalysisPoint is bottom-up.
        y: board_size - 1 - (point / size) as u8,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum AnalysisOutcome {
    Complete(AnalysisResult),
    Terminated,
}

/// Request id Bermuda uses for KataGo's `query_version` action.
pub const IDENTIFY_REQUEST_ID: &str = "bermuda-identify";

/// What an engine reported for KataGo's `query_version` action.
///
/// An engine that answered with an error (a KataGo too old to know the
/// action) reports nothing. A program that runs KataGo elsewhere may add an
/// `identity` section describing the engine at the other end; see
/// `docs/katago-integration.md`. It is kept only when it names the network
/// and its SHA-256, and is otherwise treated as absent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EngineVersion {
    pub version: Option<String>,
    pub git_hash: Option<String>,
    pub identity: Option<serde_json::Map<String, serde_json::Value>>,
}

impl EngineVersion {
    /// Parse a `query_version` answer. Errors from the engine report nothing.
    pub fn from_reply(json: &str) -> Result<Self> {
        let value: serde_json::Value =
            serde_json::from_str(json).context("parsing KataGo version answer")?;
        if value.get("error").is_some() {
            return Ok(Self::default());
        }
        let text = |key: &str| {
            value
                .get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let identity = value
            .get("identity")
            .and_then(serde_json::Value::as_object)
            .filter(|identity| {
                ["network", "network_sha256"].iter().all(|key| {
                    identity
                        .get(*key)
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|text| !text.trim().is_empty())
                })
            })
            .cloned();
        Ok(Self {
            version: text("version"),
            git_hash: text("git_hash"),
            identity,
        })
    }
}

/// A lightweight handle that may write control messages while another thread
/// is blocked waiting for an analysis response.
///
/// The KataGo process and stdout reader remain owned by `KataGoProcess`.
#[derive(Clone)]
pub struct KataGoControl {
    stdin: Arc<Mutex<Option<ChildStdin>>>,
}

impl KataGoControl {
    pub fn terminate(&self, action_id: &str, terminate_id: &str) -> Result<()> {
        let request_json = termination_request_json(action_id, terminate_id)?;

        let mut guard = self
            .stdin
            .lock()
            .map_err(|_| anyhow::anyhow!("KataGo stdin mutex is poisoned"))?;

        let stdin = guard.as_mut().context("KataGo stdin is already closed")?;

        writeln!(stdin, "{request_json}").context("writing KataGo termination request")?;

        stdin
            .flush()
            .context("flushing KataGo termination request")?;

        Ok(())
    }
}

/// The latest line an engine wrote to its standard error, for showing while
/// Bermuda waits for it (a remote engine connecting, a GPU being tuned).
#[derive(Clone, Default)]
pub struct EngineMessages(Arc<Mutex<Option<String>>>);

impl EngineMessages {
    /// Lines longer than this are cut, to fit a status line.
    const MAX_CHARS: usize = 160;

    pub fn latest(&self) -> Option<String> {
        self.0.lock().ok().and_then(|latest| latest.clone())
    }

    fn record(&self, line: &[u8]) {
        let line = String::from_utf8_lossy(line);
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        let mut shown: String = line.chars().take(Self::MAX_CHARS).collect();
        if line.chars().nth(Self::MAX_CHARS).is_some() {
            shown.push('…');
        }
        if let Ok(mut latest) = self.0.lock() {
            *latest = Some(shown);
        }
    }

    /// Read an engine's standard error until it closes, always draining it so
    /// that a chatty engine never blocks, keeping the latest line and passing
    /// everything on to Bermuda's own standard error.
    fn drain(&self, stderr: impl Read) {
        let mut reader = BufReader::new(stderr);
        let mut line = Vec::new();
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    // Tests keep the engine's messages out of their output.
                    #[cfg(not(test))]
                    let _ = std::io::stderr().write_all(&line);
                    self.record(&line);
                }
            }
        }
    }
}

pub struct KataGoProcess {
    child: Option<Child>,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    responses: Receiver<std::io::Result<String>>,
    reader: Option<JoinHandle<()>>,
    messages: EngineMessages,
    /// A `query_version` has been sent and not yet answered.
    identify_pending: bool,
    /// An answer read while waiting for analysis, not yet collected.
    identified: Option<EngineVersion>,
}

impl KataGoProcess {
    pub fn start(configuration: &KataGoConfiguration) -> Result<Self> {
        let mut command = Command::new(&configuration.executable);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW; retain protocol pipes.
        }
        let mut child = command
            .current_dir(&configuration.working_directory)
            .args(configuration.analysis_arguments())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| {
                format!(
                    "starting KataGo executable {}",
                    configuration.executable.display()
                )
            })?;

        let stdin = child
            .stdin
            .take()
            .expect("KataGo stdin was configured as piped");

        let stdout = child
            .stdout
            .take()
            .expect("KataGo stdout was configured as piped");

        let stderr = child
            .stderr
            .take()
            .expect("KataGo stderr was configured as piped");

        let messages = EngineMessages::default();
        let message_reader = messages.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("bermuda-katago-stderr".to_owned())
            .spawn(move || message_reader.drain(stderr))
        {
            // An engine whose messages aren't read could block writing them.
            let _ = child.kill();
            let _ = child.wait();
            return Err(error).context("starting the KataGo message reader");
        }

        let (sender, responses) = mpsc::channel();
        let reader = match thread::Builder::new().name("bermuda-katago-output".into()).spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let failed = line.is_err();
                if sender.send(line).is_err() || failed { break; }
            }
        }) {
            Ok(reader) => reader,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error).context("starting KataGo output reader");
            }
        };
        Ok(Self {
            child: Some(child),
            stdin: Arc::new(Mutex::new(Some(stdin))),
            responses,
            reader: Some(reader),
            messages,
            identify_pending: false,
            identified: None,
        })
    }

    /// Ask the engine for its KataGo version without waiting for the answer.
    ///
    /// The answer is collected by `identify`, or, if analysis is requested
    /// first, read while waiting for it and kept for `take_identified`. An
    /// engine that never answers still analyses normally.
    pub fn request_identity(&mut self) -> Result<()> {
        let mut guard = self
            .stdin
            .lock()
            .map_err(|_| anyhow::anyhow!("KataGo stdin mutex is poisoned"))?;

        let stdin = guard.as_mut().context("KataGo stdin is already closed")?;

        writeln!(
            stdin,
            "{}",
            serde_json::json!({"id": IDENTIFY_REQUEST_ID, "action": "query_version"})
        )
        .context("writing KataGo version query")?;

        stdin.flush().context("flushing KataGo version query")?;
        self.identify_pending = true;
        Ok(())
    }

    /// Ask the engine for its KataGo version and wait for the answer.
    pub fn identify(&mut self) -> Result<EngineVersion> {
        loop {
            if let Some(version) = self.poll_identity(Duration::from_secs(60))? {
                return Ok(version);
            }
        }
    }

    /// Ask the engine for its KataGo version, if not yet asked, and wait up
    /// to `timeout` for the answer, so that callers can check for a pause.
    pub fn poll_identity(&mut self, timeout: Duration) -> Result<Option<EngineVersion>> {
        if let Some(version) = self.identified.take() {
            return Ok(Some(version));
        }
        if !self.identify_pending {
            self.request_identity()?;
        }
        let line = match self.responses.recv_timeout(timeout) {
            Ok(line) => line.context("reading KataGo version answer")?,
            Err(RecvTimeoutError::Timeout) => return Ok(None),
            Err(RecvTimeoutError::Disconnected) => {
                bail!("KataGo closed stdout before answering the version query")
            }
        };
        let line = line.trim();
        if line.is_empty() {
            return Ok(None);
        }
        if let Some(version) = self.version_answer(line)? {
            return Ok(Some(version));
        }
        let notice: ProtocolNotice =
            serde_json::from_str(line).context("parsing KataGo protocol message")?;
        // Only termination acknowledgements may arrive before the answer.
        if notice.action.as_deref() != Some("terminate") {
            bail!("KataGo sent an unexpected message while answering the version query");
        }
        Ok(None)
    }

    /// The version answer read while waiting for analysis, if any.
    pub fn take_identified(&mut self) -> Option<EngineVersion> {
        self.identified.take()
    }

    /// Recognise the answer to Bermuda's `query_version`, including an error
    /// answer from an engine that does not know the action.
    fn version_answer(&mut self, line: &str) -> Result<Option<EngineVersion>> {
        if !self.identify_pending {
            return Ok(None);
        }
        let notice: ProtocolNotice =
            serde_json::from_str(line).context("parsing KataGo protocol message")?;
        if notice.id.as_deref() != Some(IDENTIFY_REQUEST_ID) {
            return Ok(None);
        }
        self.identify_pending = false;
        Ok(Some(EngineVersion::from_reply(line)?))
    }

    /// The engine's latest standard-error line, updated as it writes.
    pub fn messages(&self) -> EngineMessages {
        self.messages.clone()
    }

    pub fn control(&self) -> KataGoControl {
        KataGoControl {
            stdin: Arc::clone(&self.stdin),
        }
    }

    pub fn analyse(&mut self, request: &AnalysisRequest) -> Result<AnalysisResult> {
        match self.analyse_interruptible(request)? {
            AnalysisOutcome::Complete(result) => Ok(result),
            AnalysisOutcome::Terminated => {
                bail!("KataGo analysis was terminated before producing results")
            }
        }
    }

    pub fn analyse_interruptible(&mut self, request: &AnalysisRequest) -> Result<AnalysisOutcome> {
        self.send_analysis(request)?;
        self.wait_for_analysis(request)
    }

    pub fn send_analysis(&self, request: &AnalysisRequest) -> Result<()> {
        let request_json = analysis_request_json(request)?;

        let mut guard = self
            .stdin
            .lock()
            .map_err(|_| anyhow::anyhow!("KataGo stdin mutex is poisoned"))?;

        let stdin = guard.as_mut().context("KataGo stdin is already closed")?;

        writeln!(stdin, "{request_json}").context("writing KataGo analysis request")?;

        stdin.flush().context("flushing KataGo analysis request")?;

        Ok(())
    }

    pub fn wait_for_analysis(&mut self, request: &AnalysisRequest) -> Result<AnalysisOutcome> {
        let mut warnings = HashMap::new();
        loop {
            if let Some((_, outcome)) = self.wait_for_any_analysis(
                &[request], &mut warnings, Duration::from_secs(60))? {
                return Ok(outcome);
            }
        }
    }

    /// Receive a reply for any submitted request. The channel wakes immediately
    /// on output; the timeout lets whole-game callers check pause/deadline flags.
    pub(crate) fn wait_for_any_analysis(&mut self, requests: &[&AnalysisRequest],
        warnings: &mut HashMap<String, Vec<String>>, timeout: Duration,
    ) -> Result<Option<(String, AnalysisOutcome)>> {
        let line = match self.responses.recv_timeout(timeout) {
            Ok(line) => line.context("reading KataGo analysis response")?,
            Err(RecvTimeoutError::Timeout) => return Ok(None),
            Err(RecvTimeoutError::Disconnected) => bail!("KataGo closed stdout before returning analysis"),
        };
        let line = line.trim();
        if line.is_empty() { return Ok(None); }
        // The answer to Bermuda's version query is kept for `take_identified`.
        if let Some(version) = self.version_answer(line)? {
            self.identified = Some(version);
            return Ok(None);
        }
        let notice: ProtocolNotice = serde_json::from_str(line).context("parsing KataGo protocol message")?;
        if notice.action.as_deref() == Some("terminate") { return Ok(None); }
        let request = notice.id.as_deref().map(|id| {
            requests.iter().copied().find(|r| r.id == id)
                .with_context(|| format!("KataGo returned a response for unknown request {id:?}"))
        }).transpose()?;
        if let Some(error) = notice.error {
            bail!("KataGo error{}: {error}", notice.field.map(|f| format!(" for field {f:?}")).unwrap_or_default());
        }
        if let Some(warning) = notice.warning {
            let text = format!("KataGo warning{}: {warning}",
                notice.field.map(|f| format!(" for field {f:?}")).unwrap_or_default());
            if let Some(request) = request {
                warnings.entry(request.id.clone()).or_default().push(text);
            } else {
                for request in requests { warnings.entry(request.id.clone()).or_default().push(text.clone()); }
            }
            return Ok(None);
        }
        let request = request.context("KataGo analysis response has no request id")?;
        if notice.no_results {
            warnings.remove(&request.id);
            return Ok(Some((request.id.clone(), AnalysisOutcome::Terminated)));
        }
        let mut result = parse_analysis_response(line, request.board_size)?;
        if result.is_during_search { return Ok(None); }
        result.check_position(request);
        result.warnings = warnings.remove(&request.id).unwrap_or_default();
        Ok(Some((request.id.clone(), AnalysisOutcome::Complete(result))))
    }

    pub fn shutdown(mut self) -> Result<()> {
        // Closing stdin asks KataGo to finish any queued work and exit cleanly.
        self.stdin
            .lock()
            .map_err(|_| anyhow::anyhow!("KataGo stdin mutex is poisoned"))?
            .take();

        let Some(mut child) = self.child.take() else {
            return Ok(());
        };

        let status = child.wait().context("waiting for KataGo to exit")?;

        if !status.success() {
            bail!("KataGo exited with status {status}");
        }

        Ok(())
    }
}

impl Drop for KataGoProcess {
    fn drop(&mut self) {
        if let Ok(mut stdin) = self.stdin.lock() {
            stdin.take();
        }

        if let Some(mut child) = self.child.take() {
            match child.try_wait() {
                Ok(Some(_)) => {}
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
        // A launcher may leave another process holding stdout. Do not let that
        // prevent Pause or application shutdown; normal readers finish at EOF.
        if let Some(reader) = self.reader.take() {
            if reader.is_finished() { let _ = reader.join(); }
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminationQuery<'a> {
    id: &'a str,
    action: &'static str,
    terminate_id: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProtocolQuery<'a> {
    id: &'a str,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    initial_stones: Vec<[String; 2]>,

    initial_player: &'static str,
    moves: Vec<[String; 2]>,
    rules: &'a str,
    komi: f64,
    board_x_size: u8,
    board_y_size: u8,
    max_visits: u64,
}

#[derive(Debug, Deserialize)]
struct ProtocolNotice {
    id: Option<String>,
    error: Option<String>,
    warning: Option<String>,
    field: Option<String>,

    action: Option<String>,

    #[serde(rename = "noResults", default)]
    no_results: bool,
}

#[derive(Debug, Deserialize)]
struct ProtocolResponse {
    id: String,

    #[serde(rename = "isDuringSearch", default)]
    is_during_search: bool,

    #[serde(rename = "turnNumber")]
    turn_number: u32,

    #[serde(rename = "moveInfos")]
    move_infos: Vec<Box<serde_json::value::RawValue>>,

    #[serde(rename = "rootInfo")]
    root_info: ProtocolRootInfo,
}

#[derive(Debug, Deserialize)]
struct ProtocolMoveInfo {
    #[serde(rename = "move")]
    vertex: String,

    visits: u64,

    #[serde(rename = "scoreLead")]
    score_lead: f64,

    winrate: f64,

    #[serde(default, deserialize_with = "read_line")]
    pv: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ProtocolRootInfo {
    #[serde(rename = "currentPlayer")]
    current_player: String,

    #[serde(rename = "scoreLead")]
    score_lead: f64,

    winrate: f64,
    visits: u64,
}

fn termination_request_json(action_id: &str, terminate_id: &str) -> Result<String> {
    if action_id.trim().is_empty() {
        bail!("KataGo termination action id must not be empty");
    }

    if terminate_id.trim().is_empty() {
        bail!("KataGo termination target id must not be empty");
    }

    let query = TerminationQuery {
        id: action_id,
        action: "terminate",
        terminate_id,
    };

    serde_json::to_string(&query).context("serialising KataGo termination request")
}

fn analysis_request_json(request: &AnalysisRequest) -> Result<String> {
    if !(1..=19).contains(&request.board_size) {
        bail!(
            "unsupported Bermuda analysis board size {}",
            request.board_size
        );
    }

    if request.max_visits == 0 {
        bail!("KataGo analysis max_visits must be greater than zero");
    }

    let initial_stones = request
        .initial_stones
        .iter()
        .map(|stone| {
            Ok([
                protocol_colour(stone.colour).to_owned(),
                format_vertex(AnalysisVertex::Point(stone.point), request.board_size)?,
            ])
        })
        .collect::<Result<Vec<_>>>()?;

    let moves = request
        .moves
        .iter()
        .map(|mv| {
            Ok([
                protocol_colour(mv.colour).to_owned(),
                format_vertex(mv.vertex, request.board_size)?,
            ])
        })
        .collect::<Result<Vec<_>>>()?;

    let query = ProtocolQuery {
        id: &request.id,
        initial_stones,
        initial_player: protocol_colour(request.initial_player),
        moves,
        rules: &request.rules,
        komi: request.komi,
        board_x_size: request.board_size,
        board_y_size: request.board_size,
        max_visits: request.max_visits,
    };

    serde_json::to_string(&query).context("serialising KataGo analysis request")
}

fn protocol_colour(colour: Colour) -> &'static str {
    match colour {
        Colour::Black => "B",
        Colour::White => "W",
    }
}

fn format_vertex(vertex: AnalysisVertex, board_size: u8) -> Result<String> {
    match vertex {
        AnalysisVertex::Pass => Ok("pass".to_owned()),

        AnalysisVertex::Point(point) => {
            if point.x >= board_size || point.y >= board_size {
                bail!(
                    "analysis point ({}, {}) is outside a {}x{} board",
                    point.x,
                    point.y,
                    board_size,
                    board_size
                );
            }

            let mut column = b'A' + point.x;

            // GTP coordinates omit I.
            if column >= b'I' {
                column += 1;
            }

            Ok(format!("{}{}", char::from(column), point.y + 1))
        }
    }
}

/// Parse one completed KataGo analysis response into Bermuda-owned types.
///
/// KataGo protocol details are confined to this module. Callers receive
/// board coordinates, colours and numerical analysis rather than JSON fields
/// or GTP coordinate strings.
pub fn parse_analysis_response(json: &str, board_size: u8) -> Result<AnalysisResult> {
    if !(1..=19).contains(&board_size) {
        bail!("unsupported Bermuda analysis board size {board_size}");
    }

    let response: ProtocolResponse =
        serde_json::from_str(json).context("parsing KataGo analysis response")?;

    let current_player = parse_colour(&response.root_info.current_player)?;

    let mut result = AnalysisResult {
        missing_preferences: Default::default(),
        id: response.id,
        turn_number: response.turn_number,
        current_player,
        score_lead: response.root_info.score_lead,
        win_rate: response.root_info.winrate,
        visits: response.root_info.visits,
        candidates: Vec::new(),
        is_during_search: response.is_during_search,
        warnings: Vec::new(),
    };
    result.decode_candidates(response.move_infos, true, |json| {
        let candidate: ProtocolMoveInfo = serde_json::from_str(json).ok()?;
        Some(AnalysisCandidate {
            order: None,
            vertex: parse_vertex(&candidate.vertex, board_size).ok()?,
            visits: candidate.visits,
            score_lead: candidate.score_lead,
            win_rate: candidate.winrate,
            principal_variation: candidate.pv.iter().map(|v| parse_vertex(v, board_size))
                .collect::<Result<Vec<_>>>().unwrap_or_default(),
        })
    });
    result.validate_candidates(board_size, None);
    Ok(result)
}

fn parse_colour(value: &str) -> Result<Colour> {
    match value {
        "B" => Ok(Colour::Black),
        "W" => Ok(Colour::White),
        _ => bail!("unexpected KataGo player colour {value:?}"),
    }
}

fn parse_vertex(value: &str, board_size: u8) -> Result<AnalysisVertex> {
    if value.eq_ignore_ascii_case("pass") {
        return Ok(AnalysisVertex::Pass);
    }

    let bytes = value.as_bytes();

    if bytes.len() < 2 {
        bail!("invalid KataGo coordinate {value:?}");
    }

    let column = bytes[0].to_ascii_uppercase();

    if !column.is_ascii_uppercase() || column == b'I' {
        bail!("invalid KataGo coordinate {value:?}");
    }

    let mut x = column - b'A';
    if column > b'I' {
        x -= 1;
    }

    let row_text = value
        .get(1..)
        .context("KataGo coordinate is not valid UTF-8 at row boundary")?;

    if !row_text.bytes().all(|b| b.is_ascii_digit()) {
        bail!("invalid KataGo coordinate {value:?}");
    }
    let row = row_text
        .parse::<u8>()
        .with_context(|| format!("invalid KataGo coordinate {value:?}"))?;

    if x >= board_size || row == 0 || row > board_size {
        bail!("KataGo coordinate {value:?} is outside a {board_size}x{board_size} board");
    }

    Ok(AnalysisVertex::Point(AnalysisPoint { x, y: row - 1 }))
}

/// Fake engines for tests: Python scripts run through a shell wrapper.
///
/// Executing a file just written can fail with ETXTBSY while other test
/// threads fork. So each directory gets one wrapper, written once and probed
/// until it runs, and each fake engine is a symlink to it running the script
/// beside the link, which is plain data and can be rewritten freely.
#[cfg(all(test, unix))]
pub(crate) mod fake_engine {
    use std::{
        os::unix::fs::PermissionsExt,
        path::{Path, PathBuf},
        process::{Command, Stdio},
    };

    /// Make `directory/name` an engine running the Python `script`.
    pub(crate) fn install(directory: &Path, name: &str, script: &str) -> PathBuf {
        let wrapper = directory.join(".fake-engine");
        if !wrapper.exists() {
            std::fs::write(&wrapper, "#!/bin/sh\nexec python3 \"$0.py\" \"$@\"\n").unwrap();
            std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
            // Runs `.fake-engine.py`, which doesn't exist: harmless.
            while let Err(error) = Command::new(&wrapper)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .status()
            {
                assert_eq!(error.raw_os_error(), Some(26), "{error}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let program = directory.join(name);
        let mut script_path = program.clone().into_os_string();
        script_path.push(".py");
        std::fs::write(script_path, script).unwrap();
        if !program.exists() {
            std::os::unix::fs::symlink(&wrapper, &program).unwrap();
        }
        program
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESPONSE: &str = r#"
    {
      "id": "bermuda-smoke",
      "moveInfos": [
        {
          "move": "Q16",
          "visits": 9,
          "scoreLead": -0.385083483,
          "winrate": 0.471208354,
          "pv": ["Q16", "D4", "pass"]
        }
      ],
      "rootInfo": {
        "currentPlayer": "B",
        "scoreLead": -0.37419635,
        "visits": 55,
        "winrate": 0.471942894
      },
      "turnNumber": 0
    }
    "#;

    #[test]
    fn parses_analysis_response_into_bermuda_types() {
        let result = parse_analysis_response(RESPONSE, 19).expect("parse analysis");

        assert_eq!(result.id, "bermuda-smoke");
        assert_eq!(result.turn_number, 0);
        assert_eq!(result.current_player, Colour::Black);
        assert_eq!(result.visits, 55);
        assert_eq!(result.candidates.len(), 1);

        let candidate = &result.candidates[0];

        assert_eq!(
            candidate.vertex,
            AnalysisVertex::Point(AnalysisPoint { x: 15, y: 15 })
        );
        assert_eq!(candidate.visits, 9);
        assert_eq!(
            candidate.principal_variation,
            vec![
                AnalysisVertex::Point(AnalysisPoint { x: 15, y: 15 }),
                AnalysisVertex::Point(AnalysisPoint { x: 3, y: 3 }),
                AnalysisVertex::Pass,
            ]
        );
    }

    #[test]
    fn preference_follows_order_across_storage_and_validation() -> Result<()> {
        let mut response: serde_json::Value = serde_json::from_str(RESPONSE)?;
        response["moveInfos"] = serde_json::json!([
            {"move":"D4","order":3,"visits":25,"scoreLead":1,"winrate":0.5},
            {"move":"A1","order":2,"visits":12,"scoreLead":8,"winrate":0.6},
            {"move":"B2","order":1,"visits":10,"scoreLead":2,"winrate":0.9},
            {"move":"pass","order":0,"visits":1,"scoreLead":0,"winrate":0.4}
        ]);
        let result = parse_analysis_response(&response.to_string(), 19)?;
        let saved = serde_json::to_string(&result)?;
        let restored: AnalysisResult = serde_json::from_str(&saved)?;
        assert_eq!(result, restored);
        assert_eq!(restored.preferred_index(), Some(3));
        assert_eq!(restored.preferred_candidate().unwrap().vertex, AnalysisVertex::Pass);
        assert_eq!(restored.candidates.iter().map(|c| (c.order, c.visits)).collect::<Vec<_>>(),
            [(Some(3), 25), (Some(2), 12), (Some(1), 10), (Some(0), 1)]);

        // A rejected alternative must not hide a valid preference.
        response["moveInfos"][0]["visits"] = 0.into();
        let result = parse_analysis_response(&response.to_string(), 19)?;
        assert_eq!(result.preferred_index(), Some(2));
        Ok(())
    }

    #[test]
    fn missing_or_ambiguous_preference_never_promotes_an_alternative() -> Result<()> {
        let mut response: serde_json::Value = serde_json::from_str(RESPONSE)?;
        let good = response["moveInfos"][0].clone();
        for entries in [
            serde_json::json!([good]),
            serde_json::json!([good, {"move":"pass","order":0,"visits":0,"scoreLead":0,"winrate":0.5}]),
            serde_json::json!([good, {"move":"Q16","order":0,"visits":1,"scoreLead":0,"winrate":0.5}]),
            serde_json::json!([good, {"order":0,"move":"I9"}]),
            serde_json::json!([{"order":0,"move":"pass","visits":1,"scoreLead":0,"winrate":0.5},
                {"order":0,"visits":"bad"}]),
            serde_json::json!([{"order":0,"move":"pass","visits":1,"scoreLead":0,"winrate":0.5},
                {"order":0,"move":"A1","visits":5,"scoreLead":0,"winrate":0.5}]),
        ] {
            response["moveInfos"] = entries;
            let result = parse_analysis_response(&response.to_string(), 19)?;
            assert!(!result.candidates.is_empty());
            assert!(result.preferred_candidate().is_none());
            let reopened: AnalysisResult = serde_json::from_str(&serde_json::to_string(&result)?)?;
            assert!(reopened.preferred_candidate().is_none());
        }
        Ok(())
    }

    #[test]
    fn only_unranked_historical_arrays_allow_source_order_fallback() -> Result<()> {
        let mut response: serde_json::Value = serde_json::from_str(RESPONSE)?;
        let result = parse_analysis_response(RESPONSE, 19)?;
        let mut historical = serde_json::to_value(&result)?;
        historical.as_object_mut().unwrap().remove("missing_preferences");
        let mut second = historical["candidates"][0].clone();
        second["vertex"] = serde_json::json!(AnalysisVertex::Pass);
        second["visits"] = 90.into();
        historical["candidates"].as_array_mut().unwrap().push(second);
        let restored: AnalysisResult = serde_json::from_value(historical.clone())?;
        assert_eq!(restored.preferred_candidate().unwrap().visits, 9);
        let mut filtered = historical.clone();
        filtered["missing_preferences"] = serde_json::json!({
            "first": true, "review": false, "reply": false
        });
        assert!(serde_json::from_value::<AnalysisResult>(filtered)?.preferred_candidate().is_none());

        for rank in serde_json::json!([null, "0", -1, 0.5, false, 1]).as_array().unwrap() {
            historical["candidates"][0]["order"] = rank.clone();
            response["moveInfos"][0]["order"] = rank.clone();
            for result in [serde_json::from_value::<AnalysisResult>(historical.clone())?,
                           parse_analysis_response(&response.to_string(), 19)?] {
                assert_eq!(result.candidates[0].visits, 9);
                assert!(result.preferred_candidate().is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn isolates_malformed_candidates_without_promoting_survivors() -> Result<()> {
        let mut response: serde_json::Value = serde_json::from_str(RESPONSE)?;
        let good = response["moveInfos"][0].clone();
        response["moveInfos"] = serde_json::json!([
            {"move":"A1","visits":9,"scoreLead":0,"winrate":1.1},
            good,
            {"move":"A2","visits":0,"scoreLead":0,"winrate":0},
            {"move":"A3","visits":1,"scoreLead":900,"winrate":1,"pv":["D4"]},
            {"move":"A4","visits":1,"scoreLead":0,"winrate":0,"pv":["A4","I1"]},
            {"move":"pass","visits":1,"scoreLead":-800,"winrate":0,"pv":42},
            {"move":"D3","visits":1,"scoreLead":"bad","winrate":0},
            good
        ]);
        let result = parse_analysis_response(&response.to_string(), 19)?;
        assert_eq!(result.visits, 55);
        assert_eq!(result.candidates.iter().map(|c| format_vertex(c.vertex, 19).unwrap())
            .collect::<Vec<_>>(), ["Q16", "A3", "A4", "pass"]);
        assert!(result.candidates[1..].iter().all(|c| c.principal_variation.is_empty()));
        assert!(result.preferred_candidate().is_none());
        assert_eq!(serde_json::from_value::<AnalysisResult>(serde_json::to_value(&result)?)?, result);
        let overflow = RESPONSE.replace("-0.385083483", "1e999");
        assert!(parse_analysis_response(&overflow, 19)?.candidates.is_empty());
        Ok(())
    }

    #[test]
    fn rejects_invalid_gtp_coordinate() {
        let response = RESPONSE.replace("\"Q16\"", "\"I16\"");

        assert!(parse_analysis_response(&response, 19).unwrap().candidates.is_empty());
    }

    #[test]
    fn rejects_coordinate_outside_board() {
        let response = RESPONSE.replace("\"Q16\"", "\"T20\"");

        assert!(parse_analysis_response(&response, 19).unwrap().candidates.is_empty());
    }
    fn position_from_sgf(sgf: &str, move_number: usize) -> AnalysisPosition {
        let collection = crate::parse_collection(sgf.as_bytes()).expect("parse SGF");

        let record = crate::extract_main_variation(&collection).expect("extract game");

        let positions = crate::replay_positions(&record).expect("replay game");

        analysis_position_from_states(&positions, move_number).expect("convert replay position")
    }

    #[test]
    fn sample_sgf_has_external_coordinates_and_unchanged_storage() {
        let sgf = b"(;SZ[19];B[qd];W[dp];B[pq];W[dd];B[oc];W[jp];B[po])";
        let collection = crate::parse_collection(sgf).unwrap();
        let record = crate::extract_main_variation(&collection).unwrap();
        let states = crate::replay_positions(&record).unwrap();
        let analysis = analysis_position_from_states(&states, 7).unwrap();
        let expected = ["R16", "D4", "Q3", "D16", "P17", "K4", "Q5"];
        for (i, name) in expected.iter().enumerate() {
            let point = record.moves[i].point.unwrap();
            assert_eq!(states[i + 1].board.point_name(point).unwrap(), *name);
            assert_eq!(format_vertex(analysis.moves[i].vertex, 19).unwrap(), *name);
        }
        assert_eq!(record.moves[0].point, Some(3 * 19 + 16));
        assert_eq!(record.moves[6].point, Some(14 * 19 + 15));
        let written = crate::write_game_record_sgf(&record).unwrap();
        let restored = crate::extract_main_variation(
            &crate::parse_collection(written.as_bytes()).unwrap()).unwrap();
        assert_eq!(record, restored);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.bin");
        crate::write_move_file(&path, &record).unwrap();
        assert_eq!(crate::read_move_file(&path).unwrap(), record);
    }

    #[test]
    fn converts_ordinary_move_history() {
        let position = position_from_sgf("(;FF[4]GM[1]SZ[19];B[dd];W[pq])", 2);

        assert_eq!(position.board_size, 19);
        assert!(position.initial_stones.is_empty());
        assert_eq!(position.initial_player, Colour::Black);
        assert_eq!(position.current_player, Colour::Black);

        assert_eq!(
            position.moves,
            vec![
                AnalysisMove {
                    colour: Colour::Black,
                    vertex: AnalysisVertex::Point(AnalysisPoint { x: 3, y: 15 }),
                },
                AnalysisMove {
                    colour: Colour::White,
                    vertex: AnalysisVertex::Point(AnalysisPoint { x: 15, y: 2 }),
                },
            ]
        );
    }

    #[test]
    fn converts_pass_in_real_move_history() {
        let position = position_from_sgf("(;FF[4]GM[1]SZ[19];B[];W[dd])", 1);

        assert_eq!(position.current_player, Colour::White);

        assert_eq!(
            position.moves,
            vec![AnalysisMove {
                colour: Colour::Black,
                vertex: AnalysisVertex::Pass,
            }]
        );
    }

    #[test]
    fn converts_resolved_setup_board_and_white_to_move() {
        let position = position_from_sgf("(;FF[4]GM[1]SZ[19]AB[dd][pd]AW[dp]AE[pd];W[qp])", 0);

        assert_eq!(position.initial_player, Colour::White);
        assert_eq!(position.current_player, Colour::White);
        assert!(position.moves.is_empty());

        assert_eq!(
            position.initial_stones,
            vec![
                AnalysisStone {
                    colour: Colour::Black,
                    point: AnalysisPoint { x: 3, y: 15 },
                },
                AnalysisStone {
                    colour: Colour::White,
                    point: AnalysisPoint { x: 3, y: 3 },
                },
            ]
        );
    }

    #[test]
    fn converts_only_moves_up_to_requested_position() {
        let position = position_from_sgf("(;FF[4]GM[1]SZ[19];B[dd];W[pq])", 1);

        assert_eq!(position.moves.len(), 1);
        assert_eq!(position.current_player, Colour::White);

        assert_eq!(
            position.moves[0],
            AnalysisMove {
                colour: Colour::Black,
                vertex: AnalysisVertex::Point(AnalysisPoint { x: 3, y: 15 }),
            }
        );
    }

    #[test]
    fn serialises_analysis_request_as_katago_json() {
        let request = AnalysisRequest {
            id: "request-1".to_owned(),
            board_size: 19,
            rules: "japanese".to_owned(),
            komi: 6.5,
            initial_stones: vec![
                AnalysisStone {
                    colour: Colour::Black,
                    point: AnalysisPoint { x: 3, y: 3 },
                },
                AnalysisStone {
                    colour: Colour::White,
                    point: AnalysisPoint { x: 15, y: 15 },
                },
            ],
            initial_player: Colour::White,
            moves: vec![
                AnalysisMove {
                    colour: Colour::Black,
                    vertex: AnalysisVertex::Point(AnalysisPoint { x: 15, y: 15 }),
                },
                AnalysisMove {
                    colour: Colour::White,
                    vertex: AnalysisVertex::Pass,
                },
            ],
            max_visits: 50,
        };

        let json = analysis_request_json(&request).expect("serialise request");
        let value: serde_json::Value =
            serde_json::from_str(&json).expect("request must be valid JSON");

        assert_eq!(value["id"].as_str(), Some("request-1"));
        assert_eq!(value["boardXSize"].as_u64(), Some(19));
        assert_eq!(value["boardYSize"].as_u64(), Some(19));
        assert_eq!(value["maxVisits"].as_u64(), Some(50));
        assert_eq!(value["initialPlayer"].as_str(), Some("W"));
        assert_eq!(value["initialStones"][0][0].as_str(), Some("B"));
        assert_eq!(value["initialStones"][0][1].as_str(), Some("D4"));
        assert_eq!(value["initialStones"][1][0].as_str(), Some("W"));
        assert_eq!(value["initialStones"][1][1].as_str(), Some("Q16"));
        assert_eq!(value["moves"][0][0].as_str(), Some("B"));
        assert_eq!(value["moves"][0][1].as_str(), Some("Q16"));
        assert_eq!(value["moves"][1][0].as_str(), Some("W"));
        assert_eq!(value["moves"][1][1].as_str(), Some("pass"));
    }

    #[test]
    fn serialises_termination_request_as_katago_json() {
        let json =
            termination_request_json("cancel-2", "request-1").expect("serialise termination");

        let value: serde_json::Value =
            serde_json::from_str(&json).expect("termination request must be valid JSON");

        assert_eq!(value["id"].as_str(), Some("cancel-2"));
        assert_eq!(value["action"].as_str(), Some("terminate"));
        assert_eq!(value["terminateId"].as_str(), Some("request-1"));
    }

    #[test]
    fn recognises_terminated_response_without_results() {
        let notice: ProtocolNotice = serde_json::from_str(
            r#"{"id":"request-1","isDuringSearch":false,"noResults":true,"turnNumber":3}"#,
        )
        .expect("parse terminated response");

        assert_eq!(notice.id.as_deref(), Some("request-1"));
        assert!(notice.no_results);
        assert!(notice.action.is_none());
    }

    #[test]
    fn gtp_output_skips_i_column() {
        let vertex = AnalysisVertex::Point(AnalysisPoint { x: 8, y: 0 });

        assert_eq!(format_vertex(vertex, 19).unwrap(), "J1");
    }

    #[test]
    fn parses_version_answer_with_and_without_identity() {
        let full = EngineVersion::from_reply(
            r#"{"id":"bermuda-identify","action":"query_version","version":"1.18.1","git_hash":"abc",
                "identity":{"network":"kata1-b18","network_sha256":"0123","analysis_config_sha256":"4567",
                "forwarder":"wrapper 0.2","server_revision":"r1"}}"#,
        )
        .expect("parse full answer");
        assert_eq!(full.version.as_deref(), Some("1.18.1"));
        assert_eq!(full.git_hash.as_deref(), Some("abc"));
        let identity = full.identity.expect("identity kept");
        assert_eq!(identity["network_sha256"], "0123");
        assert_eq!(identity["server_revision"], "r1");

        let plain = EngineVersion::from_reply(
            r#"{"id":"bermuda-identify","action":"query_version","version":"1.18.1","git_hash":"abc"}"#,
        )
        .expect("parse plain answer");
        assert_eq!(plain.version.as_deref(), Some("1.18.1"));
        assert!(plain.identity.is_none());

        // Without the network's hash the section cannot identify anything.
        let incomplete = EngineVersion::from_reply(
            r#"{"id":"bermuda-identify","version":"1.18.1","identity":{"network":"kata1-b18","network_sha256":" "}}"#,
        )
        .expect("parse incomplete answer");
        assert_eq!(incomplete.version.as_deref(), Some("1.18.1"));
        assert!(incomplete.identity.is_none());

        let error = EngineVersion::from_reply(
            r#"{"id":"bermuda-identify","error":"Unknown action: query_version"}"#,
        )
        .expect("parse error answer");
        assert_eq!(error, EngineVersion::default());
    }

    /// A fake engine that answers `query_version` with `answer` (JSON, or
    /// `null` for no answer at all) and analyses any position instantly.
    #[cfg(unix)]
    fn fake_engine(directory: &std::path::Path, answer: &str) -> KataGoConfiguration {
        let executable = super::fake_engine::install(
            directory,
            "engine",
            &format!(
                r#"#!/usr/bin/env python3
import sys,json
ANSWER=json.loads({answer:?})
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action')=='query_version':
  if ANSWER is not None: print(json.dumps(dict(ANSWER,id=r['id'])),flush=True)
  continue
 if r.get('action'): continue
 print(json.dumps({{'id':r['id'],'turnNumber':len(r['moves']),'isDuringSearch':False,'rootInfo':{{'currentPlayer':'B','visits':10,'scoreLead':1,'winrate':0.5}},'moveInfos':[{{'move':'pass','visits':10,'scoreLead':1,'winrate':0.5,'pv':['pass']}}]}}),flush=True)
"#
            ),
        );
        KataGoConfiguration::new(
            executable,
            directory.join("model"),
            directory.join("config"),
            directory,
        )
    }

    #[cfg(unix)]
    fn empty_board(id: &str) -> AnalysisRequest {
        AnalysisRequest {
            id: id.to_owned(),
            board_size: 19,
            rules: "japanese".to_owned(),
            komi: 6.5,
            initial_stones: Vec::new(),
            initial_player: Colour::Black,
            moves: Vec::new(),
            max_visits: 10,
        }
    }

    #[cfg(unix)]
    #[test]
    fn identifies_engine_then_analyses() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let configuration = fake_engine(
            directory.path(),
            r#"{"action":"query_version","version":"1.18.1","git_hash":"abc"}"#,
        );
        let mut process = KataGoProcess::start(&configuration)?;
        let version = process.identify()?;
        assert_eq!(version.version.as_deref(), Some("1.18.1"));
        assert_eq!(version.git_hash.as_deref(), Some("abc"));
        assert_eq!(process.analyse(&empty_board("after"))?.id, "after");
        assert!(process.take_identified().is_none());
        process.shutdown()
    }

    #[cfg(unix)]
    #[test]
    fn version_answer_is_collected_while_waiting_for_analysis() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let configuration = fake_engine(
            directory.path(),
            r#"{"action":"query_version","version":"1.18.1"}"#,
        );
        let mut process = KataGoProcess::start(&configuration)?;
        process.request_identity()?;
        assert_eq!(process.analyse(&empty_board("first"))?.id, "first");
        let version = process.take_identified().expect("answer kept");
        assert_eq!(version.version.as_deref(), Some("1.18.1"));
        assert!(version.git_hash.is_none());
        process.shutdown()
    }

    #[cfg(unix)]
    #[test]
    fn engines_without_a_version_still_analyse() -> Result<()> {
        let directory = tempfile::tempdir()?;

        // An engine that never answers the query.
        let configuration = fake_engine(directory.path(), "null");
        let mut process = KataGoProcess::start(&configuration)?;
        process.request_identity()?;
        assert_eq!(process.analyse(&empty_board("silent"))?.id, "silent");
        assert!(process.take_identified().is_none());
        process.shutdown()?;

        // A KataGo too old to know the action answers with an error.
        let configuration = fake_engine(directory.path(), r#"{"error":"Unknown action"}"#);
        let mut process = KataGoProcess::start(&configuration)?;
        assert_eq!(process.identify()?, EngineVersion::default());
        assert_eq!(process.analyse(&empty_board("old"))?.id, "old");
        process.request_identity()?;
        assert_eq!(process.analyse(&empty_board("again"))?.id, "again");
        assert_eq!(process.take_identified(), Some(EngineVersion::default()));
        process.shutdown()
    }

    #[cfg(unix)]
    #[test]
    fn passes_files_only_to_local_engines() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let executable = super::fake_engine::install(
            directory.path(),
            "engine",
            r#"#!/usr/bin/env python3
import sys,json
with open('args.json','w') as f: json.dump(sys.argv[1:],f)
for line in sys.stdin:
 r=json.loads(line)
 print(json.dumps({'id':r['id'],'action':'query_version','version':'1.18.1'}),flush=True)
"#,
        );
        let arguments = |configuration: &KataGoConfiguration| -> Result<serde_json::Value> {
            let mut process = KataGoProcess::start(configuration)?;
            process.identify()?;
            process.shutdown()?;
            Ok(serde_json::from_str(&std::fs::read_to_string(
                directory.path().join("args.json"),
            )?)?)
        };
        let local = KataGoConfiguration::new(&executable, "/n.bin.gz", "/a.cfg", directory.path());
        assert_eq!(
            arguments(&local)?,
            serde_json::json!([
                "analysis",
                "-model",
                "/n.bin.gz",
                "-config",
                "/a.cfg",
                "-override-config",
                "reportAnalysisWinratesAs=BLACK"
            ])
        );
        let remote = KataGoConfiguration::remote(&executable, "cloud", directory.path());
        assert_eq!(
            arguments(&remote)?,
            serde_json::json!([
                "analysis",
                "-override-config",
                "reportAnalysisWinratesAs=BLACK"
            ])
        );
        Ok(())
    }
}
