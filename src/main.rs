mod commands;

use anyhow::Result;
use bermuda::{
    Pattern, PatternRect, PatternSearchOptions, PatternSearchQuery, PatternSearchScope,
    SearchEngine, board_display,
    game_list::{
        GameColumn, GameListQuery, GameResultFilter, PlayerColour, SortDirection, SortField,
    },
    import_directory,
    importer::ImportOutcome,
    index_build, pattern_index_build,
    project_manager::ProjectManager,
};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "bermuda",
    version,
    about = "Professional Go game database tools"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliPlayerColour {
    Black,
    White,
    Either,
}

impl From<CliPlayerColour> for PlayerColour {
    fn from(value: CliPlayerColour) -> Self {
        match value {
            CliPlayerColour::Black => Self::Black,
            CliPlayerColour::White => Self::White,
            CliPlayerColour::Either => Self::Either,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliGameResult {
    Any,
    BlackWin,
    WhiteWin,
    Jigo,
    Void,
}

impl From<CliGameResult> for GameResultFilter {
    fn from(value: CliGameResult) -> Self {
        match value {
            CliGameResult::Any => Self::Any,
            CliGameResult::BlackWin => Self::BlackWin,
            CliGameResult::WhiteWin => Self::WhiteWin,
            CliGameResult::Jigo => Self::Jigo,
            CliGameResult::Void => Self::Void,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliGameColumn {
    Date,
    BlackPlayer,
    WhitePlayer,
    Result,
    Event,
}

impl From<CliGameColumn> for GameColumn {
    fn from(value: CliGameColumn) -> Self {
        match value {
            CliGameColumn::Date => Self::Date,
            CliGameColumn::BlackPlayer => Self::BlackPlayer,
            CliGameColumn::WhitePlayer => Self::WhitePlayer,
            CliGameColumn::Result => Self::Result,
            CliGameColumn::Event => Self::Event,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliSortDirection {
    Ascending,
    Descending,
}

impl From<CliSortDirection> for SortDirection {
    fn from(value: CliSortDirection) -> Self {
        match value {
            CliSortDirection::Ascending => Self::Ascending,
            CliSortDirection::Descending => Self::Descending,
        }
    }
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Compare SGF records against a closed project without modifying it.
    AuditSgfDir {
        project: PathBuf,
        directory: PathBuf,
        /// Create a new JSON Lines file of absent and invalid records.
        #[arg(long)]
        report: Option<PathBuf>,
        /// Create a new JSON Lines file of every 19×19 occurrence.
        #[arg(long)]
        inventory: Option<PathBuf>,
    },

    /// Check managed move files read-only. Close the project first.
    AuditMoves { project: PathBuf },

    /// Create a new Bermuda project.
    Init {
        /// Name of the project.
        name: String,

        /// Directory in which to create the project.
        project: PathBuf,
    },

    /// Import one SGF into an existing Bermuda project.
    ImportOne {
        /// Bermuda project directory.
        project: PathBuf,

        /// Source collection name, for example GoGoD or go4go.
        source: String,

        /// Source release or update version.
        version: String,

        /// SGF file to import.
        sgf: PathBuf,
    },
    /// Import every SGF below a directory into a Bermuda project.
    ImportDir {
        /// Bermuda project directory.
        project: PathBuf,

        /// Source collection name, for example GoGoD or go4go.
        source: String,

        /// Source release or update version.
        version: String,

        /// Directory containing SGF files.
        directory: PathBuf,
    },
    /// List games in a Bermuda project.
    ListGames {
        /// Bermuda project directory.
        project: PathBuf,

        /// Show only games involving this player.
        #[arg(long)]
        player: Option<String>,

        /// Player colour to match.
        #[arg(long, value_enum, default_value = "either")]
        colour: CliPlayerColour,

        /// Earliest game date to include, in YYYY-MM-DD form.
        #[arg(long)]
        date_from: Option<String>,

        /// Latest game date to include, in YYYY-MM-DD form.
        #[arg(long)]
        date_to: Option<String>,

        /// Game result to match.
        #[arg(long, value_enum, default_value = "any")]
        result: CliGameResult,

        /// Column used to sort the game list.
        #[arg(long, value_enum)]
        sort_by: Option<CliGameColumn>,

        /// Direction used with --sort-by.
        #[arg(long, value_enum, requires = "sort_by")]
        sort_direction: Option<CliSortDirection>,

        /// Maximum number of games to display.
        #[arg(long, default_value_t = 200)]
        limit: u32,

        /// Number of matching games to skip.
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },

    /// Display details of one stored game.
    ShowGame {
        /// Bermuda project directory.
        project: PathBuf,

        /// Database game ID.
        game_id: i64,
    },

    /// Find an indexed position from a game and move number.
    FindPosition {
        /// Bermuda project directory.
        project: PathBuf,

        /// Database game ID.
        game_id: i64,

        /// Position after this move number.
        move_number: usize,

        /// Include all rotations and reflections of the whole-board position.
        #[arg(long)]
        symmetries: bool,
    },

    /// Display a position from a game and move number.
    ShowPosition {
        /// Bermuda project directory.
        project: PathBuf,

        /// Database game ID.
        game_id: i64,

        /// Position after this move number.
        move_number: usize,
    },

    /// Build or resume the exact-position index.
    BuildPositionIndex {
        /// Bermuda project directory.
        project: PathBuf,
    },

    /// Build the persistent packed pattern-position index.
    BuildPatternIndex {
        /// Bermuda project directory.
        project: PathBuf,
    },
    /// Find occurrences of an exact position fingerprint.
    FindFingerprint {
        /// Bermuda project directory.
        project: PathBuf,

        /// SHA-256 exact-position fingerprint in hexadecimal.
        fingerprint: String,
    },

    /// Replay a stored game from the database.
    ReplayGame {
        /// Bermuda project directory.
        project: PathBuf,

        /// Database game ID.
        game_id: i64,

        /// Show only a specific move number.
        #[arg(long)]
        move_number: Option<usize>,

        #[arg(long)]
        from: Option<usize>,

        #[arg(long)]
        to: Option<usize>,
    },

    /// Convert the first game and its main variation from SGF to a compact move file.
    Import {
        /// Source SGF file.
        sgf: PathBuf,

        /// Destination .moves file.
        output: PathBuf,
    },

    /// Display metadata and record counts from a compact move file.
    Inspect {
        /// Input .moves file.
        input: PathBuf,
    },

    /// Replay a compact move file and print the resulting board.
    Replay {
        /// Input .moves file.
        input: PathBuf,

        /// Stop after this many moves. By default, replay the complete game.
        #[arg(short = 'n', long)]
        move_number: Option<usize>,
    },

    /// Search a game for a pattern extracted from another position.
    SearchPattern {
        /// Bermuda project directory.
        project: PathBuf,

        /// Game containing the pattern.
        pattern_game_id: i64,

        /// Move containing the pattern.
        pattern_move_number: usize,

        /// Rectangle left coordinate.
        left: u8,

        /// Rectangle bottom coordinate.
        bottom: u8,

        /// Rectangle width.
        width: u8,

        /// Rectangle height.
        height: u8,

        /// Game to search.
        search_game_id: i64,
    },

    /// Search the complete database for a pattern extracted from a position.
    SearchPatternDatabase {
        /// Bermuda project directory.
        project: PathBuf,

        /// Game containing the pattern.
        pattern_game_id: i64,

        /// Move containing the pattern.
        pattern_move_number: usize,

        /// Rectangle left coordinate.
        left: u8,

        /// Rectangle bottom coordinate.
        bottom: u8,

        /// Rectangle width.
        width: u8,

        /// Rectangle height.
        height: u8,

        /// Include rotated equivalents of the pattern.
        #[arg(long)]
        rotations: bool,

        /// Include reflected equivalents of the pattern.
        #[arg(long)]
        reflections: bool,

        /// Include equivalents with black and white reversed.
        #[arg(long)]
        reverse_colours: bool,

        /// Treat empty intersections in the extracted pattern as unconstrained.
        #[arg(long)]
        wildcard_empty: bool,

        /// Ignore candidate positions after this move number.
        #[arg(long)]
        max_match_move: Option<usize>,
    },
}

#[derive(Debug)]
struct PatternSearchRequest {
    project_path: PathBuf,
    pattern_game_id: i64,
    pattern_move_number: usize,
    rect: PatternRect,
    rotations: bool,
    reflections: bool,
    reverse_colours: bool,
    wildcard_empty: bool,
    max_match_move: Option<usize>,
}

#[derive(Debug)]
struct SingleGamePatternSearchRequest {
    project_path: PathBuf,
    pattern_game_id: i64,
    pattern_move_number: usize,
    rect: PatternRect,
    search_game_id: i64,
}

struct AuditOutput {
    path: PathBuf,
    writer: std::io::BufWriter<tempfile::NamedTempFile>,
}

impl AuditOutput {
    fn new(path: PathBuf) -> Result<Self> {
        anyhow::ensure!(!path.try_exists()?, "Output already exists at {}", path.display());
        let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
        let writer = std::io::BufWriter::new(tempfile::NamedTempFile::new_in(parent)?);
        Ok(Self { path, writer })
    }

    fn write(&mut self, entry: &impl serde::Serialize) -> Result<()> {
        use std::io::Write;
        serde_json::to_writer(&mut self.writer, entry)?;
        writeln!(self.writer)?;
        Ok(())
    }

    fn finish(self) -> Result<()> {
        self.writer.into_inner()?.persist_noclobber(self.path)?;
        Ok(())
    }
}

fn audit_sgf_directory(
    project: PathBuf,
    directory: PathBuf,
    report: Option<PathBuf>,
    inventory: Option<PathBuf>,
) -> Result<()> {
    use std::time::{Duration, Instant};

    let start = Instant::now();
    let project = bermuda::project::Project::new("", project);
    anyhow::ensure!(
        report.is_none() || report != inventory,
        "Report and inventory must use different paths"
    );
    let mut report = report.map(AuditOutput::new).transpose()?;
    let mut inventory = inventory.map(AuditOutput::new).transpose()?;
    eprintln!("Reading project game identities...");
    let mut last = Instant::now();
    let summary = bermuda::sgf_audit::run_with_inventory(
        &project,
        &directory,
        |s| {
            if s.files == 0 || last.elapsed() >= Duration::from_secs(1) {
                eprintln!("Examined {} SGF files in {:.1}s", s.files, start.elapsed().as_secs_f64());
                last = Instant::now();
            }
        },
        |finding| {
            if let Some(output) = &mut report {
                output.write(&finding)?;
            }
            Ok(())
        },
        |entry| {
            if let Some(output) = &mut inventory {
                output.write(&entry)?;
            }
            Ok(())
        },
    )?;
    for output in [report, inventory].into_iter().flatten() {
        output.finish()?;
    }
    println!("SGF files examined: {}", summary.files);
    println!("Parsed 19×19 records: {}", summary.parsed_19);
    println!("Non-19×19 records: {}", summary.other_sizes);
    println!("Invalid records: {}", summary.invalid);
    println!("Distinct 19×19 identities: {}", summary.distinct());
    println!("Duplicate records: {}", summary.duplicates());
    println!("Distinct identities already present: {}", summary.present);
    println!("Distinct identities absent: {}", summary.absent);
    println!("Elapsed: {:.3}s", start.elapsed().as_secs_f64());
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::AuditSgfDir { project, directory, report, inventory } => {
            audit_sgf_directory(project, directory, report, inventory)
        }
        Command::AuditMoves { project } => {
            let root = bermuda::project::Project::new("", project).database_root();
            let audit = bermuda::move_audit::audit_move_files(&root)?;
            println!("Checked {} games, {} findings", audit.games, audit.findings.len());
            for finding in &audit.findings {
                if let Some(id) = finding.game_id {
                    print!("Game {id} ");
                }
                println!("{} {:?}", finding.path.display(), finding.problem);
            }
            anyhow::ensure!(audit.findings.is_empty(), "Move audit found inconsistencies");
            Ok(())
        }
        Command::Init { name, project } => {
            let manager = ProjectManager::new();
            manager.create(name, project)?;
            Ok(())
        }
        Command::ImportOne {
            project,
            source,
            version,
            sgf,
        } => import_one(project, source, version, sgf),

        Command::ImportDir {
            project,
            source,
            version,
            directory,
        } => import_sgf_directory(project, source, version, directory),
        Command::ListGames {
            project,
            player,
            colour,
            date_from,
            date_to,
            result,
            sort_by,
            sort_direction,
            limit,
            offset,
        } => {
            let mut query = GameListQuery {
                player,
                colour: colour.into(),
                date_from,
                date_to,
                result: result.into(),
                limit,
                offset,
                ..GameListQuery::default()
            };

            if let Some(column) = sort_by {
                let direction = sort_direction.unwrap_or(match column {
                    CliGameColumn::Date => CliSortDirection::Descending,
                    _ => CliSortDirection::Ascending,
                });

                query.sort_fields = vec![SortField {
                    column: column.into(),
                    direction: direction.into(),
                }];
            }

            list_games(project, query)
        }

        Command::ShowGame { project, game_id } => show_game(project, game_id),

        Command::Import { sgf, output } => commands::import_sgf(sgf, output),

        Command::Inspect { input } => commands::inspect_move_file(input),

        Command::FindFingerprint {
            project,
            fingerprint,
        } => find_position_by_fingerprint(project, fingerprint),

        Command::FindPosition {
            project,
            game_id,
            move_number,
            symmetries,
        } => find_position(project, game_id, move_number, symmetries),

        Command::ReplayGame {
            project,
            game_id,
            move_number,
            from,
            to,
        } => replay_game(project, game_id, move_number, from, to),

        Command::SearchPattern {
            project,
            pattern_game_id,
            pattern_move_number,
            left,
            bottom,
            width,
            height,
            search_game_id,
        } => search_pattern(SingleGamePatternSearchRequest {
            project_path: project,
            pattern_game_id,
            pattern_move_number,
            rect: PatternRect {
                left,
                bottom,
                width,
                height,
            },
            search_game_id,
        }),

        Command::SearchPatternDatabase {
            project,
            pattern_game_id,
            pattern_move_number,
            left,
            bottom,
            width,
            height,
            rotations,
            reflections,
            reverse_colours,
            wildcard_empty,
            max_match_move,
        } => search_pattern_database(PatternSearchRequest {
            project_path: project,
            pattern_game_id,
            pattern_move_number,
            rect: PatternRect {
                left,
                bottom,
                width,
                height,
            },
            rotations,
            reflections,
            reverse_colours,
            wildcard_empty,
            max_match_move,
        }),

        Command::ShowPosition {
            project,
            game_id,
            move_number,
        } => show_position(project, game_id, move_number),

        Command::Replay { input, move_number } => commands::replay_move_file(input, move_number),
        Command::BuildPositionIndex { project } => build_position_index(project),
        Command::BuildPatternIndex { project } => build_pattern_index(project),
    }
}

fn list_games(project_path: PathBuf, query: GameListQuery) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let catalogue = project.catalogue()?;

    let total = catalogue.count(&query)?;
    let games = catalogue.list(&query)?;

    println!("Games in project: {total}");
    println!("Showing: {}", games.len());
    println!();

    println!("ID\tDate\tBlack\tWhite\tResult");

    for game in games {
        println!(
            "{}\t{}\t{}\t{}\t{}",
            game.game_id,
            game.game_date.as_deref().unwrap_or("-"),
            game.black_player.as_deref().unwrap_or("Unknown"),
            game.white_player.as_deref().unwrap_or("Unknown"),
            game.result.as_deref().unwrap_or("-"),
        );
    }

    Ok(())
}

fn show_game(project_path: PathBuf, game_id: i64) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let catalogue = project.catalogue()?;
    let catalogue_row = catalogue.get(game_id)?;

    let game_store = project.game_store()?;
    let game = game_store.load(game_id)?;

    println!("Game ID    : {}", catalogue_row.game_id);
    println!(
        "Date       : {}",
        catalogue_row.game_date.as_deref().unwrap_or("-")
    );
    println!(
        "Black      : {}",
        catalogue_row.black_player.as_deref().unwrap_or("Unknown")
    );
    println!(
        "White      : {}",
        catalogue_row.white_player.as_deref().unwrap_or("Unknown")
    );
    println!(
        "Result     : {}",
        catalogue_row.result.as_deref().unwrap_or("-")
    );
    println!(
        "Event      : {}",
        catalogue_row.event.as_deref().unwrap_or("-")
    );
    println!("Board size : {}×{}", game.board_size, game.board_size);
    println!("Moves      : {}", game.moves.len());
    println!("Setup stones: {}", game.setup.len());

    if let Some(komi) = game.metadata.komi {
        println!("Komi       : {komi}");
    }

    if let Some(handicap) = game.metadata.handicap {
        println!("Handicap   : {handicap}");
    }

    Ok(())
}

fn replay_game(
    project_path: PathBuf,
    game_id: i64,
    move_number: Option<usize>,
    from: Option<usize>,
    to: Option<usize>,
) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let indexer = project.position_indexer()?;
    let game = indexer.read_game_by_id(game_id)?;
    let states = indexer.replay_game_states_by_id(game_id)?;

    let total_moves = states.len().saturating_sub(1);

    if move_number.is_some() && (from.is_some() || to.is_some()) {
        anyhow::bail!("--move-number cannot be used together with --from or --to");
    }

    if let Some(start) = from
        && start > total_moves
    {
        anyhow::bail!(
            "move {} is outside this game; valid range is 0-{}",
            start,
            total_moves
        );
    }

    if let Some(end) = to
        && end > total_moves
    {
        anyhow::bail!(
            "move {} is outside this game; valid range is 0-{}",
            end,
            total_moves
        );
    }

    if let (Some(start), Some(end)) = (from, to)
        && start > end
    {
        anyhow::bail!("--from cannot be greater than --to");
    }

    if let Some(target) = move_number
        && target > total_moves
    {
        anyhow::bail!(
            "move {} is outside this game; valid range is 0-{}",
            target,
            total_moves
        );
    }

    let range_start = from.unwrap_or(0);
    let range_end = to.unwrap_or(total_moves);

    let metadata = &game.metadata;

    println!(
        "{} vs {}",
        metadata.black_player.as_deref().unwrap_or("Unknown Black"),
        metadata.white_player.as_deref().unwrap_or("Unknown White")
    );

    if let Some(event) = &metadata.event {
        println!("Event: {}", event);
    }

    if let Some(date) = &metadata.date {
        println!("Date: {}", date);
    }

    if let Some(result) = &metadata.result {
        println!("Result: {}", result);
    }

    println!("Board: {}x{}", game.board_size, game.board_size);

    if let Some(komi) = metadata.komi {
        println!("Komi: {}", komi);
    }

    if let Some(handicap) = metadata.handicap {
        println!("Handicap: {}", handicap);
    }

    println!();

    println!("Database game ID: {}", game_id);

    match move_number {
        Some(target) => {
            println!("Move {} of {}", target, total_moves);
        }
        None if from.is_some() || to.is_some() => {
            println!(
                "Showing moves {}-{} of {}",
                range_start, range_end, total_moves
            );
        }
        None => {
            println!("Positions: {}", states.len());
            println!("Moves: {}", total_moves);
        }
    }

    println!();

    for state in states {
        let current = state.occurrence.move_number;

        if let Some(target) = move_number {
            if current != target {
                continue;
            }
        } else if current < range_start || current > range_end {
            continue;
        }

        println!("Move {}", current);

        let side = match state.occurrence.side_to_move {
            bermuda::Colour::Black => "Black",
            bermuda::Colour::White => "White",
        };

        println!("{side} to move");

        if let Some(last_move) = state.last_move {
            let colour = match last_move.colour {
                bermuda::Colour::Black => "Black",
                bermuda::Colour::White => "White",
            };

            match last_move.point {
                Some(point) => {
                    let coordinate = state.board.point_name(point)?;
                    println!("Last move: {colour} {coordinate}");
                }
                None => println!("Last move: {colour} pass"),
            }
        }

        println!();
        println!("{}", board_display::render(&state.board));
        println!();
    }

    Ok(())
}

fn import_one(project_path: PathBuf, source: String, version: String, sgf: PathBuf) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let mut importer = project.importer()?;

    match importer.import_file(&source, &version, &sgf)? {
        ImportOutcome::Imported { game_id, move_file } => {
            println!("Imported new game: {game_id}");
            println!("Move file: {}", move_file.display());
        }

        ImportOutcome::AddedSource { game_id } => {
            println!("Game already existed: {game_id}");
            println!("Added source metadata: {source} {version}");
        }

        ImportOutcome::AlreadyImported { game_id } => {
            println!("Already imported from this source and path: game {game_id}");
        }

        ImportOutcome::SkippedBoardSize { board_size } => {
            println!("Skipped: unsupported professional board size {board_size}x{board_size}");
        }
    }

    Ok(())
}

fn build_pattern_index(project_path: PathBuf) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let mut last_reported = 0_usize;

    let outcome = pattern_index_build::run_with_progress(
        &project,
        || false,
        |progress| {
            if progress.processed_games == 0 || progress.processed_games == last_reported {
                return;
            }

            if progress.processed_games.is_multiple_of(1_000)
                || progress.processed_games == progress.total_games
            {
                println!(
                    "Processed {}/{} games ({:.1} games/second)...",
                    progress.processed_games,
                    progress.total_games,
                    progress.rate(),
                );

                last_reported = progress.processed_games;
            }
        },
    )?;

    let summary = match outcome {
        pattern_index_build::PatternIndexBuildOutcome::Completed(summary) => summary,

        pattern_index_build::PatternIndexBuildOutcome::Cancelled(_) => {
            unreachable!("the command-line pattern-index build cannot cancel")
        }
    };

    println!("Pattern index format version: {}", summary.format_version);
    println!("Games in project           : {}", summary.total_games);
    println!();
    println!("Pattern indexing finished");
    println!("Games processed : {}", summary.processed_games);
    println!("Games indexed   : {}", summary.indexed_games);
    println!("Positions       : {}", summary.indexed_positions);
    println!("Errors          : {}", summary.errors);
    println!("Elapsed         : {:.2} seconds", summary.elapsed_seconds);
    println!("Rate            : {:.1} games/second", summary.rate());

    if let Some(index_path) = summary.index_path {
        println!("Index path      : {}", index_path.display());
        println!(
            "Index size      : {} bytes ({:.2} GiB)",
            summary.index_bytes,
            summary.index_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
        );
    } else if summary.errors != 0 {
        println!(
            "Index not published because {} game(s) failed.",
            summary.errors
        );
        println!("Any existing pattern index was left unchanged.");
    }

    if let Some(error_log) = summary.error_log {
        println!("Error log       : {}", error_log.display());
    }

    Ok(())
}

fn build_position_index(project_path: PathBuf) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let mut last_reported = 0_usize;

    let outcome = index_build::run_with_progress(
        &project,
        || false,
        |progress| {
            if progress.stage == index_build::IndexBuildStage::Finalising {
                println!("Finalising search index (remaining time unknown)…");
                return;
            }
            if progress.stage == index_build::IndexBuildStage::Complete {
                return;
            }
            if progress.processed_games == 0 || progress.processed_games == last_reported {
                return;
            }

            if progress.processed_games.is_multiple_of(1_000)
                || progress.processed_games == progress.total_games
            {
                println!(
                    "Processed {}/{} games \
                     ({:.1} games/second)...",
                    progress.processed_games,
                    progress.total_games,
                    progress.rate(),
                );

                last_reported = progress.processed_games;
            }
        },
    )?;

    let summary = match outcome {
        index_build::IndexBuildOutcome::Completed(summary) => summary,

        index_build::IndexBuildOutcome::Cancelled(_) => {
            unreachable!("the command-line index build cannot cancel")
        }
    };

    println!("Position index version: {}", summary.index_version);

    println!("Games awaiting indexing: {}", summary.total_games);

    if summary.total_games == 0 {
        println!("Position index is already up to date.");

        return Ok(());
    }

    println!();
    println!("Position indexing complete");

    println!("Games processed: {}", summary.processed_games);

    println!("Games indexed  : {}", summary.indexed_games);

    println!("Positions      : {}", summary.indexed_positions);

    println!("Errors         : {}", summary.errors);

    println!("Elapsed        : {:.2} seconds", summary.elapsed_seconds);

    println!("Rate           : {:.1} games/second", summary.rate());

    if let Some(error_log) = summary.error_log {
        println!("Error log      : {}", error_log.display());
    }

    Ok(())
}

fn find_position_by_fingerprint(project_path: PathBuf, fingerprint: String) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let indexer = project.position_indexer()?;
    let matches = indexer.find_exact_position(&fingerprint)?;

    println!("Matches: {}", matches.len());

    for position_match in matches {
        let side = match position_match.side_to_move {
            bermuda::Colour::Black => "Black",
            bermuda::Colour::White => "White",
        };

        println!(
            "Game {} — move {} — {} to move",
            position_match.game_id, position_match.move_number, side
        );

        if let Some(ko_point) = position_match.ko_point {
            println!("  Ko point: {ko_point}");
        }
    }

    Ok(())
}

fn find_position(
    project_path: PathBuf,
    game_id: i64,
    move_number: usize,
    symmetries: bool,
) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let indexer = project.position_indexer()?;

    println!("Game {} move {}", game_id, move_number);

    if symmetries {
        let matches = indexer.find_symmetric_matches_from_game(game_id, move_number)?;

        println!("Matches with board symmetries: {}", matches.len());
        println!();

        for m in matches {
            let side = match m.side_to_move {
                bermuda::Colour::Black => "Black",
                bermuda::Colour::White => "White",
            };

            println!(
                "Game {} — move {} — {} to move — {:?}",
                m.game_id, m.move_number, side, m.transformation
            );

            if let Some(ko) = m.ko_point {
                println!("  Ko point: {ko}");
            }
        }
    } else {
        let occurrence = indexer.position_from_game(game_id, move_number)?;

        let fingerprint = occurrence
            .fingerprint
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        let matches = indexer.find_exact_position_with_metadata(&fingerprint)?;

        println!("Matches: {}", matches.len());
        println!();

        for m in matches {
            let side = match m.side_to_move {
                bermuda::Colour::Black => "Black",
                bermuda::Colour::White => "White",
            };

            println!("Game {}", m.game_id);
            println!("Move {}", m.move_number);
            println!("{side} to move");

            if let Some(player) = m.black_player {
                println!("Black: {player}");
            }

            if let Some(player) = m.white_player {
                println!("White: {player}");
            }

            if let Some(event) = m.event {
                println!("Event: {event}");
            }

            if let Some(date) = m.date {
                println!("Date: {date}");
            }

            if let Some(result) = m.result {
                println!("Result: {result}");
            }

            if let Some(ko) = m.ko_point {
                println!("Ko point: {ko}");
            }

            println!();
        }
    }

    let state = indexer.replay_board_position(game_id, move_number)?;

    println!();
    println!("{}", board_display::render(&state.board));

    let side = match state.occurrence.side_to_move {
        bermuda::Colour::Black => "Black",
        bermuda::Colour::White => "White",
    };

    println!("{side} to move");

    Ok(())
}

fn search_pattern(request: SingleGamePatternSearchRequest) -> Result<()> {
    let SingleGamePatternSearchRequest {
        project_path,
        pattern_game_id,
        pattern_move_number,
        rect,
        search_game_id,
    } = request;

    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let indexer = project.position_indexer()?;

    let pattern_state = indexer.replay_board_position(pattern_game_id, pattern_move_number)?;

    let pattern = Pattern::extract(&pattern_state.board, rect)?;

    let query = PatternSearchQuery {
        pattern,
        board_context: None,
        options: PatternSearchOptions::default(),
        scope: PatternSearchScope::Game(search_game_id),
    };

    let search_engine = SearchEngine::new(&project)?;
    let results = search_engine.search_pattern(&query)?;

    let match_count: usize = results.iter().map(|result| result.occurrences.len()).sum();

    println!("Found {match_count} matches in {} games", results.len());

    for result in results {
        for occurrence in result.occurrences {
            if let (Some(left), Some(bottom)) = (occurrence.left, occurrence.bottom) {
                println!(
                    "Game {}, move {}, left {}, bottom {}",
                    result.game_id, occurrence.move_number, left, bottom
                );
            }
        }
    }

    Ok(())
}

fn search_pattern_database(request: PatternSearchRequest) -> Result<()> {
    let PatternSearchRequest {
        project_path,
        pattern_game_id,
        pattern_move_number,
        rect,
        rotations,
        reflections,
        reverse_colours,
        wildcard_empty,
        max_match_move,
    } = request;

    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let indexer = project.position_indexer()?;

    let pattern_state = indexer.replay_board_position(pattern_game_id, pattern_move_number)?;

    let mut pattern = Pattern::extract(&pattern_state.board, rect)?;

    if wildcard_empty {
        for cell in &mut pattern.cells {
            if *cell == bermuda::PatternCell::Empty {
                *cell = bermuda::PatternCell::Any;
            }
        }
    }

    let query = PatternSearchQuery {
        pattern,
        board_context: None,
        options: PatternSearchOptions {
            include_rotations: rotations,
            include_reflections: reflections,
            include_reversed_colours: reverse_colours,
            include_handicap_games: false,
            long_axis_edge_band: None,
            max_match_move,
        },

        scope: PatternSearchScope::Project,
    };

    let search_engine = SearchEngine::new(&project)?;
    let results = search_engine.search_pattern(&query)?;

    let match_count: usize = results.iter().map(|result| result.occurrences.len()).sum();

    println!("Found {match_count} matches in {} games", results.len());

    for result in results {
        for occurrence in result.occurrences {
            if let (Some(left), Some(bottom)) = (occurrence.left, occurrence.bottom) {
                println!(
                    "Game {}, move {}, left {}, bottom {}",
                    result.game_id, occurrence.move_number, left, bottom
                );
            }
        }
    }

    Ok(())
}

fn show_position(project_path: PathBuf, game_id: i64, move_number: usize) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let indexer = project.position_indexer()?;
    let record = indexer.read_game_by_id(game_id)?;
    let state = indexer.replay_board_position(game_id, move_number)?;

    println!("Game {}", game_id);
    println!("Move {}", move_number);

    if let Some(player) = record.metadata.black_player {
        println!("Black: {player}");
    }

    if let Some(player) = record.metadata.white_player {
        println!("White: {player}");
    }

    if let Some(event) = record.metadata.event {
        println!("Event: {event}");
    }

    if let Some(date) = record.metadata.date {
        println!("Date: {date}");
    }

    if let Some(result) = record.metadata.result {
        println!("Result: {result}");
    }

    println!();

    let side = match state.occurrence.side_to_move {
        bermuda::Colour::Black => "Black",
        bermuda::Colour::White => "White",
    };

    println!("{side} to move");
    println!();

    if let Some(last_move) = state.last_move {
        let colour = match last_move.colour {
            bermuda::Colour::Black => "Black",
            bermuda::Colour::White => "White",
        };

        match last_move.point {
            Some(point) => {
                let coordinate = state.board.point_name(point)?;
                println!("Last move: {colour} {coordinate}");
            }
            None => {
                println!("Last move: {colour} pass");
            }
        }

        println!();
    }

    println!("{}", board_display::render(&state.board));

    Ok(())
}

fn import_sgf_directory(
    project_path: PathBuf,
    source: String,
    version: String,
    directory: PathBuf,
) -> Result<()> {
    let project_manager = ProjectManager::new();
    let project = project_manager.open(&project_path)?;

    let mut last_reported = 0_usize;

    let outcome = import_directory::run_with_progress(
        &project,
        &source,
        &version,
        &directory,
        || false,
        |progress| {
            if progress.stage != import_directory::ImportStage::Importing
                || progress.processed == 0
                || progress.processed == last_reported
            {
                return;
            }

            if progress.processed.is_multiple_of(10_000)
                || progress.processed == progress.total_sgf_files
            {
                eprintln!(
                    "Processed {} of {} SGF files \
                     ({:.1} SGF files/second)...",
                    progress.processed,
                    progress.total_sgf_files,
                    progress.rate(),
                );

                last_reported = progress.processed;
            }
        },
    )?;

    let summary = match outcome {
        import_directory::ImportDirectoryOutcome::Completed(summary) => summary,

        import_directory::ImportDirectoryOutcome::Cancelled(_) => {
            unreachable!("the command-line directory import cannot cancel")
        }
    };

    println!();
    println!("Import complete");
    println!("SGF files    : {}", summary.total_sgf_files);
    println!("Processed    : {}", summary.processed);
    println!("Imported     : {}", summary.imported);
    println!("Added sources: {}", summary.added_sources);
    println!("Duplicates   : {}", summary.duplicates);
    println!("Skipped      : {}", summary.skipped);
    println!("Errors       : {}", summary.errors);
    println!("Elapsed      : {:.2} seconds", summary.elapsed_seconds);
    println!("Rate         : {:.1} SGF files/second", summary.rate());

    if let Some(error_log) = summary.error_log {
        println!("Error log    : {}", error_log.display());
    }

    Ok(())
}
