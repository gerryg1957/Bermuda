#![allow(clippy::too_many_arguments)]

use std::{
    collections::HashSet,
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bermuda::{
    AnalysisOutcome, AnalysisRequest, AnalysisResult, AnalysisVertex, Board, Collection, Colour,
    EngineVersion, EngineWait, GameRecord, KataGoConfiguration, KataGoWorker as CoreKataGoWorker,
    KataGoWorkerEvent, Metadata, Move, Node, PositionOccurrence, PositionState, SetupStone,
    StudyAnnotationKind, StudyDocumentMetadata, StudyMarkupKind, StudyOrigin, StudySourceLocation,
    StudyTree, analysis_position_from_states, build_study_tree, extract_main_variation,
    importer::ImportOutcome, indexer::POSITION_INDEX_VERSION, main_variation_comments,
    parse_collection, position_fingerprint, project::Project, project_manager::ProjectManager,
    replay_positions, write_collection_sgf, write_game_record_sgf,
};
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use directories::ProjectDirs;

const PERSONAL_PROJECT_NAME: &str = "My Games";
const PERSONAL_PROJECT_DIRECTORY: &str = "personal-corpus";
const STUDY_LIBRARY_DIRECTORY: &str = "study-library";

const PLAYED_GAME_SOURCE_NAME: &str = "Bermuda";
const PLAYED_GAME_SOURCE_VERSION: &str = "play-v1";

static PLAYED_GAME_LOCATOR_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static STUDY_DOCUMENT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");

        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, board_size)]
        #[qproperty(QString, stones_json)]
        #[qproperty(i32, move_number)]
        #[qproperty(i32, move_count)]
        #[qproperty(i32, last_move_x)]
        #[qproperty(i32, last_move_y)]
        #[qproperty(QString, black_player)]
        #[qproperty(QString, white_player)]
        #[qproperty(QString, komi)]
        #[qproperty(QString, source_comment)]
        #[qproperty(bool, has_source_comments)]
        #[qproperty(QString, sgf_tree_json)]
        #[qproperty(i32, sgf_tree_current_node)]
        #[qproperty(QString, board_markup_json)]
        #[qproperty(bool, can_continue_study)]
        #[qproperty(bool, can_undo_study_edit)]
        #[qproperty(bool, can_redo_study_edit)]
        #[qproperty(QString, error_message)]
        #[qproperty(bool, whole_game_busy)]
        #[qproperty(bool, whole_game_preparing)]
        #[qproperty(QString, whole_game_notice)]
        #[qproperty(bool, candidate_analysis_busy)]
        #[qproperty(QString, whole_game_status)]
        #[qproperty(QString, whole_game_report)]
        #[qproperty(bool, katago_analysis_in_progress)]
        #[qproperty(bool, katago_analysis_succeeded)]
        #[qproperty(bool, katago_installing)]
        #[qproperty(QString, katago_install_status)]
        #[qproperty(QString, katago_install_paths_json)]
        #[qproperty(QString, katago_analysis_text)]
        #[qproperty(i32, katago_analysis_visits)]
        #[qproperty(QString, katago_engine_json)]
        #[qproperty(QString, katago_engine_status)]
        #[qproperty(QString, katago_candidate_points_json)]
        type BermudaApp = super::BermudaAppRust;

        #[qinvokable]
        #[cxx_name = "projectExists"]
        fn project_exists(self: &BermudaApp, project_path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "projectPathPresent"]
        fn project_path_present(self: &BermudaApp, project_path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "personalProjectPath"]
        fn personal_project_path(self: &BermudaApp) -> QString;

        #[qinvokable]
        #[cxx_name = "studyLibraryPath"]
        fn study_library_path(self: &BermudaApp) -> QString;

        #[qsignal]
        #[cxx_name = "studySyncWarning"]
        fn study_sync_warning(self: Pin<&mut BermudaApp>, message: QString);

        #[qinvokable]
        #[cxx_name = "saveStudyToLibrary"]
        fn save_study_to_library(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "studyLibraryEntriesJson"]
        fn study_library_entries_json(self: Pin<&mut BermudaApp>) -> QString;

        #[qinvokable]
        #[cxx_name = "deleteStudyLibraryDocument"]
        fn delete_study_library_document(self: Pin<&mut BermudaApp>, path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "ensurePersonalProject"]
        fn ensure_personal_project(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "reviewPlayerRanks"]
        fn review_player_ranks(self: &BermudaApp) -> QString;

        #[qinvokable]
        #[cxx_name = "loadGame"]
        fn load_game(self: Pin<&mut BermudaApp>, project_path: &QString, game_id: i64) -> bool;

        #[qinvokable]
        #[cxx_name = "loadSgf"]
        fn load_sgf(self: Pin<&mut BermudaApp>, sgf_path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "loadJosekiStudy"]
        fn load_joseki_study(
            self: Pin<&mut BermudaApp>,
            sgf_path: &QString,
            node_id: &QString,
            current_move_count: i32,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "savePlayedGameSgf"]
        fn save_played_game_sgf(self: Pin<&mut BermudaApp>, sgf_path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "addOpenedGameToMyGames"]
        fn add_opened_game_to_my_games(self: Pin<&mut BermudaApp>) -> bool;
        #[qinvokable]
        #[cxx_name = "openedGameIdentity"]
        fn opened_game_identity(self: &BermudaApp) -> QString;
        #[qinvokable]
        #[cxx_name = "identifyOpenedGame"]
        fn identify_opened_game(self: Pin<&mut BermudaApp>, side: &QString, remember: bool) -> bool;

        #[qinvokable]
        #[cxx_name = "addPlayedGameToMyGames"]
        fn add_played_game_to_my_games(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "restorePlayedGame"]
        fn restore_played_game(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "discardPlayedGame"]
        fn discard_played_game(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "removeGameFromMyGames"]
        fn remove_game_from_my_games(self: Pin<&mut BermudaApp>, game_source_id: i64, removal_key: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "newPosition"]
        fn new_position(self: Pin<&mut BermudaApp>, board_size: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "newGame"]
        fn new_game(
            self: Pin<&mut BermudaApp>,
            board_size: i32,
            black_player: &QString,
            white_player: &QString,
            komi: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "playGamePoint"]
        fn play_game_point(self: Pin<&mut BermudaApp>, x: i32, y: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "playGamePass"]
        fn play_game_pass(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "undoGameMove"]
        fn undo_game_move(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "resignGame"]
        fn resign_game(self: Pin<&mut BermudaApp>) -> QString;

        #[qinvokable]
        #[cxx_name = "finishGame"]
        fn finish_game(self: Pin<&mut BermudaApp>, result: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "snapshotSearchSource"]
        fn snapshot_search_source(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "restoreSearchSource"]
        fn restore_search_source(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "snapshotWorkspace"]
        fn snapshot_workspace(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "swapWorkspace"]
        fn swap_workspace(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "editPositionPoint"]
        fn edit_position_point(self: Pin<&mut BermudaApp>, x: i32, y: i32, tool: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "showPosition"]
        fn show_position(self: Pin<&mut BermudaApp>, move_number: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "stoneMoveNumber"]
        fn stone_move_number(self: Pin<&mut BermudaApp>, move_number: i32, x: i32, y: i32) -> i32;

        #[qinvokable]
        #[cxx_name = "studyBoardMarkupJson"]
        fn study_board_markup_json(self: &BermudaApp, move_number: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "setStudyAnnotation"]
        fn set_study_annotation(
            self: Pin<&mut BermudaApp>,
            move_number: i32,
            x: i32,
            y: i32,
            tool: &QString,
            text: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "beginStudyVariation"]
        fn begin_study_variation(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "returnToStudyStart"]
        fn return_to_study_start(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "undoStudyEdit"]
        fn undo_study_edit(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "redoStudyEdit"]
        fn redo_study_edit(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "selectedStudyComment"]
        fn selected_study_comment(self: &BermudaApp) -> QString;

        #[qinvokable]
        #[cxx_name = "setStudyComment"]
        fn set_study_comment(self: Pin<&mut BermudaApp>, move_number: i32, text: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "deleteStudyFromHere"]
        fn delete_study_from_here(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "insertStudyNode"]
        fn insert_study_node(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "studyMainVariationAvailable"]
        fn study_main_variation_available(
            self: Pin<&mut BermudaApp>,
            selected_structure_node: i32,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "makeStudyMainVariation"]
        fn make_study_main_variation(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "addStudyMove"]
        fn add_study_move(self: Pin<&mut BermudaApp>, x: i32, y: i32, colour: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "studyBranchAvailable"]
        fn study_branch_available(self: Pin<&mut BermudaApp>, move_number: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "addStudyBranch"]
        fn add_study_branch(self: Pin<&mut BermudaApp>, x: i32, y: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "addStudyPass"]
        fn add_study_pass(self: Pin<&mut BermudaApp>, colour: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "addStudyBranchPass"]
        fn add_study_branch_pass(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "showReviewNode"]
        fn show_review_node(self: Pin<&mut BermudaApp>, node_id: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "showStudyStructureNode"]
        fn show_study_structure_node(self: Pin<&mut BermudaApp>, node_id: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "showSgfNode"]
        fn show_sgf_node(self: Pin<&mut BermudaApp>, node_id: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "kataGoHardwareReport"]
        fn katago_hardware_report(self: &BermudaApp) -> QString;

        #[qinvokable]
        #[cxx_name = "kataGoInstallPlan"]
        fn katago_install_plan(self: &BermudaApp, faster: bool) -> QString;

        #[qinvokable]
        #[cxx_name = "installKataGo"]
        fn install_katago(self: Pin<&mut BermudaApp>, faster: bool) -> bool;

        #[qinvokable]
        #[cxx_name = "cancelKataGoInstall"]
        fn cancel_katago_install(self: Pin<&mut BermudaApp>);

        #[qinvokable]
        #[cxx_name = "isKataGoAppImage"]
        fn is_katago_appimage(self: &BermudaApp, path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "prepareKataGoAppImage"]
        fn prepare_katago_appimage(self: Pin<&mut BermudaApp>, path: &QString) -> bool;


        #[qinvokable]
        #[cxx_name = "kataGoEnvironmentJson"]
        fn katago_environment_json(self: &BermudaApp) -> QString;

        #[qinvokable]
        #[cxx_name = "defaultKataGoConfig"]
        fn default_katago_config(self: Pin<&mut BermudaApp>) -> QString;

        #[qinvokable]
        #[cxx_name = "releaseKataGo"]
        fn release_katago(self: Pin<&mut BermudaApp>);

        #[qinvokable]
        #[cxx_name = "analyseWholeGame"]
        fn analyse_whole_game(self: Pin<&mut BermudaApp>, visits: i32, komi: &QString,
            rules: &QString, executable: &QString, model: &QString, config: &QString,
            engine: &QString, remote_name: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "analysePositionForReview"]
        fn analyse_position_for_review(self: Pin<&mut BermudaApp>, visits: i32, komi: &QString,
            rules: &QString, executable: &QString, model: &QString, config: &QString,
            engine: &QString, remote_name: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "savedAnalysisChoices"]
        fn saved_analysis_choices(self: Pin<&mut BermudaApp>) -> QString;

        #[qinvokable]
        #[cxx_name = "setStandardAnalysis"]
        fn set_standard_analysis(self: Pin<&mut BermudaApp>, visits: i32, rules: &QString, komi: f64, reference: &QString, strict: bool);

        #[qinvokable]
        #[cxx_name = "checkSavedAnalysis"]
        fn check_saved_analysis(self: &BermudaApp, request: i32);

        #[qsignal]
        #[cxx_name = "savedAnalysisAvailable"]
        fn saved_analysis_available(self: Pin<&mut BermudaApp>, request: i32, game: bool, position: bool);

        #[qinvokable]
        #[cxx_name = "openLatestSavedAnalysis"]
        fn open_latest_saved_analysis(self: Pin<&mut BermudaApp>, position_only: bool) -> bool;

        #[qinvokable]
        #[cxx_name = "openSavedAnalysisRun"]
        fn open_saved_analysis_run(self: Pin<&mut BermudaApp>, run_id: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "pauseWholeGame"]
        fn pause_whole_game(self: Pin<&mut BermudaApp>);

        #[qinvokable]
        #[cxx_name = "wholeGameMatchesLoaded"]
        fn whole_game_matches_loaded(self: &BermudaApp) -> bool;

        #[qinvokable]
        #[cxx_name = "previewWholeGameCandidate"]
        fn preview_whole_game_candidate(self: Pin<&mut BermudaApp>, turn: i32, candidate: i32, steps: i32, manual: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "saveWholeGameCandidate"]
        fn save_whole_game_candidate(self: Pin<&mut BermudaApp>, turn: i32, candidate: i32, steps: i32, manual: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "deepenWholeGameCandidate"]
        fn deepen_whole_game_candidate(self: Pin<&mut BermudaApp>, turn: i32, candidate: i32, visits: i32,
            executable: &QString, engine: &QString, remote_name: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "analyseReviewMove"]
        fn analyse_review_move(self: Pin<&mut BermudaApp>, turn: i32, x: i32, y: i32, visits: i32,
            executable: &QString, engine: &QString, remote_name: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "analyseCurrentPosition"]
        fn analyse_current_position(
            self: Pin<&mut BermudaApp>,
            visit_budget: i32,
            analysis_komi: &QString,
            saved_executable: &QString,
            saved_model: &QString,
            saved_config: &QString,
            saved_engine: &QString,
            saved_remote_name: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "cancelKataGoAnalysis"]
        fn cancel_katago_analysis(self: Pin<&mut BermudaApp>) -> bool;

        #[qinvokable]
        #[cxx_name = "hypotheticalMoveStones"]
        fn hypothetical_move_stones(
            self: Pin<&mut BermudaApp>,
            move_number: i32,
            x: i32,
            y: i32,
            colour: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "hypotheticalSequenceStones"]
        fn hypothetical_sequence_stones(
            self: Pin<&mut BermudaApp>,
            move_number: i32,
            first_x: i32,
            first_y: i32,
            first_colour: &QString,
            second_x: i32,
            second_y: i32,
            second_colour: &QString,
        ) -> QString;
    }

    impl cxx_qt::Threading for BermudaApp {}
}

#[derive(Debug, Clone)]
struct StudyHistoryEntry {
    collection: Collection,
    metadata: StudyDocumentMetadata,
    restructures_tree: bool,
    selection: Option<StudySourceLocation>,
    move_number: i32,
}

#[derive(Debug, Clone, Default)]
struct StudyEditHistory {
    // Session navigation only. Never restore a consumed start from a snapshot.
    start_path: Option<Vec<usize>>,
    undo: Vec<StudyHistoryEntry>,
    redo: Vec<StudyHistoryEntry>,
}

impl StudyEditHistory {
    const LIMIT: usize = 100;

    fn push_undo(&mut self, entry: StudyHistoryEntry) {
        Self::push_limited(&mut self.undo, entry);
    }

    fn push_redo(&mut self, entry: StudyHistoryEntry) {
        Self::push_limited(&mut self.redo, entry);
    }

    fn record_tree_edit(&mut self, mut entry: StudyHistoryEntry) {
        self.start_path = None;
        entry.restructures_tree = true;
        self.record_edit(entry);
    }

    fn record_edit(&mut self, entry: StudyHistoryEntry) {
        self.push_undo(entry);
        self.redo.clear();
    }

    fn push_limited(stack: &mut Vec<StudyHistoryEntry>, entry: StudyHistoryEntry) {
        if stack.len() >= Self::LIMIT {
            stack.remove(0);
        }

        stack.push(entry);
    }
}

#[derive(Debug, Clone)]
struct StudyDocumentState {
    metadata: StudyDocumentMetadata,
    collection: Option<Collection>,
    library_path: Option<PathBuf>,
    // Disk state belongs to the document, never to undo/redo history.
    revision: Option<bermuda::study_file::Revision>,
    sync_warning: Option<String>,
    history: StudyEditHistory,
}

impl StudyDocumentState {
    fn new(origin: StudyOrigin) -> Self {
        Self {
            metadata: StudyDocumentMetadata::new(origin),
            collection: None,
            library_path: None,
            revision: None,
            sync_warning: None,
            history: StudyEditHistory::default(),
        }
    }
}

#[derive(Debug, Clone)]
struct LoadedDocument {
    description: String,
    original_sgf_path: Option<String>,
    positions: Vec<PositionState>,
    source_comments: Vec<String>,
    study_tree: Option<StudyTree>,
    study: StudyDocumentState,
    editable: bool,
    playable: bool,
    finished: bool,
    result: Option<String>,
    black_player: Option<String>,
    white_player: Option<String>,
    komi: Option<f32>,
    played_source_locator: Option<String>,
}

fn analysis_origin_for_document(document: &LoadedDocument) -> bermuda::game_analysis::AnalysisOrigin {
    use bermuda::game_analysis::{AnalysisOrigin, CatalogueReference};
    let mut origin = AnalysisOrigin::default();
    match &document.study.metadata.origin {
        StudyOrigin::ProjectGame { project_path, game_id } => {
            origin.catalogue = Some(CatalogueReference {
                project_path: project_path.clone(),
                game_id: *game_id,
            });
        }
        StudyOrigin::ExternalSgf { .. } => {}
        StudyOrigin::Detached { .. } => {}
    }
    origin.study_path = document.study.library_path.as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    origin.original_sgf_path = document.original_sgf_path.clone();
    origin
}

#[derive(Debug, Clone)]
struct SearchSourceSnapshot {
    document: LoadedDocument,
    move_number: i32,
}

#[derive(Debug)]
struct WorkspaceSnapshot {
    document: Option<LoadedDocument>,
    move_number: i32,
    search_source_snapshot: Option<SearchSourceSnapshot>,
}

struct KataGoWorker {
    sender: mpsc::Sender<KataGoWorkerCommand>,
}

impl Drop for KataGoWorker {
    fn drop(&mut self) {
        /*
         * Do not block the Qt thread waiting for KataGo. The bridge
         * receives Shutdown asynchronously; its core worker then
         * terminates any active analysis and shuts KataGo down cleanly.
         */
        let _ = self.sender.send(KataGoWorkerCommand::Shutdown);
    }
}

enum KataGoWorkerCommand {
    Analyse(KataGoWorkerRequest),
    Cancel { analysis_id: u64 },
    Shutdown,
}

struct KataGoWorkerRequest {
    analysis_id: u64,
    configuration: KataGoConfiguration,
    request: AnalysisRequest,
    expected_player: Colour,
}

// Dropping a controller also stops its background game review.
struct WholeGameStop(Arc<AtomicBool>);
impl Drop for WholeGameStop {
    fn drop(&mut self) { self.0.store(true, Ordering::Relaxed); }
}

fn whole_game_report(run: &bermuda::game_analysis::GameAnalysis) -> String {
    let length = run.results.last().map(|r| r.turn_number as usize + 1).unwrap_or(0);
    let mut results = serde_json::json!(vec![serde_json::Value::Null; length]);
    for result in &run.results {
        let mut row = serde_json::json!(result);
        row["preferred_index"] = serde_json::json!(result.preferred_index());
        results[result.turn_number as usize] = row;
    }
    for refinement in &run.refinements {
        let Some(original) = run.results.iter().find(|r| r.turn_number == refinement.turn) else { continue };
        let index = original.candidates.iter().position(|c| c.vertex == refinement.candidate.vertex);
        let mut candidate = serde_json::to_value(&refinement.candidate).expect("serialisable candidate");
        // Keep letter assignments stable when focused search increases visits.
        candidate["order"] = serde_json::json!(index.and_then(|i| original.candidates[i].order));
        candidate["ranking_visits"] = serde_json::json!(index.map(|i| original.candidates[i].visits).unwrap_or(0));
        candidate["user_move"] = serde_json::json!(index.is_none());
        candidate["focused"] = serde_json::json!(true);
        candidate["focused_provenance"] = serde_json::json!(refinement.provenance);
        if let Some(index) = index {
            results[refinement.turn as usize]["candidates"][index] = candidate;
        } else {
            results[refinement.turn as usize]["candidates"].as_array_mut().expect("candidate array").push(candidate);
        }
    }
    serde_json::json!({
        "run_id": run.run_id,
        "focus_turn": run.focus_turn, "completed": run.results.len(),
        "title": run.title, "total": run.total(), "complete": run.complete(),
        "rules": run.request.rules, "komi": run.request.komi,
        "visits": run.request.max_visits, "provenance": run.provenance, "identified": run.provenance.reliable(),
        "results": results, "decisions": run.decisions(), "moves": run.request.moves, "board_size": run.request.board_size
    }).to_string()
}

pub struct BermudaAppRust {
    board_size: i32,
    stones_json: QString,
    move_number: i32,
    move_count: i32,
    last_move_x: i32,
    last_move_y: i32,
    black_player: QString,
    white_player: QString,
    komi: QString,
    source_comment: QString,
    has_source_comments: bool,
    sgf_tree_json: QString,
    sgf_tree_current_node: i32,
    board_markup_json: QString,
    can_continue_study: bool,
    can_undo_study_edit: bool,
    can_redo_study_edit: bool,
    error_message: QString,
    whole_game_busy: bool,
    whole_game_preparing: bool,
    whole_game_notice: QString,
    candidate_analysis_busy: bool,
    whole_game_status: QString,
    whole_game_report: QString,
    whole_game_stop: Option<WholeGameStop>,
    whole_game_position: Option<bermuda::katago::AnalysisPosition>,
    katago_analysis_in_progress: bool,
    katago_analysis_succeeded: bool,
    katago_installing: bool,
    katago_install_status: QString,
    katago_install_paths_json: QString,
    katago_install_cancel: Option<Arc<AtomicBool>>,
    katago_analysis_text: QString,
    katago_analysis_visits: i32,
    katago_engine_json: QString,
    katago_engine_status: QString,
    katago_candidate_points_json: QString,

    loaded_document: Option<LoadedDocument>,
    played_game_document: Option<LoadedDocument>,
    search_source_snapshot: Option<SearchSourceSnapshot>,
    workspace_snapshot: Option<WorkspaceSnapshot>,

    katago_analysis_id: u64,
    katago_worker: Option<KataGoWorker>,
}

impl Default for BermudaAppRust {
    fn default() -> Self {
        Self {
            board_size: 19,
            stones_json: QString::from("[]"),
            move_number: 0,
            move_count: 0,
            last_move_x: -1,
            last_move_y: -1,
            black_player: QString::default(),
            white_player: QString::default(),
            komi: QString::default(),
            source_comment: QString::default(),
            has_source_comments: false,
            sgf_tree_json: QString::from("[]"),
            sgf_tree_current_node: -1,
            board_markup_json: QString::from("[]"),
            can_continue_study: false,
            can_undo_study_edit: false,
            can_redo_study_edit: false,
            error_message: QString::default(),
            whole_game_busy: false,
            whole_game_preparing: false,
            whole_game_notice: QString::default(),
            candidate_analysis_busy: false,
            whole_game_status: QString::default(),
            whole_game_report: QString::from("{}"),
            whole_game_stop: None,
            whole_game_position: None,
            katago_analysis_in_progress: false,
            katago_analysis_succeeded: false,
            katago_installing: false,
            katago_install_status: QString::default(),
            katago_install_paths_json: QString::default(),
            katago_install_cancel: None,
            katago_analysis_text: QString::default(),
            katago_analysis_visits: 0,
            katago_engine_json: QString::default(),
            katago_engine_status: QString::default(),
            katago_candidate_points_json: QString::from("[]"),

            loaded_document: None,
            played_game_document: None,
            search_source_snapshot: None,
            workspace_snapshot: None,

            katago_analysis_id: 0,
            katago_worker: None,
        }
    }
}

struct KataGoLatestRequest {
    analysis_id: u64,
    request_id: String,
    expected_player: Colour,
    board_size: u8,
}

struct KataGoPresentation {
    text: String,
    visits: i32,
    candidate_points_json: String,
    /// What the engine reported for `query_version`, as JSON; empty if nothing.
    engine_json: String,
}

fn queue_katago_completion(
    qt_thread: &cxx_qt::CxxQtThread<ffi::BermudaApp>,
    analysis_id: u64,
    completion: Result<KataGoPresentation, String>,
) {
    qt_thread
        .queue(move |mut app| {
            /*
             * A superseded analysis may still produce a termination event.
             * Never allow that obsolete completion to overwrite state
             * belonging to the newest request.
             */
            if app.rust().katago_analysis_id != analysis_id {
                return;
            }

            app.as_mut().set_katago_analysis_in_progress(false);
            app.as_mut().set_katago_engine_status(QString::default());

            match completion {
                Ok(presentation) => {
                    app.as_mut().set_katago_analysis_visits(presentation.visits);
                    app.as_mut()
                        .set_katago_engine_json(QString::from(presentation.engine_json));
                    app.as_mut()
                        .set_katago_analysis_text(QString::from(presentation.text));

                    app.as_mut().set_katago_candidate_points_json(QString::from(
                        presentation.candidate_points_json,
                    ));
                    app.as_mut().set_katago_analysis_succeeded(true);
                }

                Err(error) => {
                    app.as_mut()
                        .set_katago_candidate_points_json(QString::from("[]"));

                    app.as_mut().set_error_message(QString::from(error.clone()));

                    app.as_mut().set_katago_analysis_text(QString::from(format!(
                        "Analysis failed: {error}"
                    )));
                }
            }
        })
        .ok();
}

fn start_katago_worker(qt_thread: cxx_qt::CxxQtThread<ffi::BermudaApp>) -> KataGoWorker {
    let (sender, receiver) = mpsc::channel();

    /*
     * This lightweight Qt bridge remains responsive to new commands while
     * CoreKataGoWorker owns the long-lived KataGo process on its own thread.
     *
     * That separation is what allows a newer GUI request to call
     * submit_latest(), terminate obsolete analysis, and replace pending work
     * without blocking either the Qt thread or this command receiver.
     */
    std::thread::spawn(move || {
        let mut core_worker: Option<(KataGoConfiguration, CoreKataGoWorker)> = None;
        let mut latest: Option<KataGoLatestRequest> = None;
        // What the current engine process reported for `query_version`.
        let mut engine_version: Option<EngineVersion> = None;
        // What the engine is doing while the newest request waits for it.
        let mut wait = EngineWait::new();

        loop {
            match receiver.recv_timeout(Duration::from_millis(10)) {
                Ok(KataGoWorkerCommand::Shutdown) => break,

                Ok(KataGoWorkerCommand::Cancel { analysis_id }) => {
                    /*
                     * The GUI has already invalidated the old analysis
                     * generation. Its eventual Terminated event must not
                     * become a visible failure.
                     */
                    latest = None;

                    let cancel_result = core_worker.as_ref().map(|(_, worker)| worker.cancel_all());

                    if let Some(Err(error)) = cancel_result {
                        core_worker.take();

                        queue_katago_completion(
                            &qt_thread,
                            analysis_id,
                            Err(format!("cancelling KataGo analysis: {error}")),
                        );
                    }
                }

                Ok(KataGoWorkerCommand::Analyse(work)) => {
                    let KataGoWorkerRequest {
                        analysis_id,
                        configuration,
                        request,
                        expected_player,
                    } = work;

                    let request_id = request.id.clone();
                    let board_size = request.board_size;

                    let configuration_changed = core_worker
                        .as_ref()
                        .is_none_or(|(current, _)| current != &configuration);

                    if configuration_changed {
                        if let Some((_, old_worker)) = core_worker.take() {
                            let _ = old_worker.shutdown();
                        }

                        engine_version = None;
                        wait = EngineWait::new();

                        match CoreKataGoWorker::start(&configuration) {
                            Ok(worker) => {
                                core_worker = Some((configuration.clone(), worker));
                            }

                            Err(error) => {
                                latest = None;

                                queue_katago_completion(
                                    &qt_thread,
                                    analysis_id,
                                    Err(format!("starting KataGo: {error}")),
                                );

                                continue;
                            }
                        }
                    } else if let Some((_, worker)) = core_worker.as_ref() {
                        // The engine is already running: time this request afresh.
                        wait.answered(worker.latest_message());
                    }

                    latest = Some(KataGoLatestRequest {
                        analysis_id,
                        request_id: request_id.clone(),
                        expected_player,
                        board_size,
                    });

                    let submit_result = core_worker
                        .as_ref()
                        .expect("KataGo core worker was started above")
                        .1
                        .submit_latest(request);

                    if let Err(error) = submit_result {
                        /*
                         * A failed control write means this engine instance
                         * can no longer be trusted. Drop it; the next request
                         * will start a fresh process.
                         */
                        core_worker.take();
                        latest = None;

                        queue_katago_completion(
                            &qt_thread,
                            analysis_id,
                            Err(format!("sending analysis to KataGo worker: {error}")),
                        );
                    }
                }

                Err(mpsc::RecvTimeoutError::Timeout) => {}

                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }

            /*
             * Drain all events currently available from the core worker.
             * Obsolete termination/completion events are harmless because
             * only the newest request is represented by `latest`.
             */
            loop {
                let event = match core_worker.as_ref() {
                    Some((_, worker)) => match worker.try_recv() {
                        Ok(event) => event,
                        Err(mpsc::TryRecvError::Empty) => break,

                        Err(mpsc::TryRecvError::Disconnected) => {
                            let current_analysis_id =
                                latest.as_ref().map(|request| request.analysis_id);

                            core_worker.take();
                            latest = None;

                            if let Some(analysis_id) = current_analysis_id {
                                queue_katago_completion(
                                    &qt_thread,
                                    analysis_id,
                                    Err("KataGo worker stopped unexpectedly".to_owned()),
                                );
                            }

                            break;
                        }
                    },

                    None => break,
                };

                match event {
                    KataGoWorkerEvent::Identified(version) => {
                        engine_version = Some(version);
                    }

                    KataGoWorkerEvent::Analysis {
                        request_id,
                        outcome,
                    } => {
                        let Some(current) = latest.as_ref() else {
                            continue;
                        };

                        if current.request_id != request_id {
                            // Completion or termination of superseded work.
                            continue;
                        }

                        let analysis_id = current.analysis_id;
                        let expected_player = current.expected_player;
                        let board_size = current.board_size;

                        latest = None;

                        if let Some((_, worker)) = core_worker.as_ref() {
                            wait.answered(worker.latest_message());
                        }

                        let completion = match outcome {
                            AnalysisOutcome::Complete(analysis) => {
                                if analysis.current_player != expected_player {
                                    /*
                                     * Preserve the previous safety rule:
                                     * a side-to-move mismatch means this
                                     * engine instance should not be reused.
                                     */
                                    core_worker.take();

                                    Err(format!(
                                        "KataGo reports {} to move, but Bermuda reports {} to move; \
                                         this position is not safe to analyse yet",
                                        colour_name(analysis.current_player),
                                        colour_name(expected_player),
                                    ))
                                } else {
                                    let candidate_points_json =
                                        format_katago_candidate_points(&analysis);

                                    let engine_json = engine_version
                                        .as_ref()
                                        .and_then(|version| serde_json::to_string(version).ok())
                                        .unwrap_or_default();

                                    format_katago_analysis(&analysis, board_size).map(|text| {
                                        KataGoPresentation {
                                            text,
                                            visits: analysis.visits.min(i32::MAX as u64) as i32,
                                            candidate_points_json,
                                            engine_json,
                                        }
                                    })
                                }
                            }

                            AnalysisOutcome::Terminated => {
                                Err("KataGo analysis was terminated".to_owned())
                            }
                        };

                        queue_katago_completion(&qt_thread, analysis_id, completion);
                    }

                    KataGoWorkerEvent::Error {
                        request_id,
                        message,
                    } => {
                        /*
                         * A process/protocol error invalidates this engine.
                         * The newest GUI request, if any, must be told that
                         * its analysis cannot complete.
                         */
                        let current_analysis_id =
                            latest.as_ref().map(|request| request.analysis_id);

                        core_worker.take();
                        latest = None;

                        if let Some(analysis_id) = current_analysis_id {
                            queue_katago_completion(
                                &qt_thread,
                                analysis_id,
                                Err(format!(
                                    "analysing the displayed position \
                                     (request {request_id:?}): {message}"
                                )),
                            );
                        }
                    }
                }
            }

            if let (Some(current), Some((_, worker))) = (latest.as_ref(), core_worker.as_ref())
                && let Some(status) = wait.status(worker.latest_message())
            {
                let analysis_id = current.analysis_id;
                qt_thread
                    .queue(move |mut app| {
                        if app.rust().katago_analysis_id == analysis_id {
                            app.as_mut().set_katago_engine_status(QString::from(status));
                        }
                    })
                    .ok();
            }
        }

        if let Some((_, worker)) = core_worker.take() {
            let _ = worker.shutdown();
        }
    });

    KataGoWorker { sender }
}

fn format_katago_analysis(analysis: &AnalysisResult, board_size: u8) -> Result<String, String> {
    let Some(candidate) = analysis.preferred_candidate() else {
        return Ok(format!("No confirmed suggestion     Black ({:.1} pts, {:.0}% win)     {} root visits",
            analysis.score_lead, analysis.win_rate * 100.0, analysis.visits));
    };

    let candidate_name = analysis_vertex_name(&candidate.vertex, board_size)?;

    Ok(format!(
        "Suggested: {candidate_name}     Black ({:.1} pts, {:.0}% win)     {} root visits",
        candidate.score_lead,
        candidate.win_rate * 100.0,
        analysis.visits,
    ))
}

fn format_katago_candidate_points(analysis: &AnalysisResult) -> String {
    const MAX_CANDIDATES: usize = 5;

    let mut candidates = analysis
        .candidates
        .iter()
        .filter_map(|candidate| {
            let AnalysisVertex::Point(point) = candidate.vertex else {
                return None;
            };

            Some((point, candidate.visits))
        })
        .collect::<Vec<_>>();

    candidates.sort_by(|left, right| right.1.cmp(&left.1));

    let mut json = String::from("[");
    let mut first = true;

    for (point, visits) in candidates.into_iter().take(MAX_CANDIDATES) {
        if !first {
            json.push(',');
        }

        first = false;

        /*
         * Bermuda analysis coordinates have their origin at the lower
         * edge. QML converts y to the goban's top-down coordinates.
         */
        let _ = write!(
            json,
            r#"{{"x":{},"y":{},"visits":{}}}"#,
            point.x, point.y, visits,
        );
    }

    json.push(']');
    json
}

fn cancel_katago_analysis_impl(mut app: Pin<&mut ffi::BermudaApp>, report_cancelled: bool) -> bool {
    app.as_mut().set_error_message(QString::default());
    app.as_mut()
        .set_katago_candidate_points_json(QString::from("[]"));

    app.as_mut().set_katago_analysis_succeeded(false);
    if !report_cancelled {
        app.as_mut().set_katago_analysis_text(QString::default());
    }

    if !app.as_ref().rust().katago_analysis_in_progress {
        return true;
    }

    /*
     * Invalidate this generation immediately. Any result already queued
     * for the old request will therefore be ignored by the Qt callback.
     */
    let analysis_id = {
        let mut rust = app.as_mut().rust_mut();

        rust.katago_analysis_id = rust.katago_analysis_id.wrapping_add(1);
        rust.katago_analysis_id
    };

    let send_result = match app.as_ref().rust().katago_worker.as_ref() {
        Some(worker) => worker
            .sender
            .send(KataGoWorkerCommand::Cancel { analysis_id }),

        None => {
            app.as_mut().set_katago_analysis_in_progress(false);

            if report_cancelled {
                app.as_mut()
                    .set_katago_analysis_text(QString::from("Analysis cancelled"));
            } else {
                app.as_mut().set_katago_analysis_text(QString::default());
            }

            return true;
        }
    };

    match send_result {
        Ok(()) => {
            app.as_mut().set_katago_analysis_in_progress(false);

            if report_cancelled {
                app.as_mut()
                    .set_katago_analysis_text(QString::from("Analysis cancelled"));
            } else {
                app.as_mut().set_katago_analysis_text(QString::default());
            }

            true
        }

        Err(error) => {
            app.as_mut().rust_mut().katago_worker = None;
            app.as_mut().set_katago_analysis_in_progress(false);

            let message = format!("cancelling KataGo analysis: {error}");

            app.as_mut()
                .set_error_message(QString::from(message.clone()));

            app.as_mut()
                .set_katago_analysis_text(QString::from(format!("Analysis failed: {message}")));

            false
        }
    }
}

impl ffi::BermudaApp {
    fn project_exists(&self, project_path: &QString) -> bool {
        let path = project_path.to_string();

        !path.trim().is_empty() && ProjectManager::new().open(Path::new(&path)).is_ok()
    }

    fn project_path_present(&self, project_path: &QString) -> bool {
        // An inaccessible or broken managed folder is not a first run.
        let path = project_path.to_string();
        !path.is_empty()
            && !matches!(std::fs::symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
    }

    fn personal_project_path(&self) -> QString {
        match personal_project_root() {
            Ok(path) => QString::from(path.to_string_lossy().as_ref()),
            Err(_) => QString::default(),
        }
    }

    fn study_library_path(&self) -> QString {
        match study_library_root() {
            Ok(path) => QString::from(path.to_string_lossy().as_ref()),
            Err(_) => QString::default(),
        }
    }

    fn report_study_sync_warning(mut self: Pin<&mut Self>) {
        let warning = self.as_mut().rust_mut().loaded_document.as_mut()
            .and_then(|document| document.study.sync_warning.take());
        if let Some(message) = warning {
            self.as_mut().study_sync_warning(QString::from(message));
        }
    }

    fn save_study_to_library(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());
        let result = (|| -> Result<LoadedDocument, String> {
            if self.rust().whole_game_busy || self.rust().katago_analysis_in_progress {
                return Err("Pause analysis before saving the study".into());
            }
            let document = self.rust().loaded_document.as_ref().ok_or("No game or position is open")?;
            saved_study_copy(document)
        })();
        match result {
            Ok(document) => {
                self.as_mut().rust_mut().loaded_document = Some(document);
                self.as_mut().report_study_sync_warning();
                true
            }
            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn study_library_entries_json(mut self: Pin<&mut Self>) -> QString {
        match study_library_catalogue_json() {
            Ok(json) => {
                self.as_mut().set_error_message(QString::default());
                QString::from(json)
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                QString::from("[]")
            }
        }
    }

    fn delete_study_library_document(mut self: Pin<&mut Self>, path: &QString) -> bool {
        let path = PathBuf::from(path.to_string());

        let result = {
            let mut rust = self.as_mut().rust_mut();
            delete_study_library_document_path(&mut rust, &path)
        };

        match result {
            Ok(()) => {
                self.as_mut().set_error_message(QString::default());
                true
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn ensure_personal_project(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        match open_or_create_personal_project() {
            Ok(_) => true,
            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn review_player_ranks(&self) -> QString {
        let ranks = (|| -> Option<(Option<String>, Option<String>, Option<String>)> {
            let document = self.rust().loaded_document.as_ref()?;
            if let Some(collection) = &document.study.collection {
                let record = extract_main_variation(collection).ok()?;
                return Some((record.metadata.black_rank, record.metadata.white_rank, record.metadata.date));
            }
            if let StudyOrigin::ProjectGame { project_path, game_id } = &document.study.metadata.origin {
                let project = ProjectManager::new().open(Path::new(project_path)).ok()?;
                let game = project.catalogue().ok()?.get(*game_id).ok()?;
                return Some((game.black_rank, game.white_rank, game.game_date));
            }
            None
        })();
        let (black, white, date) = ranks.unwrap_or_default();
        QString::from(serde_json::json!({"black":black, "white":white, "date":date}).to_string())
    }

    fn load_game(mut self: Pin<&mut Self>, project_path: &QString, game_id: i64) -> bool {
        let path = project_path.to_string();

        let played_document = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            rust.loaded_document
                .as_ref()
                .filter(|document| document.playable)
                .cloned()
        };

        if let Some(document) = played_document {
            self.as_mut().rust_mut().played_game_document = Some(document);
        }

        let document = match load_game_document(&path, game_id) {
            Ok(document) => document,

            Err(error) => {
                self.as_mut().rust_mut().loaded_document = None;

                self.as_mut().reset_position_display();
                self.as_mut().set_error_message(QString::from(error));

                return false;
            }
        };

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));
        self.as_mut().rust_mut().loaded_document = Some(document);

        self.as_mut().show_cached_position(0)
    }

    fn load_sgf(mut self: Pin<&mut Self>, sgf_path: &QString) -> bool {
        let path = sgf_path.to_string();

        let played_document = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            rust.loaded_document
                .as_ref()
                .filter(|document| document.playable)
                .cloned()
        };

        if let Some(document) = played_document {
            self.as_mut().rust_mut().played_game_document = Some(document);
        }

        let document = match load_sgf_document(&path) {
            Ok(document) => document,

            Err(error) => {
                self.as_mut().rust_mut().loaded_document = None;

                self.as_mut().reset_position_display();
                self.as_mut().set_error_message(QString::from(error));

                return false;
            }
        };

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));
        self.as_mut().rust_mut().loaded_document = Some(document);

        self.as_mut().show_cached_position(0)
    }

    fn load_joseki_study(
        mut self: Pin<&mut Self>,
        sgf_path: &QString,
        node_id: &QString,
        current_move_count: i32,
    ) -> bool {
        let path = sgf_path.to_string();
        let node_id = node_id.to_string();

        let played_document = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            rust.loaded_document
                .as_ref()
                .filter(|document| document.playable)
                .cloned()
        };

        if let Some(document) = played_document {
            self.as_mut().rust_mut().played_game_document = Some(document);
        }

        let document = match load_joseki_study_document(&path, &node_id) {
            Ok(document) => document,

            Err(error) => {
                self.as_mut().rust_mut().loaded_document = None;
                self.as_mut().reset_position_display();
                self.as_mut().set_error_message(QString::from(error));
                return false;
            }
        };

        let requested_move = match usize::try_from(current_move_count) {
            Ok(move_number) if move_number < document.positions.len() => current_move_count,

            _ => {
                self.as_mut().rust_mut().loaded_document = None;
                self.as_mut().reset_position_display();
                self.as_mut().set_error_message(QString::from(format!(
                    "OGS joseki position {node_id} has no move {current_move_count}"
                )));
                return false;
            }
        };

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));

        self.as_mut().rust_mut().loaded_document = Some(document);

        self.as_mut().show_cached_position(requested_move)
    }

    fn save_played_game_sgf(mut self: Pin<&mut Self>, sgf_path: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());

        let sgf_path = sgf_path.to_string();

        let result = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            match rust.loaded_document.as_ref() {
                Some(document) => save_played_document_sgf(document, &sgf_path),

                None => Err("no game is being played".to_owned()),
            }
        };

        match result {
            Ok(()) => true,

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));

                false
            }
        }
    }

    fn add_opened_game_to_my_games(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().identify_opened_game(&QString::default(), false)
    }

    fn opened_game_identity(&self) -> QString {
        let result = (|| -> Result<String, String> {
            let document = self.rust().loaded_document.as_ref().ok_or("Open an SGF game first")?;
            let record = opened_game_record(document)?;
            let project = open_or_create_personal_project()?;
            let state = bermuda::study_identity::inspect(&project, &record).map_err(|e| e.to_string())?;
            serde_json::to_string(&state).map_err(|e| e.to_string())
        })();
        QString::from(match result {
            Ok(json) => json,
            Err(error) => serde_json::json!({"error": error}).to_string(),
        })
    }

    fn identify_opened_game(mut self: Pin<&mut Self>, side: &QString, remember: bool) -> bool {
        self.as_mut().set_error_message(QString::default());
        let result = (|| {
            let document = self.rust().loaded_document.as_ref()
                .ok_or_else(|| "Open an SGF game first".to_owned())?;
            let record = opened_game_record(document)?;
            let project = open_or_create_personal_project()?;
            let side = match side.to_string().as_str() {
                "" => None,
                "black" => Some(bermuda::player_directory::PlayerSide::Black),
                "white" => Some(bermuda::player_directory::PlayerSide::White),
                _ => return Err("Choose Black or White".to_owned()),
            };
            bermuda::study_identity::add(&project, &record, side, remember).map_err(|e| format!("{e:#}"))
        })();
        match result {
            Ok(_) => true,
            Err(error) => { self.as_mut().set_error_message(QString::from(error)); false }
        }
    }

    fn add_played_game_to_my_games(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let result = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            match rust.loaded_document.as_ref() {
                Some(document) => add_played_document_to_my_games(document),

                None => Err("no game is being played".to_owned()),
            }
        };

        match result {
            Ok(_) => true,

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));

                false
            }
        }
    }

    fn restore_played_game(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        /*
         * If the playable document is still current, use it directly.
         * Otherwise restore the copy retained before another document
         * replaced the board view.
         */
        let document = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            rust.loaded_document
                .as_ref()
                .filter(|document| document.playable)
                .cloned()
                .or_else(|| rust.played_game_document.clone())
        };

        let document = match document {
            Some(document) => document,

            None => {
                self.as_mut()
                    .set_error_message(QString::from("no played game is available"));
                return false;
            }
        };

        let final_move =
            i32::try_from(document.positions.len().saturating_sub(1)).unwrap_or(i32::MAX);

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));

        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));

        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));

        self.as_mut().rust_mut().played_game_document = Some(document.clone());

        self.as_mut().rust_mut().loaded_document = Some(document);

        self.as_mut().show_cached_position(final_move)
    }

    fn discard_played_game(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        /*
         * Forget the retained Play Game session. If the same game is still
         * being viewed for study, keep that position viewable but no longer
         * treat it as a playable session.
         */
        {
            let mut rust = self.as_mut().rust_mut();

            rust.played_game_document = None;

            if let Some(document) = rust.loaded_document.as_mut() {
                if document.playable {
                    document.playable = false;
                }
            }

            if let Some(snapshot) = rust.search_source_snapshot.as_mut() {
                if snapshot.document.playable {
                    snapshot.document.playable = false;
                }
            }

            if let Some(snapshot) = rust.workspace_snapshot.as_mut() {
                if let Some(document) = snapshot.document.as_mut() {
                    if document.playable {
                        document.playable = false;
                    }
                }

                if let Some(search_source) = snapshot.search_source_snapshot.as_mut() {
                    if search_source.document.playable {
                        search_source.document.playable = false;
                    }
                }
            }
        }

        true
    }

    fn remove_game_from_my_games(mut self: Pin<&mut Self>, game_source_id: i64, removal_key: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());

        use bermuda::game_store::RemovalOutcome;
        let result = (|| -> Result<RemovalOutcome, String> {
            let root = personal_project_root()?;

            let project = ProjectManager::new()
                .open(&root)
                .map_err(|error| format!("opening My Games at {}: {error}", root.display()))?;

            project.game_store().and_then(|mut store| store.remove_personal_entry(game_source_id, removal_key.to_string()))
                .map_err(|error| format!("Removing game from My Games: {error:#}"))
        })();

        match result {
            Ok(outcome) => {
                self.as_mut().rust_mut().loaded_document = None;
                self.as_mut().reset_position_display();
                if let RemovalOutcome::CleanupPending(error) = outcome {
                    self.as_mut().set_error_message(QString::from(format!(
                        "The entry was removed. Cleanup will retry when My Games reloads. {error:#}"
                    )));
                }
                true
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn new_position(mut self: Pin<&mut Self>, board_size: i32) -> bool {
        let played_document = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            rust.loaded_document
                .as_ref()
                .filter(|document| document.playable)
                .cloned()
        };

        if let Some(document) = played_document {
            self.as_mut().rust_mut().played_game_document = Some(document);
        }

        let document = match new_position_document(board_size) {
            Ok(document) => document,

            Err(error) => {
                self.as_mut().rust_mut().loaded_document = None;

                self.as_mut().reset_position_display();
                self.as_mut().set_error_message(QString::from(error));

                return false;
            }
        };

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));
        self.as_mut().rust_mut().loaded_document = Some(document);

        self.as_mut().show_cached_position(0)
    }

    fn new_game(
        mut self: Pin<&mut Self>,
        board_size: i32,
        black_player: &QString,
        white_player: &QString,
        komi: &QString,
    ) -> bool {
        self.as_mut().set_error_message(QString::default());

        let black_player = optional_player_name(&black_player.to_string());
        let white_player = optional_player_name(&white_player.to_string());

        let komi_text = komi.to_string();
        let komi_value = match komi_text.trim().parse::<f32>() {
            Ok(value) if value.is_finite() => value,

            _ => {
                self.as_mut()
                    .set_error_message(QString::from("komi must be a number, for example 6.5"));
                return false;
            }
        };

        let document = match new_game_document(board_size, black_player, white_player, komi_value) {
            Ok(document) => document,

            Err(error) => {
                self.as_mut().rust_mut().loaded_document = None;
                self.as_mut().reset_position_display();
                self.as_mut().set_error_message(QString::from(error));
                return false;
            }
        };

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));

        self.as_mut().rust_mut().played_game_document = None;
        self.as_mut().rust_mut().loaded_document = Some(document);

        self.as_mut().show_cached_position(0)
    }

    fn play_game_point(mut self: Pin<&mut Self>, x: i32, y: i32) -> bool {
        self.as_mut().set_error_message(QString::default());

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => play_document_point(document, x, y),
                None => Err("no game is being played".to_owned()),
            }
        };

        match result {
            Ok(move_number) => self.as_mut().show_cached_position(move_number),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn play_game_pass(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => play_document_pass(document),
                None => Err("no game is being played".to_owned()),
            }
        };

        match result {
            Ok(move_number) => self.as_mut().show_cached_position(move_number),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn undo_game_move(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => undo_document_move(document),
                None => Err("no game is being played".to_owned()),
            }
        };

        match result {
            Ok(move_number) => self.as_mut().show_cached_position(move_number),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn resign_game(mut self: Pin<&mut Self>) -> QString {
        self.as_mut().set_error_message(QString::default());

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => resign_document_game(document),
                None => Err("no game is being played".to_owned()),
            }
        };

        match result {
            Ok(result) => QString::from(result),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                QString::default()
            }
        }
    }

    fn finish_game(mut self: Pin<&mut Self>, result: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());

        let result_text = result.to_string();

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => finish_document_game(document, &result_text),

                None => Err("no game is being played".to_owned()),
            }
        };

        match result {
            Ok(()) => true,

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn snapshot_workspace(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let snapshot = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            WorkspaceSnapshot {
                document: rust.loaded_document.clone(),
                move_number: rust.move_number,
                search_source_snapshot: rust.search_source_snapshot.clone(),
            }
        };

        self.as_mut().rust_mut().workspace_snapshot = Some(snapshot);
        true
    }

    fn swap_workspace(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let parked = self.as_mut().rust_mut().workspace_snapshot.take();

        let Some(parked) = parked else {
            self.as_mut()
                .set_error_message(QString::from("no other workspace is available"));
            return false;
        };

        let active = {
            let mut rust = self.as_mut().rust_mut();
            let document = rust.loaded_document.take();

            if let Some(played) = document
                .as_ref()
                .filter(|document| document.playable)
                .cloned()
            {
                rust.played_game_document = Some(played);
            }

            let search_source_snapshot = rust.search_source_snapshot.take();

            WorkspaceSnapshot {
                document,
                move_number: rust.move_number,
                search_source_snapshot,
            }
        };

        self.as_mut().rust_mut().workspace_snapshot = Some(active);

        let WorkspaceSnapshot {
            document,
            move_number,
            search_source_snapshot,
        } = parked;

        self.as_mut().rust_mut().search_source_snapshot = search_source_snapshot;

        let Some(document) = document else {
            self.as_mut().rust_mut().loaded_document = None;
            self.as_mut().reset_position_display();
            return true;
        };

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));

        self.as_mut().rust_mut().loaded_document = Some(document);
        self.as_mut().show_cached_position(move_number)
    }

    fn snapshot_search_source(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let snapshot = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            rust.loaded_document
                .as_ref()
                .cloned()
                .map(|document| SearchSourceSnapshot {
                    document,
                    move_number: rust.move_number,
                })
        };

        match snapshot {
            Some(snapshot) => {
                self.as_mut().rust_mut().search_source_snapshot = Some(snapshot);
                true
            }
            None => {
                self.as_mut()
                    .set_error_message(QString::from("no position is loaded"));
                false
            }
        }
    }

    fn restore_search_source(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let snapshot = self.as_mut().rust_mut().search_source_snapshot.take();

        let Some(snapshot) = snapshot else {
            self.as_mut()
                .set_error_message(QString::from("no search source is available"));
            return false;
        };

        let SearchSourceSnapshot {
            document,
            move_number,
        } = snapshot;

        self.as_mut().set_black_player(QString::from(
            document.black_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_white_player(QString::from(
            document.white_player.clone().unwrap_or_default(),
        ));
        self.as_mut().set_komi(QString::from(
            document
                .komi
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ));

        self.as_mut().rust_mut().loaded_document = Some(document);

        self.as_mut().show_cached_position(move_number)
    }

    fn edit_position_point(mut self: Pin<&mut Self>, x: i32, y: i32, tool: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());

        let tool = tool.to_string();

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => edit_document_position(document, x, y, &tool),

                None => Err("no position is loaded".to_owned()),
            }
        };

        match result {
            Ok(()) => self.as_mut().show_cached_position(0),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn show_position(mut self: Pin<&mut Self>, move_number: i32) -> bool {
        let position_changed = self.as_ref().rust().move_number != move_number;

        if position_changed && self.as_ref().rust().katago_analysis_in_progress {
            /*
             * Analysis belongs to the position on which it was requested.
             * Navigation remains immediate: cancel obsolete work silently
             * and do not start analysis for the newly displayed position.
             */
            let _ = cancel_katago_analysis_impl(self.as_mut(), false);
        }

        self.as_mut().show_cached_position(move_number)
    }

    fn stone_move_number(self: Pin<&mut Self>, move_number: i32, x: i32, y: i32) -> i32 {
        let Ok(position_index) = usize::try_from(move_number) else {
            return -1;
        };

        let Ok(qml_x) = u8::try_from(x) else {
            return -1;
        };

        let Ok(qml_y) = u8::try_from(y) else {
            return -1;
        };

        let self_ref = self.as_ref();
        let rust = self_ref.rust();

        let Some(document) = rust.loaded_document.as_ref() else {
            return -1;
        };

        let Some(current_position) = document.positions.get(position_index) else {
            return -1;
        };

        let board_size = current_position.board.size();

        if qml_x >= board_size || qml_y >= board_size {
            return -1;
        }

        let Ok(core_y) = qml_y_to_core(board_size, qml_y) else {
            return -1;
        };

        let point = u16::from(core_y) * u16::from(board_size) + u16::from(qml_x);

        let Some(current_colour) = current_position.board.colour_at(point) else {
            return -1;
        };

        for position in document.positions[..=position_index].iter().rev() {
            let Some(mv) = position.last_move else {
                continue;
            };

            if mv.point == Some(point) && mv.colour == current_colour {
                return i32::try_from(position.occurrence.move_number).unwrap_or(-1);
            }
        }

        -1
    }

    fn study_board_markup_json(&self, move_number: i32) -> QString {
        let json = self
            .rust()
            .loaded_document
            .as_ref()
            .map(|document| render_study_board_markup_json(document, move_number))
            .unwrap_or_else(|| "[]".to_owned());

        QString::from(json)
    }

    fn set_study_annotation(
        mut self: Pin<&mut Self>,
        move_number: i32,
        x: i32,
        y: i32,
        tool: &QString,
        text: &QString,
    ) -> bool {
        self.as_mut().set_error_message(QString::default());

        let tool = tool.to_string();
        let text = text.to_string();

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => {
                    update_study_annotation(document, move_number, x, y, &tool, &text)
                }
                None => Err("no Study document is loaded".to_owned()),
            }
        };

        match result {
            Ok(()) => {
                self.as_mut().report_study_sync_warning();
                let (can_undo, can_redo) = self
                    .as_ref()
                    .rust()
                    .loaded_document
                    .as_ref()
                    .map(|document| {
                        (
                            !document.study.history.undo.is_empty(),
                            !document.study.history.redo.is_empty(),
                        )
                    })
                    .unwrap_or((false, false));

                self.as_mut().set_can_undo_study_edit(can_undo);
                self.as_mut().set_can_redo_study_edit(can_redo);

                true
            }
            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn begin_study_variation(mut self: Pin<&mut Self>) -> bool {
        // The Review save already captured the decision. Any intervening
        // position change cancels the one-shot offer to extend that line.
        if self.rust().can_continue_study {
            self.as_mut().set_can_continue_study(false);
            return true;
        }
        let turn = self.rust().move_number;
        let selected = self.rust().sgf_tree_current_node;
        let mut rust = self.as_mut().rust_mut();
        let Some(document) = rust.loaded_document.as_mut() else { return false };
        let result = selected_study_source(document, turn, selected)
            .and_then(|source| remember_study_start(document, &source));
        drop(rust);
        if let Err(error) = result {
            self.as_mut().set_error_message(QString::from(error));
            return false;
        }
        true
    }

    fn return_to_study_start(mut self: Pin<&mut Self>) -> bool {
        let Some(node) = self.rust().loaded_document.as_ref().and_then(study_start_node) else {
            return false;
        };
        if !self.as_mut().show_study_structure_node(node) {
            return false;
        }
        if let Some(document) = self.as_mut().rust_mut().loaded_document.as_mut() {
            document.study.history.start_path = None;
        }
        true
    }

    fn undo_study_edit(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let move_number = self.as_ref().rust().move_number;
        let structural_node = self.as_ref().rust().sgf_tree_current_node;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => step_study_history(document, move_number, structural_node, true),
                None => Err("no SGF is loaded".to_owned()),
            }
        };

        match result {
            Ok((display_move, structure_node)) => {
                let shown = self.as_mut().show_cached_position(display_move);

                if shown {
                    self.as_mut().set_sgf_tree_current_node(structure_node);
                }

                shown
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn redo_study_edit(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let move_number = self.as_ref().rust().move_number;
        let structural_node = self.as_ref().rust().sgf_tree_current_node;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => step_study_history(document, move_number, structural_node, false),
                None => Err("no SGF is loaded".to_owned()),
            }
        };

        match result {
            Ok((display_move, structure_node)) => {
                let shown = self.as_mut().show_cached_position(display_move);

                if shown {
                    self.as_mut().set_sgf_tree_current_node(structure_node);
                }

                shown
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn selected_study_comment(&self) -> QString {
        let result = (|| -> Option<String> {
            let document = self.rust().loaded_document.as_ref()?;
            let collection = document.study.collection.as_ref()?;
            let structure = bermuda::build_study_structure_tree(collection).ok()?;
            let id = usize::try_from(self.rust().sgf_tree_current_node).ok()?;
            let source = &structure.nodes.get(id)?.source;
            study_comment_at_source(collection, source)
        })();
        result.map(QString::from).unwrap_or_else(|| self.rust().source_comment.clone())
    }

    fn set_study_comment(mut self: Pin<&mut Self>, move_number: i32, text: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());

        let text = text.to_string();
        let selected = self.as_ref().rust().sgf_tree_current_node;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_comment(document, move_number, selected, &text),
                None => Err("no Study document is loaded".to_owned()),
            }
        };

        match result {
            Ok((display_move, node)) => {
                let shown = self.as_mut().show_cached_position(display_move);
                if shown { self.as_mut().set_sgf_tree_current_node(node); }
                shown
            },

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn delete_study_from_here(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let slider_move_number = self.as_ref().rust().move_number;
        let selected_structure_node = self.as_ref().rust().sgf_tree_current_node;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_delete_from_here(
                    document,
                    slider_move_number,
                    selected_structure_node,
                ),
                None => Err("no SGF is loaded".to_owned()),
            }
        };

        match result {
            Ok((display_move, structure_node)) => {
                let shown = self.as_mut().show_cached_position(display_move);

                if shown {
                    self.as_mut().set_sgf_tree_current_node(structure_node);
                }

                shown
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn study_main_variation_available(self: Pin<&mut Self>, selected_structure_node: i32) -> bool {
        let app = self.as_ref();
        let rust = app.rust();

        let Some(document) = rust.loaded_document.as_ref() else {
            return false;
        };

        let selected_id = match usize::try_from(selected_structure_node) {
            Ok(selected_id) => selected_id,
            Err(_) => return false,
        };

        let collection = match study_collection(document) {
            Ok(collection) => collection,
            Err(_) => return false,
        };

        let structure = match bermuda::build_study_structure_tree(&collection) {
            Ok(structure) => structure,
            Err(_) => return false,
        };

        structure
            .nodes
            .get(selected_id)
            .is_some_and(|node| node.source.variation_path.iter().any(|&index| index != 0))
    }

    fn make_study_main_variation(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let slider_move_number = self.as_ref().rust().move_number;
        let selected_structure_node = self.as_ref().rust().sgf_tree_current_node;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_main_variation(
                    document,
                    slider_move_number,
                    selected_structure_node,
                ),
                None => Err("no SGF is loaded".to_owned()),
            }
        };

        match result {
            Ok((display_move, structure_node)) => {
                let shown = self.as_mut().show_cached_position(display_move);

                if shown {
                    self.as_mut().set_sgf_tree_current_node(structure_node);
                }

                shown
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn insert_study_node(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let slider_move_number = self.as_ref().rust().move_number;
        let selected_structure_node = self.as_ref().rust().sgf_tree_current_node;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_node_insertion(
                    document,
                    slider_move_number,
                    selected_structure_node,
                ),
                None => Err("no SGF is loaded".to_owned()),
            }
        };

        match result {
            Ok((display_move, structure_node)) => {
                let shown = self.as_mut().show_cached_position(display_move);

                if shown {
                    self.as_mut().set_sgf_tree_current_node(structure_node);
                }

                shown
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn add_study_move(mut self: Pin<&mut Self>, x: i32, y: i32, colour: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());

        let move_number = self.as_ref().rust().move_number;
        let selected = self.as_ref().rust().sgf_tree_current_node;
        let colour = colour.to_string();

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_move(document, move_number, selected, &colour, Some((x, y))),
                None => Err("no Study document is loaded".to_owned()),
            }
        };

        match result {
            Ok(display_move) => self.as_mut().show_cached_position(display_move),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn study_branch_available(self: Pin<&mut Self>, move_number: i32) -> bool {
        let position_index = match usize::try_from(move_number) {
            Ok(position_index) => position_index,
            Err(_) => return false,
        };

        let app = self.as_ref();
        let rust = app.rust();
        let Some(document) = rust.loaded_document.as_ref() else {
            return false;
        };

        if let Some(tree) = document.study_tree.as_ref() {
            return study_tree_has_continuation(tree, position_index);
        }

        let collection = match study_collection(document) {
            Ok(collection) => collection,
            Err(_) => return false,
        };

        let tree = match build_study_tree(&collection) {
            Ok(tree) => tree,
            Err(_) => return false,
        };

        study_tree_has_continuation(&tree, position_index)
    }

    fn add_study_branch(mut self: Pin<&mut Self>, x: i32, y: i32) -> bool {
        self.as_mut().set_error_message(QString::default());

        let move_number = self.as_ref().rust().move_number;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_branch(document, move_number, Some((x, y))),
                None => Err("no Study document is loaded".to_owned()),
            }
        };

        match result {
            Ok(display_move) => self.as_mut().show_cached_position(display_move),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn add_study_pass(mut self: Pin<&mut Self>, colour: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());

        let move_number = self.as_ref().rust().move_number;
        let selected = self.as_ref().rust().sgf_tree_current_node;
        let colour = colour.to_string();

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_move(document, move_number, selected, &colour, None),
                None => Err("no Study document is loaded".to_owned()),
            }
        };

        match result {
            Ok(display_move) => self.as_mut().show_cached_position(display_move),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn add_study_branch_pass(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().set_error_message(QString::default());

        let move_number = self.as_ref().rust().move_number;

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => update_study_branch(document, move_number, None),
                None => Err("no Study document is loaded".to_owned()),
            }
        };

        match result {
            Ok(display_move) => self.as_mut().show_cached_position(display_move),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    // A shared ancestor must keep the analysed continuation, even when
    // Study would normally follow the first child from that point.
    fn show_review_node(mut self: Pin<&mut Self>, node_id: i32) -> bool {
        let Some((turn, comment)) = self.rust().loaded_document.as_ref()
            .and_then(|doc| review_node(doc, usize::try_from(node_id).ok()?))
        else { return false; };
        if !self.as_mut().show_cached_position(turn) { return false; }
        self.as_mut().set_sgf_tree_current_node(node_id);
        self.as_mut().set_source_comment(QString::from(comment));
        true
    }

    fn show_study_structure_node(mut self: Pin<&mut Self>, node_id: i32) -> bool {
        self.as_mut().set_error_message(QString::default());

        let node_id = match usize::try_from(node_id) {
            Ok(node_id) => node_id,

            Err(_) => {
                self.as_mut()
                    .set_error_message(QString::from("invalid structural SGF node"));
                return false;
            }
        };

        let requested_tree_node = i32::try_from(node_id).unwrap_or(i32::MAX);

        if self.as_ref().rust().sgf_tree_current_node != requested_tree_node
            && self.as_ref().rust().katago_analysis_in_progress
        {
            let _ = cancel_katago_analysis_impl(self.as_mut(), false);
        }

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => activate_study_structure_node(document, node_id),
                None => Err("no SGF is loaded".to_owned()),
            }
        };

        match result {
            Ok(move_number) => {
                let shown = self.as_mut().show_cached_position(move_number);

                if shown {
                    self.as_mut().set_sgf_tree_current_node(requested_tree_node);
                }

                shown
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn show_sgf_node(mut self: Pin<&mut Self>, node_id: i32) -> bool {
        self.as_mut().set_error_message(QString::default());

        let node_id = match usize::try_from(node_id) {
            Ok(node_id) => node_id,

            Err(_) => {
                self.as_mut()
                    .set_error_message(QString::from("invalid SGF tree node"));
                return false;
            }
        };

        let current_tree_node = self.as_ref().rust().sgf_tree_current_node;
        let requested_tree_node = i32::try_from(node_id).unwrap_or(i32::MAX);

        if current_tree_node != requested_tree_node
            && self.as_ref().rust().katago_analysis_in_progress
        {
            let _ = cancel_katago_analysis_impl(self.as_mut(), false);
        }

        let result = {
            let mut rust = self.as_mut().rust_mut();

            match rust.loaded_document.as_mut() {
                Some(document) => activate_study_tree_node(document, node_id),
                None => Err("no SGF is loaded".to_owned()),
            }
        };

        match result {
            Ok(move_number) => self.as_mut().show_cached_position(move_number),

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn katago_hardware_report(&self) -> QString {
        QString::from(crate::katago_install::hardware_report())
    }

    fn katago_install_plan(&self, faster: bool) -> QString {
        QString::from(crate::katago_install::summary(faster))
    }

    fn install_katago(mut self: Pin<&mut Self>, faster: bool) -> bool {
        if self.as_ref().rust().katago_installing { return false; }
        // Environment overrides intentionally remain authoritative; do not
        // download a managed install that would silently be ignored.
        if ["BERMUDA_KATAGO_EXECUTABLE", "BERMUDA_KATAGO_MODEL", "BERMUDA_KATAGO_CONFIG"]
            .iter().any(|key| env::var_os(key).is_some()) {
            self.as_mut().set_katago_install_status(QString::from("Use your own installation while environment overrides are active."));
            return false;
        }
        let root = match katago_working_directory() {
            Ok(path) => path.join("managed"),
            Err(error) => {
                self.as_mut().set_katago_install_status(QString::from(error));
                return false;
            }
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().katago_install_cancel = Some(Arc::clone(&cancel));
        self.as_mut().set_katago_install_paths_json(QString::default());
        self.as_mut().set_katago_install_status(QString::from("Preparing download…"));
        self.as_mut().set_katago_installing(true);
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = crate::katago_install::install(&root, faster, &cancel, |message| {
                let _ = qt_thread.queue(move |mut app| {
                    app.as_mut().set_katago_install_status(QString::from(message));
                });
            });
            let _ = qt_thread.queue(move |mut app| {
                app.as_mut().set_katago_installing(false);
                let cancelled = cancel.load(Ordering::Relaxed);
                app.as_mut().rust_mut().katago_install_cancel = None;
                if cancelled {
                    app.as_mut().set_katago_install_status(QString::from("Installation cancelled. Your saved setup has not changed."));
                    return;
                }
                match result {
                    Ok(paths) => {
                        app.as_mut().set_katago_install_status(QString::from("Download verified. Testing analysis…"));
                        app.as_mut().set_katago_install_paths_json(QString::from(paths));
                    }
                    Err(error) => app.as_mut().set_katago_install_status(QString::from(error)),
                }
            });
        });
        true
    }

    fn is_katago_appimage(&self, path: &QString) -> bool {
        cfg!(target_os = "linux") && crate::katago_install::is_appimage(Path::new(&path.to_string()))
    }

    fn prepare_katago_appimage(mut self: Pin<&mut Self>, path: &QString) -> bool {
        if self.as_ref().rust().katago_installing { return false; }
        if env::var_os("BERMUDA_KATAGO_EXECUTABLE").is_some() { return false; }
        let root = match katago_working_directory() {
            Ok(path) => path.join("managed"),
            Err(error) => { self.as_mut().set_katago_install_status(QString::from(error)); return false; }
        };
        let source = PathBuf::from(path.to_string());
        let cancel = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().katago_install_cancel = Some(Arc::clone(&cancel));
        self.as_mut().set_katago_install_paths_json(QString::default());
        self.as_mut().set_katago_install_status(QString::from("Extracting selected AppImage…"));
        self.as_mut().set_katago_installing(true);
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = crate::katago_install::prepare_appimage(&source, &root, &cancel);
            let _ = qt_thread.queue(move |mut app| {
                app.as_mut().set_katago_installing(false);
                app.as_mut().rust_mut().katago_install_cancel = None;
                if cancel.load(Ordering::Relaxed) {
                    app.as_mut().set_katago_install_status(QString::from("Preparation cancelled. Saved settings are unchanged."));
                    return;
                }
                match result {
                    Ok(paths) => {
                        app.as_mut().set_katago_install_status(QString::from("AppImage extracted. Test setup, then Save to use it."));
                        app.as_mut().set_katago_install_paths_json(QString::from(paths));
                    }
                    Err(error) => app.as_mut().set_katago_install_status(QString::from(error)),
                }
            });
        });
        true
    }

    fn cancel_katago_install(mut self: Pin<&mut Self>) {
        if let Some(cancel) = self.as_ref().rust().katago_install_cancel.as_ref() {
            cancel.store(true, Ordering::Relaxed);
            self.as_mut().set_katago_install_status(QString::from("Cancelling download…"));
        }
    }

    fn katago_environment_json(&self) -> QString {
        let mut values = serde_json::Map::new();
        for (key, variable) in [
            ("executable", "BERMUDA_KATAGO_EXECUTABLE"),
            ("model", "BERMUDA_KATAGO_MODEL"),
            ("config", "BERMUDA_KATAGO_CONFIG"),
        ] {
            if let Some(value) = env::var_os(variable) {
                values.insert(key.to_owned(), serde_json::Value::String(value.to_string_lossy().into_owned()));
            }
        }
        QString::from(serde_json::Value::Object(values).to_string())
    }

    fn default_katago_config(mut self: Pin<&mut Self>) -> QString {
        self.as_mut().set_error_message(QString::default());
        let result = (|| -> Result<PathBuf, String> {
            let directory = katago_working_directory()?;
            fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
            let path = directory.join("bermuda-analysis-v1.cfg");
            // Never overwrite a user's edited configuration.
            match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    use std::io::Write;
                    file.write_all(BERMUDA_ANALYSIS_CONFIG.as_bytes())
                        .map_err(|error| format!("writing {}: {error}", path.display()))?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(format!("creating {}: {error}", path.display())),
            }
            validate_katago_file(path, "Bermuda analysis configuration")
        })();
        match result {
            Ok(path) => QString::from(path.to_string_lossy().into_owned()),
            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                QString::default()
            }
        }
    }

    fn release_katago(mut self: Pin<&mut Self>) {
        cancel_katago_analysis_impl(self.as_mut(), false);
        self.as_mut().rust_mut().katago_worker = None;
    }

    fn whole_game_matches_loaded(&self) -> bool {
        let Some(document) = self.rust().loaded_document.as_ref() else { return false; };
        let Ok(position) = analysis_position_from_states(&document.positions, document.positions.len().saturating_sub(1)) else { return false; };
        self.rust().whole_game_position.as_ref() == Some(&position)
    }

    fn checked_whole_game_candidate(&self, turn: i32, candidate: i32)
        -> Result<(AnalysisResult, bermuda::AnalysisCandidate), String>
    {
        if !self.whole_game_matches_loaded() {
            return Err("Open the analysed game and line before using this continuation".into());
        }
        let report: serde_json::Value = serde_json::from_str(&self.rust().whole_game_report.to_string())
            .map_err(|e| e.to_string())?;
        let turn = usize::try_from(turn).map_err(|_| "Invalid analysis position")?;
        let index = usize::try_from(candidate).map_err(|_| "Select a continuation")?;
        let result: AnalysisResult = serde_json::from_value(report["results"][turn].clone())
            .map_err(|_| "No saved analysis for this position")?;
        if result.turn_number as usize != turn { return Err("Analysis position mismatch".into()); }
        let mut candidate = result.candidates.get(index).cloned().ok_or("Continuation is no longer available")?;
        if candidate.principal_variation.is_empty() {
            candidate.principal_variation.push(candidate.vertex);
        }
        if candidate.principal_variation.first() != Some(&candidate.vertex) {
            return Err("The engine did not provide a valid continuation sequence".into());
        }
        Ok((result, candidate))
    }

    fn preview_whole_game_candidate(mut self: Pin<&mut Self>, turn: i32, candidate: i32, steps: i32, manual: &QString) -> QString {
        self.as_mut().set_error_message(QString::default());
        let result = (|| -> Result<QString, String> {
            let (result, candidate) = self.as_ref().get_ref().checked_whole_game_candidate(turn, candidate)?;
            let rust = self.as_ref();
            let document = rust.rust().loaded_document.as_ref().ok_or("No game loaded")?;
            let position = document.positions.get(turn as usize).ok_or("Invalid position")?;
            let vertices = review_line(&candidate.principal_variation, steps, &manual.to_string())?;
            let preview = review_preview(position.board.clone(), result.current_player, &vertices, steps as usize)?;
            Ok(QString::from(preview.to_string()))
        })();
        match result {
            Ok(json) => json,
            Err(error) => { self.as_mut().set_error_message(QString::from(error)); QString::from("{}") }
        }
    }

    fn save_whole_game_candidate(mut self: Pin<&mut Self>, turn: i32, candidate: i32, steps: i32, manual: &QString) -> bool {
        self.as_mut().set_error_message(QString::default());
        let result = (|| -> Result<(LoadedDocument, i32), String> {
            if self.as_ref().rust().whole_game_busy { return Err("Pause analysis before saving a continuation".into()); }
            let (result, candidate) = self.as_ref().get_ref().checked_whole_game_candidate(turn, candidate)?;
            let document = self.as_ref().rust().loaded_document.clone().ok_or("No game loaded")?;
            let vertices = review_line(&candidate.principal_variation, steps, &manual.to_string())?;
            save_review_line(document, turn, result.current_player, &vertices)
        })();
        match result {
            Ok((document, display_move)) => {
                self.as_mut().rust_mut().loaded_document = Some(document);
                let shown = self.as_mut().show_cached_position(display_move);
                self.as_mut().set_can_continue_study(shown);
                shown
            }
            Err(error) => { self.as_mut().set_error_message(QString::from(error)); false }
        }
    }

    fn pause_whole_game(mut self: Pin<&mut Self>) {
        if let Some(stop) = &self.rust().whole_game_stop { stop.0.store(true, Ordering::Relaxed); }
        let status = if self.rust().candidate_analysis_busy { "Stopping candidate analysis; previous results retained…" }
            else { "Pausing; completed positions are saved…" };
        self.as_mut().set_whole_game_status(QString::from(status));
    }

    fn deepen_whole_game_candidate(mut self: Pin<&mut Self>, turn: i32, candidate: i32, visits: i32,
        executable: &QString, engine: &QString, remote_name: &QString) -> bool {
        let selected = self.as_ref().get_ref().checked_whole_game_candidate(turn, candidate);
        match selected {
            Ok((_, selected)) => {
                let remote = selected_remote_engine(executable, engine, remote_name);
                self.start_candidate_investigation(turn, selected.vertex, visits, remote)
            }
            Err(error) => { self.as_mut().set_error_message(QString::from(error)); false }
        }
    }

    fn analyse_review_move(mut self: Pin<&mut Self>, turn: i32, x: i32, y: i32, visits: i32,
        executable: &QString, engine: &QString, remote_name: &QString) -> bool {
        let vertex = (|| -> Result<AnalysisVertex, String> {
            if !self.whole_game_matches_loaded() { return Err("Open the analysed game and line first".into()); }
            let doc = self.rust().loaded_document.as_ref().ok_or("No game loaded")?;
            let position = doc.positions.get(usize::try_from(turn).map_err(|_| "Invalid position")?)
                .ok_or("Invalid position")?;
            if x == -1 && y == -1 { return Ok(AnalysisVertex::Pass); }
            let size = i32::from(position.board.size());
            if x < 0 || y < 0 || x >= size || y >= size { return Err("Choose a board intersection".into()); }
            Ok(AnalysisVertex::Point(bermuda::katago::AnalysisPoint { x: x as u8, y: (size - 1 - y) as u8 }))
        })();
        match vertex {
            Ok(vertex) => {
                let remote = selected_remote_engine(executable, engine, remote_name);
                self.start_candidate_investigation(turn, vertex, visits, remote)
            }
            Err(error) => { self.as_mut().set_error_message(QString::from(error)); false }
        }
    }

    /// `remote` is the remote engine selected in KataGo setup, if one is.
    fn start_candidate_investigation(mut self: Pin<&mut Self>, turn: i32, vertex: AnalysisVertex, visits: i32,
        remote: Option<Result<KataGoConfiguration, String>>) -> bool {
        self.as_mut().set_error_message(QString::default());
        let input = (|| -> Result<_, String> {
            if self.rust().whole_game_busy { return Err("Pause the current analysis first".into()); }
            if !self.whole_game_matches_loaded() { return Err("Open the analysed game and line first".into()); }
            let report: serde_json::Value = serde_json::from_str(&self.rust().whole_game_report.to_string()).map_err(|e| e.to_string())?;
            let turn_index = usize::try_from(turn).map_err(|_| "Invalid position")?;
            let result: AnalysisResult = serde_json::from_value(report["results"][turn_index].clone()).map_err(|_| "Analyse this position first")?;
            if result.turn_number as usize != turn_index { return Err("Analysis position mismatch".into()); }
            let previous_visits = result.candidates.iter().find(|c| c.vertex == vertex).map(|c| c.visits).unwrap_or(0);
            if !(10..=100_000).contains(&visits) || visits as u64 <= previous_visits {
                return Err(format!("Choose more than {previous_visits} visits, up to 100000"));
            }
            let doc = self.rust().loaded_document.as_ref().ok_or("No game loaded")?;
            let mut board = doc.positions.get(turn_index).ok_or("Invalid position")?.board.clone();
            let point = analysis_vertex_on_board(&board, vertex)?;
            board.play(Move { colour: result.current_player, point }).map_err(|e| format!("That move is not legal: {e}"))?;
            let run_id = report["run_id"].as_str().ok_or("Reload the saved game analysis first")?.to_owned();
            let provenance: bermuda::game_analysis::Provenance = serde_json::from_value(report["provenance"].clone())
                .map_err(|e| e.to_string())?;
            let working = katago_working_directory()?;
            let config = candidate_configuration(&provenance, remote, &working)?;
            Ok((run_id, vertex, config, working.join("game-analysis.sqlite3")))
        })();
        let (run_id, vertex, config, path) = match input {
            Ok(input) => input,
            Err(error) => { self.as_mut().set_error_message(QString::from(error)); return false; }
        };
        self.as_mut().release_katago();
        let stop = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().whole_game_stop = Some(WholeGameStop(Arc::clone(&stop)));
        self.as_mut().set_candidate_analysis_busy(true);
        self.as_mut().set_whole_game_busy(true);
        self.as_mut().set_whole_game_status(QString::from(format!("Analysing chosen candidate at position {turn} · visit budget: {visits}…")));
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<_> {
                let store = bermuda::game_analysis::AnalysisStore::open(&path)?;
                bermuda::game_analysis::analyse_candidate_with(&run_id, turn as u32, vertex, visits as u64,
                    &config, &store, &stop, &mut |status| show_engine_wait(&qt_thread, &stop, status))
            })();
            let _ = qt_thread.queue(move |mut app| {
                app.as_mut().set_candidate_analysis_busy(false);
                app.as_mut().set_whole_game_busy(false);
                match result {
                    Ok(run) => {
                        app.as_mut().set_whole_game_report(QString::from(whole_game_report(&run)));
                        app.as_mut().set_whole_game_status(QString::from("Deeper candidate analysis saved"));
                    }
                    Err(error) => app.as_mut().set_whole_game_status(QString::from(format!("{error:#}"))),
                }
            });
        });
        true
    }

    fn saved_analysis_choices(mut self: Pin<&mut Self>) -> QString {
        let choices = (|| -> anyhow::Result<_> {
            let doc = self.rust().loaded_document.as_ref().ok_or_else(|| anyhow::anyhow!("No game loaded"))?;
            let position = analysis_position_from_states(&doc.positions, doc.positions.len().saturating_sub(1))?;
            let path = katago_working_directory().map_err(anyhow::Error::msg)?.join("game-analysis.sqlite3");
            anyhow::ensure!(path.is_file(), "No saved analysis for this game");
            let store = bermuda::game_analysis::AnalysisStore::open(&path)?;
            let choices = store.alternatives(&position)?;
            anyhow::ensure!(!choices.is_empty(), "No saved whole-game analysis");
            Ok(serde_json::to_string(&choices)?)
        })();
        match choices {
            Ok(json) => QString::from(json),
            Err(error) => {
                self.as_mut().set_error_message(QString::from(error.to_string()));
                QString::from("[]")
            }
        }
    }

    fn set_standard_analysis(self: Pin<&mut Self>, visits: i32, rules: &QString, komi: f64, reference: &QString, strict: bool) {
        let reference = reference.to_string();
        bermuda::game_analysis::set_standard_profile(bermuda::game_analysis::StandardProfile {
            strict, visits: visits as u64, rules: rules.to_string(), fallback_komi: komi,
            reference: (!reference.is_empty()).then(|| serde_json::from_str(&reference).unwrap_or_default()),
        });
    }

    fn open_saved_analysis_run(mut self: Pin<&mut Self>, run_id: &QString) -> bool {
        let loaded = (|| -> anyhow::Result<_> {
            anyhow::ensure!(!self.rust().whole_game_busy && !self.rust().katago_analysis_in_progress,
                "Stop the current analysis before opening saved results");
            let doc = self.rust().loaded_document.as_ref().ok_or_else(|| anyhow::anyhow!("No game loaded"))?;
            let position = analysis_position_from_states(&doc.positions, doc.positions.len().saturating_sub(1))?;
            let path = katago_working_directory().map_err(anyhow::Error::msg)?.join("game-analysis.sqlite3");
            anyhow::ensure!(path.is_file(), "Saved analysis is no longer available");
            let store = bermuda::game_analysis::AnalysisStore::open(&path)?;
            let run = store.load(&run_id.to_string())?;
            anyhow::ensure!(run.focus_turn.is_none() && run.request.board_size == position.board_size
                && run.request.initial_player == position.initial_player
                && run.request.initial_stones == position.initial_stones && run.request.moves == position.moves,
                "Saved analysis does not match this game");
            Ok((run, position))
        })();
        match loaded {
            Ok((run, position)) => {
                self.as_mut().set_whole_game_notice(QString::default());
                self.as_mut().rust_mut().whole_game_position = Some(position);
                self.as_mut().set_whole_game_report(QString::from(whole_game_report(&run)));
                self.as_mut().set_whole_game_status(QString::from("Saved report-card decision opened"));
                self.as_mut().set_error_message(QString::default());
                true
            }
            Err(error) => { self.as_mut().set_error_message(QString::from(format!("{error:#}"))); false }
        }
    }

    // Discovery must not replace the displayed report or start an engine.
    fn check_saved_analysis(&self, request: i32) {
        let Some(doc) = self.rust().loaded_document.as_ref() else { return };
        let Ok(position) = analysis_position_from_states(&doc.positions, doc.positions.len().saturating_sub(1))
            else { return };
        let turn = self.rust().move_number.max(0) as u32;
        let komi = doc.komi;
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            let Ok(dir) = katago_working_directory() else { return };
            let path = dir.join("game-analysis.sqlite3");
            if !path.is_file() { return }
            let Ok(store) = bermuda::game_analysis::AnalysisStore::open(&path) else { return };
            let game = store.select(std::slice::from_ref(&position), &[komi])
                .is_ok_and(|rows| rows.iter().any(Option::is_some));
            let focused = store.latest_for_position(&position, Some(turn))
                .is_ok_and(|run| run.is_some());
            let _ = qt_thread.queue(move |app| app.saved_analysis_available(request, game, focused));
        });
    }

    fn open_latest_saved_analysis(mut self: Pin<&mut Self>, position_only: bool) -> bool {
        self.as_mut().set_error_message(QString::default());
        let loaded = (|| -> Result<_, String> {
            if self.rust().whole_game_busy || self.rust().katago_analysis_in_progress {
                return Err("Stop the current analysis before opening saved results".into());
            }
            let doc = self.rust().loaded_document.as_ref().ok_or("No game loaded")?;
            let position = analysis_position_from_states(&doc.positions, doc.positions.len().saturating_sub(1))
                .map_err(|e| e.to_string())?;
            let focus = if position_only { Some(self.rust().move_number.max(0) as u32) } else { None };
            let path = katago_working_directory()?.join("game-analysis.sqlite3");
            if !path.is_file() { return Err("No saved analysis for this game and scope".into()); }
            let store = bermuda::game_analysis::AnalysisStore::open(&path).map_err(|e| e.to_string())?;
            let run = if focus.is_some() {
                store.latest_for_position(&position, focus).map_err(|e| e.to_string())?
            } else {
                store.select(std::slice::from_ref(&position), &[doc.komi]).map_err(|e| e.to_string())?
                    .pop().flatten().map(|c| store.load(&c.run_id)).transpose().map_err(|e| e.to_string())?
            }.ok_or("No saved analysis for this game and scope")?;
            Ok((run, position))
        })();
        match loaded {
            Ok((run, position)) => {
                self.as_mut().set_whole_game_notice(QString::default());
                self.as_mut().rust_mut().whole_game_position = Some(position);
                let status = format!("Saved analysis opened · {} / {} positions · {} · komi {} · visit budget: {}",
                    run.results.len(), run.total(), run.request.rules, run.request.komi, run.request.max_visits);
                self.as_mut().set_whole_game_report(QString::from(whole_game_report(&run)));
                self.as_mut().set_whole_game_status(QString::from(status));
                true
            }
            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn analyse_whole_game(self: Pin<&mut Self>, visits: i32, komi: &QString,
        rules: &QString, executable: &QString, model: &QString, config: &QString,
        engine: &QString, remote_name: &QString) -> bool {
        let selection = KataGoSelection { executable, model, config, engine, remote_name };
        self.start_review_analysis(visits, komi, rules, selection, None)
    }

    fn analyse_position_for_review(self: Pin<&mut Self>, visits: i32, komi: &QString,
        rules: &QString, executable: &QString, model: &QString, config: &QString,
        engine: &QString, remote_name: &QString) -> bool {
        let turn = self.rust().move_number.max(0) as u32;
        let selection = KataGoSelection { executable, model, config, engine, remote_name };
        self.start_review_analysis(visits, komi, rules, selection, Some(turn))
    }

    fn start_review_analysis(mut self: Pin<&mut Self>, visits: i32, komi: &QString,
        rules: &QString, selection: KataGoSelection, focus_turn: Option<u32>) -> bool {
        if self.rust().whole_game_busy { return false; }
        let input = (|| -> Result<_, String> {
            if !(10..=100_000).contains(&visits) { return Err("Visit budget must be between 10 and 100000".into()); }
            let komi: f64 = komi.to_string().trim().parse().map_err(|_| "Enter a numerical komi".to_owned())?;
            if !komi.is_finite() { return Err("Komi must be finite".into()); }
            let rules = rules.to_string();
            if !["japanese", "chinese", "aga", "tromp-taylor"].contains(&rules.as_str()) { return Err("Select analysis rules".into()); }
            let doc = self.rust().loaded_document.as_ref().ok_or("No game loaded")?;
            let position = analysis_position_from_states(&doc.positions, doc.positions.len().saturating_sub(1)).map_err(|e| e.to_string())?;
            let configuration = review_configuration(&selection)?;
            let working = configuration.working_directory.clone();
            let request = AnalysisRequest { id: String::new(), board_size: position.board_size,
                rules, komi, initial_stones: position.initial_stones.clone(), initial_player: position.initial_player,
                moves: position.moves.clone(), max_visits: visits as u64 };
            let origin = analysis_origin_for_document(doc);
            Ok((request, doc.description.clone(), position, configuration, origin,
                working.join("game-analysis.sqlite3")))
        })();
        let (request, title, position, configuration, origin, path) = match input {
            Ok(input) => input,
            Err(error) => { self.as_mut().set_whole_game_status(QString::from(error)); return false; }
        };
        self.as_mut().release_katago();
        let stop = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().whole_game_stop = Some(WholeGameStop(Arc::clone(&stop)));
        // Engine identification can take time, particularly for a cloud start.
        // Keep this game's saved graph visible until the identified run is restored.
        let saved: serde_json::Value = serde_json::from_str(&self.rust().whole_game_report.to_string()).unwrap_or_default();
        let same_scope = saved.get("focus_turn").and_then(|v| v.as_u64()) == focus_turn.map(u64::from);
        let previous_run = if self.rust().whole_game_position.as_ref() == Some(&position) && same_scope {
            saved.get("run_id").and_then(|v| v.as_str()).map(str::to_owned)
        } else { None };
        self.as_mut().rust_mut().whole_game_position = Some(position);
        if previous_run.is_none() { self.as_mut().set_whole_game_report(QString::from("{}")); }
        self.as_mut().set_whole_game_preparing(true);
        self.as_mut().set_whole_game_notice(QString::default());
        self.as_mut().set_whole_game_busy(true);
        self.as_mut().set_whole_game_status(QString::from("Identifying engine and network; loading saved results…"));
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let mut initial_count = None;
            let result = (|| -> anyhow::Result<_> {
                // A remote engine is started to identify the run, then analyses it.
                let mut waiting = |status: &str| show_engine_wait(&qt_thread, &stop, status);
                let (mut run, engine) = bermuda::game_analysis::identify_run(request, title, &configuration, &stop, focus_turn, &mut waiting)?;
                run.provenance.origin.catalogue = origin.catalogue;
                run.provenance.origin.study_path = origin.study_path;
                run.provenance.origin.original_sgf_path = origin.original_sgf_path;
                if run.provenance.incomplete_remote() {
                    let _ = qt_thread.queue(|mut app| {
                        app.as_mut().set_whole_game_notice(QString::from("Incomplete remote identity. Starting fresh. Earlier results remain available for review."));
                    });
                } else if previous_run.as_ref().is_some_and(|id| id != &run.run_id) {
                    let _ = qt_thread.queue(|mut app| {
                        app.as_mut().set_whole_game_notice(QString::from("This engine or these settings use a different analysis. Your earlier results are still saved."));
                    });
                }
                let store = bermuda::game_analysis::AnalysisStore::open(&path)?;
                bermuda::game_analysis::analyse_game_with(run, engine, &configuration, &store, &stop, |run, _| {
                    let initial = *initial_count.get_or_insert(run.results.len());
                    let completed = run.results.len().saturating_sub(initial);
                    let seconds = started.elapsed().as_secs_f64();
                    let rate = if seconds > 0.0 { completed as f64 / seconds } else { 0.0 };
                    let eta = if rate > 0.0 { format!(" · {:.1} positions/min · about {:.0} min remaining", rate * 60.0, (run.total() - run.results.len()) as f64 / rate / 60.0) } else { String::new() };
                    let status = format!("{} / {} positions saved{}", run.results.len(), run.total(), eta);
                    let report = whole_game_report(run);
                    qt_thread.queue(move |mut app| {
                        app.as_mut().set_whole_game_report(QString::from(report));
                        app.as_mut().set_whole_game_preparing(false);
                        app.as_mut().set_whole_game_status(QString::from(status));
                    }).is_ok()
                }, &mut waiting)
            })();
            let _ = qt_thread.queue(move |mut app| {
                app.as_mut().set_whole_game_preparing(false);
                app.as_mut().set_whole_game_busy(false);
                match result {
                    Ok(run) => {
                        let status = if run.complete() { "Analysis complete — saved" } else { "Paused — choose Start / resume with the same game and settings to continue" };
                        app.as_mut().set_whole_game_report(QString::from(whole_game_report(&run)));
                        app.as_mut().set_whole_game_status(QString::from(status));
                    }
                    Err(error) => app.as_mut().set_whole_game_status(QString::from(format!("Analysis stopped: {error:#}. Completed positions remain saved."))),
                }
            });
        });
        true
    }

    fn analyse_current_position(
        mut self: Pin<&mut Self>,
        visit_budget: i32,
        analysis_komi: &QString,
        saved_executable: &QString,
        saved_model: &QString,
        saved_config: &QString,
        saved_engine: &QString,
        saved_remote_name: &QString,
    ) -> bool {
        if self.rust().whole_game_busy {
            self.as_mut().set_error_message(QString::from("Pause whole-game analysis before analysing a position"));
            return false;
        }
        self.as_mut().set_error_message(QString::default());

        self.as_mut().set_katago_analysis_succeeded(false);

        self.as_mut().set_katago_analysis_text(QString::default());
        self.as_mut().set_katago_engine_json(QString::default());
        self.as_mut().set_katago_engine_status(QString::default());
        self.as_mut()
            .set_katago_candidate_points_json(QString::from("[]"));

        let analysis_id = {
            let mut rust = self.as_mut().rust_mut();

            rust.katago_analysis_id = rust.katago_analysis_id.wrapping_add(1);

            rust.katago_analysis_id
        };

        let work: Result<KataGoWorkerRequest, String> = (|| {
            if !(10..=100_000).contains(&visit_budget) {
                return Err("KataGo visit budget must be between 10 and 100000".to_owned());
            }

            let visit_budget = u64::try_from(visit_budget)
                .map_err(|_| "invalid KataGo visit budget".to_owned())?;

            /*
             * Analysis komi is deliberately separate from game metadata.
             * The GUI normally starts with the recorded komi, but can
             * supply an explicit assumption when the source has none or
             * when the user wants to investigate another komi.
             */
            let komi_text = analysis_komi.to_string();
            let komi = komi_text
                .trim()
                .parse::<f64>()
                .map_err(|_| "KataGo analysis komi must be a number, for example 6.5".to_owned())?;

            if !komi.is_finite() {
                return Err("KataGo analysis komi must be finite".to_owned());
            }

            let (position, move_number) = {
                let self_ref = self.as_ref();
                let rust = self_ref.rust();

                let document = rust
                    .loaded_document
                    .as_ref()
                    .ok_or_else(|| "no game is loaded".to_owned())?;

                let move_number = usize::try_from(rust.move_number)
                    .map_err(|_| "move number cannot be negative".to_owned())?;

                let position =
                    analysis_position_from_states(
                        &document.positions,
                        move_number,
                    )
                    .map_err(|error| {
                        format!(
                            "preparing the displayed position                              for KataGo: {error}"
                        )
                    })?;

                (position, move_number)
            };

            let remote_name = remote_engine_name(saved_engine, saved_remote_name)?;

            let executable = match remote_name {
                Some(_) => remote_program_path(saved_executable)?,
                None => katago_executable_path(saved_executable)?,
            };

            let files = match remote_name {
                Some(_) => None,
                None => Some((
                    configured_katago_file("BERMUDA_KATAGO_MODEL", saved_model, "model")?,
                    configured_katago_file("BERMUDA_KATAGO_CONFIG", saved_config, "configuration")?,
                )),
            };

            let working_directory = katago_working_directory()?;

            fs::create_dir_all(&working_directory).map_err(|error| {
                format!(
                    "creating KataGo working directory {}:                          {error}",
                    working_directory.display()
                )
            })?;

            let configuration = match (files, remote_name) {
                (Some((model, config)), _) => {
                    KataGoConfiguration::new(executable, model, config, &working_directory)
                }
                (None, name) => KataGoConfiguration::remote(
                    executable,
                    name.unwrap_or_default(),
                    &working_directory,
                ),
            };

            let expected_player = position.current_player;

            let board_size = position.board_size;

            let request = AnalysisRequest {
                id: format!(
                    "bermuda-gui-analysis-{analysis_id}-                     position-{move_number}"
                ),
                board_size,
                rules: "japanese".to_owned(),
                komi,
                initial_stones: position.initial_stones,
                initial_player: position.initial_player,
                moves: position.moves,
                max_visits: visit_budget,
            };

            Ok(KataGoWorkerRequest {
                analysis_id,
                configuration,
                request,
                expected_player,
            })
        })();

        let work = match work {
            Ok(work) => work,

            Err(error) => {
                self.as_mut()
                    .set_error_message(QString::from(error.clone()));

                self.as_mut()
                    .set_katago_analysis_text(QString::from(format!("Analysis failed: {error}")));

                return false;
            }
        };

        if self.as_ref().rust().katago_worker.is_none() {
            let qt_thread = self.qt_thread();

            let worker = start_katago_worker(qt_thread);

            self.as_mut().rust_mut().katago_worker = Some(worker);
        }

        let send_result = self
            .as_ref()
            .rust()
            .katago_worker
            .as_ref()
            .expect("KataGo worker was created above")
            .sender
            .send(KataGoWorkerCommand::Analyse(work));

        match send_result {
            Ok(()) => {
                self.as_mut().set_katago_analysis_in_progress(true);

                true
            }

            Err(error) => {
                self.as_mut().rust_mut().katago_worker = None;

                let message = format!("sending analysis to KataGo worker: {error}");

                self.as_mut()
                    .set_error_message(QString::from(message.clone()));

                self.as_mut()
                    .set_katago_analysis_text(QString::from(format!("Analysis failed: {message}")));

                false
            }
        }
    }

    fn cancel_katago_analysis(self: Pin<&mut Self>) -> bool {
        cancel_katago_analysis_impl(self, true)
    }

    fn hypothetical_move_stones(
        mut self: Pin<&mut Self>,
        move_number: i32,
        x: i32,
        y: i32,
        colour: &QString,
    ) -> QString {
        self.as_mut().set_error_message(QString::default());

        let result = {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            let document = match rust.loaded_document.as_ref() {
                Some(document) => document,
                None => {
                    self.as_mut()
                        .set_error_message(QString::from("no game is loaded"));
                    return QString::default();
                }
            };

            let requested_move = match usize::try_from(move_number) {
                Ok(value) => value,
                Err(_) => {
                    self.as_mut()
                        .set_error_message(QString::from("move number cannot be negative"));
                    return QString::default();
                }
            };

            let position = match document.positions.get(requested_move) {
                Some(position) => position,
                None => {
                    self.as_mut().set_error_message(QString::from(format!(
                        "requested move {move_number} is outside the loaded game"
                    )));
                    return QString::default();
                }
            };

            let board_size = position.board.size();

            let qml_x = match u8::try_from(x) {
                Ok(value) if value < board_size => value,
                _ => {
                    self.as_mut()
                        .set_error_message(QString::from("x-coordinate lies outside the board"));
                    return QString::default();
                }
            };

            let qml_y = match u8::try_from(y) {
                Ok(value) if value < board_size => value,
                _ => {
                    self.as_mut()
                        .set_error_message(QString::from("y-coordinate lies outside the board"));
                    return QString::default();
                }
            };

            let core_y = match qml_y_to_core(board_size, qml_y) {
                Ok(value) => value,
                Err(error) => {
                    self.as_mut().set_error_message(QString::from(error));
                    return QString::default();
                }
            };

            let colour = match colour.to_string().as_str() {
                "black" => Colour::Black,
                "white" => Colour::White,
                other => {
                    self.as_mut().set_error_message(QString::from(format!(
                        "unknown hypothetical move colour {other:?}"
                    )));
                    return QString::default();
                }
            };

            let point = match position.board.point(qml_x, core_y) {
                Ok(point) => point,
                Err(error) => {
                    self.as_mut()
                        .set_error_message(QString::from(error.to_string()));
                    return QString::default();
                }
            };

            let mut board = position.board.clone();

            match board.play(Move {
                colour,
                point: Some(point),
            }) {
                Ok(_) => Ok(board_stones_json(&board)),
                Err(error) => Err(error.to_string()),
            }
        };

        match result {
            Ok(stones) => stones,

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                QString::default()
            }
        }
    }

    fn hypothetical_sequence_stones(
        mut self: Pin<&mut Self>,
        move_number: i32,
        first_x: i32,
        first_y: i32,
        first_colour: &QString,
        second_x: i32,
        second_y: i32,
        second_colour: &QString,
    ) -> QString {
        self.as_mut().set_error_message(QString::default());

        fn parse_colour(value: &QString) -> Result<Colour, String> {
            match value.to_string().as_str() {
                "black" => Ok(Colour::Black),
                "white" => Ok(Colour::White),
                other => Err(format!("unknown hypothetical move colour {other:?}")),
            }
        }

        fn qml_point(board: &Board, x: i32, y: i32) -> Result<u16, String> {
            let board_size = board.size();

            let qml_x =
                u8::try_from(x).map_err(|_| "x-coordinate lies outside the board".to_owned())?;

            if qml_x >= board_size {
                return Err("x-coordinate lies outside the board".to_owned());
            }

            let qml_y =
                u8::try_from(y).map_err(|_| "y-coordinate lies outside the board".to_owned())?;

            if qml_y >= board_size {
                return Err("y-coordinate lies outside the board".to_owned());
            }

            let core_y = qml_y_to_core(board_size, qml_y)?;

            board
                .point(qml_x, core_y)
                .map_err(|error| error.to_string())
        }

        let result: Result<QString, String> = (|| {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            let document = rust
                .loaded_document
                .as_ref()
                .ok_or_else(|| "no game is loaded".to_owned())?;

            let requested_move = usize::try_from(move_number)
                .map_err(|_| "move number cannot be negative".to_owned())?;

            let position =
                document.positions.get(requested_move)
                    .ok_or_else(|| {
                        format!(
                            "requested move {move_number}                              is outside the loaded game"
                        )
                    })?;

            let first_colour = parse_colour(first_colour)?;

            let second_colour = parse_colour(second_colour)?;

            let first_point = qml_point(&position.board, first_x, first_y)?;

            let mut board = position.board.clone();

            board
                .play(Move {
                    colour: first_colour,
                    point: Some(first_point),
                })
                .map_err(|error| format!("first hypothetical move: {error}"))?;

            let second_point = qml_point(&board, second_x, second_y)?;

            board
                .play(Move {
                    colour: second_colour,
                    point: Some(second_point),
                })
                .map_err(|error| format!("second hypothetical move: {error}"))?;

            Ok(board_stones_json(&board))
        })();

        match result {
            Ok(stones) => stones,

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));

                QString::default()
            }
        }
    }

    fn show_cached_position(mut self: Pin<&mut Self>, move_number: i32) -> bool {
        // Tree edits, history and saved engine continuations all refresh here.
        self.as_mut().report_study_sync_warning();
        self.as_mut().set_error_message(QString::default());

        let result: Result<(LoadedPosition, String, i32, String), String> = (|| {
            let self_ref = self.as_ref();
            let rust = self_ref.rust();

            let document = rust
                .loaded_document
                .as_ref()
                .ok_or_else(|| "no game is loaded".to_owned())?;

            let position = position_data(
                &document.positions,
                &document.source_comments,
                &document.description,
                move_number,
            )?;

            let current_tree_node = document
                .study_tree
                .as_ref()
                .and_then(|tree| {
                    usize::try_from(move_number)
                        .ok()
                        .and_then(|index| tree.active_path.get(index))
                })
                .and_then(|node_id| i32::try_from(*node_id).ok())
                .unwrap_or(-1);

            let markup_json = study_markup_json(document.study_tree.as_ref(), current_tree_node);

            let (tree_json, current_tree_node) =
                study_tree_presentation(document, current_tree_node);

            Ok((position, tree_json, current_tree_node, markup_json))
        })();

        match result {
            Ok((position, tree_json, current_tree_node, markup_json)) => {
                self.as_mut().set_can_continue_study(false);
                // Every successful position presentation invalidates the previous
                // analysis, including new games and sibling variations at the
                // same move number. Cancel before publishing the new board so
                // queued completions cannot repopulate it with obsolete results.
                let _ = cancel_katago_analysis_impl(self.as_mut(), false);
                self.as_mut().set_board_size(position.board_size);
                self.as_mut().set_stones_json(position.stones_json);
                self.as_mut().set_move_number(position.move_number);
                self.as_mut().set_move_count(position.move_count);
                self.as_mut().set_last_move_x(position.last_move_x);
                self.as_mut().set_last_move_y(position.last_move_y);
                self.as_mut().set_source_comment(position.source_comment);
                self.as_mut()
                    .set_has_source_comments(position.has_source_comments);

                self.as_mut().set_sgf_tree_json(QString::from(tree_json));
                self.as_mut().set_sgf_tree_current_node(current_tree_node);
                self.as_mut()
                    .set_board_markup_json(QString::from(markup_json));
                let (can_undo, can_redo) = self
                    .as_ref()
                    .rust()
                    .loaded_document
                    .as_ref()
                    .map(|document| {
                        (
                            !document.study.history.undo.is_empty(),
                            !document.study.history.redo.is_empty(),
                        )
                    })
                    .unwrap_or((false, false));

                self.as_mut().set_can_undo_study_edit(can_undo);
                self.as_mut().set_can_redo_study_edit(can_redo);

                true
            }

            Err(error) => {
                self.as_mut().set_error_message(QString::from(error));
                false
            }
        }
    }

    fn reset_position_display(mut self: Pin<&mut Self>) {
        let _ = cancel_katago_analysis_impl(self.as_mut(), false);
        self.as_mut().set_board_size(19);
        self.as_mut().set_stones_json(QString::from("[]"));
        self.as_mut().set_move_number(0);
        self.as_mut().set_move_count(0);
        self.as_mut().set_last_move_x(-1);
        self.as_mut().set_last_move_y(-1);
        self.as_mut().set_black_player(QString::default());
        self.as_mut().set_white_player(QString::default());
        self.as_mut().set_komi(QString::default());
        self.as_mut().set_source_comment(QString::default());
        self.as_mut().set_has_source_comments(false);
        self.as_mut().set_sgf_tree_json(QString::from("[]"));
        self.as_mut().set_sgf_tree_current_node(-1);
        self.as_mut().set_board_markup_json(QString::from("[]"));
        self.as_mut().set_can_continue_study(false);
        self.as_mut().set_can_undo_study_edit(false);
        self.as_mut().set_can_redo_study_edit(false);
    }
}

struct LoadedPosition {
    board_size: i32,
    stones_json: QString,
    source_comment: QString,
    has_source_comments: bool,
    move_number: i32,
    move_count: i32,
    last_move_x: i32,
    last_move_y: i32,
}

fn study_replay_tree_json(tree: Option<&StudyTree>) -> String {
    let Some(tree) = tree else {
        return "[]".to_owned();
    };

    let nodes = tree
        .nodes
        .iter()
        .map(|node| {
            let colour = match node.move_colour {
                Some(Colour::Black) => "black",
                Some(Colour::White) => "white",
                None => "root",
            };

            serde_json::json!({
                "id": node.id,
                "parent": node.parent,
                "row": node.row,
                "lane": node.lane,
                "moveNumber": node.position.occurrence.move_number,
                "colour": colour,
                "isMove": node.move_colour.is_some(),
                "isEmpty": false,
                "root": node.parent.is_none(),
                "hasComment": !node.comment.is_empty(),
                "branchPoint": node.children.len() > 1,
            })
        })
        .collect::<Vec<_>>();

    serde_json::to_string(&nodes).unwrap_or_else(|_| "[]".to_owned())
}

fn study_structure_tree_json(tree: &bermuda::StudyStructureTree) -> String {
    let nodes = tree
        .nodes
        .iter()
        .map(|node| {
            let colour = match node.move_colour {
                Some(Colour::Black) => "black",
                Some(Colour::White) => "white",
                None => "node",
            };

            serde_json::json!({
                "id": node.id,
                "parent": node.parent,
                "row": node.row,
                "lane": node.lane,
                "moveNumber": node.move_number,
                "colour": colour,
                "isMove": node.move_colour.is_some(),
                "isEmpty": node.is_empty,
                "root": node.parent.is_none(),
                "hasComment": node.has_comment,
                "branchPoint": node.children.len() > 1,
            })
        })
        .collect::<Vec<_>>();

    serde_json::to_string(&nodes).unwrap_or_else(|_| "[]".to_owned())
}

fn study_tree_presentation(document: &LoadedDocument, current_replay_node: i32) -> (String, i32) {
    let Some(collection) = document.study.collection.as_ref() else {
        return (
            study_replay_tree_json(document.study_tree.as_ref()),
            current_replay_node,
        );
    };

    let Ok(structure) = bermuda::build_study_structure_tree(collection) else {
        return (
            study_replay_tree_json(document.study_tree.as_ref()),
            current_replay_node,
        );
    };

    let current_structure_node = usize::try_from(current_replay_node)
        .ok()
        .and_then(|replay_id| document.study_tree.as_ref()?.nodes.get(replay_id))
        .and_then(|replay_node| structure.node_id_for_source(&replay_node.source))
        .and_then(|id| i32::try_from(id).ok())
        .unwrap_or(-1);

    (
        study_structure_tree_json(&structure),
        current_structure_node,
    )
}

fn study_markup_json(tree: Option<&StudyTree>, node_id: i32) -> String {
    let Some(tree) = tree else {
        return "[]".to_owned();
    };

    let Ok(node_id) = usize::try_from(node_id) else {
        return "[]".to_owned();
    };

    let Some(node) = tree.nodes.get(node_id) else {
        return "[]".to_owned();
    };

    let size = u16::from(node.position.board.size());

    let marks = node
        .markup
        .iter()
        .map(|mark| {
            let x = mark.point % size;
            let core_y = mark.point / size;
            let y = core_y_to_qml(size, core_y);

            match &mark.kind {
                StudyMarkupKind::Label(text) => serde_json::json!({
                    "type": "label",
                    "x": x,
                    "y": y,
                    "text": text,
                }),
                StudyMarkupKind::Triangle => serde_json::json!({
                    "type": "triangle",
                    "x": x,
                    "y": y,
                }),
                StudyMarkupKind::Square => serde_json::json!({
                    "type": "square",
                    "x": x,
                    "y": y,
                }),
                StudyMarkupKind::Circle => serde_json::json!({
                    "type": "circle",
                    "x": x,
                    "y": y,
                }),
                StudyMarkupKind::Cross => serde_json::json!({
                    "type": "cross",
                    "x": x,
                    "y": y,
                }),
                StudyMarkupKind::Selected => serde_json::json!({
                    "type": "selected",
                    "x": x,
                    "y": y,
                }),
            }
        })
        .collect::<Vec<_>>();

    serde_json::to_string(&marks).unwrap_or_else(|_| "[]".to_owned())
}

fn replay_node_for_structure(
    structure: &bermuda::StudyStructureTree,
    replay: &StudyTree,
    structure_node_id: usize,
) -> Option<usize> {
    let selected = structure.nodes.get(structure_node_id)?;

    if let Some(replay_id) = replay.node_id_for_source(&selected.source) {
        return Some(replay_id);
    }

    let mut queue = std::collections::VecDeque::new();
    queue.extend(selected.children.iter().copied());

    while let Some(candidate) = queue.pop_front() {
        let node = structure.nodes.get(candidate)?;

        if let Some(replay_id) = replay.node_id_for_source(&node.source) {
            return Some(replay_id);
        }

        queue.extend(node.children.iter().copied());
    }

    let mut parent = selected.parent;

    while let Some(candidate) = parent {
        let node = structure.nodes.get(candidate)?;

        if let Some(replay_id) = replay.node_id_for_source(&node.source) {
            return Some(replay_id);
        }

        parent = node.parent;
    }

    None
}

fn study_comment_at_source(collection: &Collection, source: &StudySourceLocation) -> Option<String> {
    let mut tree = collection.trees.first()?;
    for &index in &source.variation_path {
        tree = tree.variations.get(index)?;
    }
    Some(tree.sequence.get(source.sequence_index)?.values("C").join("\n"))
}

// Move numbers and even stone placements can coincide on sibling branches.
// Check literal SGF ancestry and the position at non-move nodes as well.
fn review_node(document: &LoadedDocument, id: usize) -> Option<(i32, String)> {
    let collection = document.study.collection.as_ref()?;
    let structure = bermuda::build_study_structure_tree(collection).ok()?;
    let replay = document.study_tree.as_ref()?;
    let tip = replay.nodes.get(*replay.active_path.last()?)?;
    let mut cursor = structure.node_id_for_source(&tip.source)?;
    while let Some(&child) = structure.nodes[cursor].children.first() {
        cursor = child;
    }
    while cursor != id {
        cursor = structure.nodes[cursor].parent?;
    }
    let node = &structure.nodes[id];
    let state = bermuda::study_position_at_source(collection, &node.source).ok()?;
    let recorded = document.positions.get(node.move_number)?;
    if state.board != recorded.board
        || state.occurrence.side_to_move != recorded.occurrence.side_to_move
        || state.occurrence.ko_point != recorded.occurrence.ko_point
    {
        return None;
    }
    let comment = study_comment_at_source(collection, &node.source)?;
    Some((i32::try_from(node.move_number).ok()?, comment))
}

fn activate_study_structure_node(
    document: &mut LoadedDocument,
    structure_node_id: usize,
) -> Result<i32, String> {
    let (replay_node_id, display_move, position, comment) = {
        let collection = document
            .study
            .collection
            .as_ref()
            .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

        let structure = bermuda::build_study_structure_tree(collection)
            .map_err(|error| format!("building structural Study tree: {error}"))?;

        let selected = structure
            .nodes
            .get(structure_node_id)
            .ok_or_else(|| format!("structural SGF node {structure_node_id} does not exist"))?;

        let replay = document
            .study_tree
            .as_ref()
            .ok_or_else(|| "the Study document has no SGF game tree".to_owned())?;

        let replay_node_id = replay_node_for_structure(&structure, replay, structure_node_id)
            .ok_or_else(|| "the selected SGF node has no replayable Study position".to_owned())?;

        let display_move = i32::try_from(selected.move_number)
            .map_err(|_| "selected SGF move is too large for the Qt interface".to_owned())?;

        let position = bermuda::study_position_at_source(collection, &selected.source)?;
        let comment = study_comment_at_source(collection, &selected.source)
            .ok_or("selected SGF node no longer exists")?;
        (replay_node_id, display_move, position, comment)
    };

    activate_study_tree_node(document, replay_node_id)?;
    if let Some(current) = document.positions.get_mut(display_move as usize) { *current = position; }
    if let Some(current) = document.source_comments.get_mut(display_move as usize) { *current = comment; }

    Ok(display_move)
}

fn activate_study_tree_node(document: &mut LoadedDocument, node_id: usize) -> Result<i32, String> {
    let (path, selected_index, positions, comments) = {
        let tree = document
            .study_tree
            .as_ref()
            .ok_or_else(|| "the loaded document has no SGF game tree".to_owned())?;

        let path = tree
            .path_through(node_id)
            .ok_or_else(|| format!("SGF tree node {node_id} does not exist"))?;

        let selected_index = path
            .iter()
            .position(|candidate| *candidate == node_id)
            .ok_or_else(|| "selected SGF node is not on its own replay path".to_owned())?;

        let positions = path
            .iter()
            .map(|id| tree.nodes[*id].position.clone())
            .collect::<Vec<_>>();

        let comments = path
            .iter()
            .map(|id| tree.nodes[*id].comment.clone())
            .collect::<Vec<_>>();

        (path, selected_index, positions, comments)
    };

    document.positions = positions;
    document.source_comments = comments;

    document
        .study_tree
        .as_mut()
        .expect("Study tree was checked above")
        .active_path = path;

    i32::try_from(selected_index)
        .map_err(|_| "selected SGF move is too large for the Qt interface".to_owned())
}

fn study_document_state_from_collection(
    collection: &Collection,
    path: &Path,
    bytes: &[u8],
) -> Result<StudyDocumentState, String> {
    let metadata = StudyDocumentMetadata::from_collection(collection).map_err(|error| {
        format!(
            "reading Bermuda Study metadata from {}: {error}",
            path.display()
        )
    })?;

    match metadata {
        Some(metadata) => {
            /*
             * Bermuda owns and updates Study documents only inside its
             * Study Library. A Study SGF copied/exported elsewhere is an
             * external source and must itself remain untouched.
             */
            let library_path = study_library_path_matches(path).then(|| path.to_path_buf());

            Ok(StudyDocumentState {
                metadata,
                collection: Some(collection.clone()),
                revision: library_path.as_ref().map(|_| bermuda::study_file::Revision::of(bytes)),
                sync_warning: None,
                library_path,
                history: StudyEditHistory::default(),
            })
        }

        None => Ok(StudyDocumentState {
            metadata: StudyDocumentMetadata::new(StudyOrigin::ExternalSgf {
                path: path.to_string_lossy().into_owned(),
            }),
            collection: Some(collection.clone()),
            library_path: None,
            revision: None,
            sync_warning: None,
            history: StudyEditHistory::default(),
        }),
    }
}

fn study_library_path_matches(path: &Path) -> bool {
    let Ok(root) = study_library_root() else {
        return false;
    };

    let Ok(canonical_root) = fs::canonicalize(root) else {
        return false;
    };

    let Ok(canonical_path) = fs::canonicalize(path) else {
        return false;
    };

    canonical_path.parent() == Some(canonical_root.as_path())
}

fn document_uses_study_library_path(document: Option<&LoadedDocument>, target: &Path) -> bool {
    document
        .and_then(|document| document.study.library_path.as_deref())
        .and_then(|path| fs::canonicalize(path).ok())
        .is_some_and(|path| path == target)
}

fn delete_study_library_document_path(
    app: &mut BermudaAppRust,
    requested: &Path,
) -> Result<(), String> {
    delete_study_library_document_in_root(app, requested, &study_library_root()?)
}

fn delete_study_library_document_in_root(
    app: &mut BermudaAppRust,
    requested: &Path,
    root: &Path,
) -> Result<(), String> {
    let canonical_root = fs::canonicalize(&root)
        .map_err(|error| format!("opening Study Library {}: {error}", root.display()))?;
    let target = fs::canonicalize(requested)
        .map_err(|error| format!("opening Study document {}: {error}", requested.display()))?;

    if target.parent() != Some(canonical_root.as_path()) {
        return Err("refusing to delete a file outside the Study Library".to_owned());
    }

    let bytes = fs::read(&target)
        .map_err(|error| format!("reading Study document {}: {error}", target.display()))?;
    let collection = parse_collection(&bytes)
        .map_err(|error| format!("parsing Study document {}: {error}", target.display()))?;

    let is_study_document = StudyDocumentMetadata::from_collection(&collection)
        .map_err(|error| {
            format!(
                "reading Bermuda Study metadata from {}: {error}",
                target.display()
            )
        })?
        .is_some();

    if !is_study_document {
        return Err("refusing to delete a file without Bermuda Study metadata".to_owned());
    }

    // Resolve references before unlinking: canonicalize cannot resolve the file
    // afterwards. Include parked/search/played copies so restoring one cannot
    // silently recreate the deleted library entry.
    let mut documents = Vec::new();
    documents.extend(app.loaded_document.iter_mut());
    documents.extend(app.played_game_document.iter_mut());
    if let Some(source) = app.search_source_snapshot.as_mut() {
        documents.push(&mut source.document);
    }
    if let Some(snapshot) = app.workspace_snapshot.as_mut() {
        documents.extend(snapshot.document.iter_mut());
        if let Some(source) = snapshot.search_source_snapshot.as_mut() {
            documents.push(&mut source.document);
        }
    }
    let matching: Vec<_> = documents.into_iter()
        .filter(|document| document_uses_study_library_path(Some(document), &target))
        .collect();

    // Do not change any in-memory state if deletion fails.
    fs::remove_file(&target)
        .map_err(|error| format!("deleting Study document {}: {error}", target.display()))?;
    for document in matching {
        document.study.library_path = None;
        document.study.revision = None;
    }
    Ok(())
}

fn study_library_catalogue_json() -> Result<String, String> {
    let root = study_library_root()?;

    if !root.exists() {
        return Ok("[]".to_owned());
    }

    let directory = fs::read_dir(&root)
        .map_err(|error| format!("reading Study Library {}: {error}", root.display()))?;

    let mut entries = Vec::new();

    for item in directory {
        let entry = match item {
            Ok(entry) => entry,
            Err(_) => continue,
        };

        let path = entry.path();

        let is_sgf = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.eq_ignore_ascii_case("sgf"))
            .unwrap_or(false);

        if !is_sgf || !path.is_file() {
            continue;
        }

        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(_) => continue,
        };

        let collection = match parse_collection(&bytes) {
            Ok(collection) => collection,
            Err(_) => continue,
        };

        let metadata = match StudyDocumentMetadata::from_collection(&collection) {
            Ok(Some(metadata)) => metadata,
            Ok(None) | Err(_) => continue,
        };

        let record = match extract_main_variation(&collection) {
            Ok(record) => record,
            Err(_) => continue,
        };

        let modified_millis = entry
            .metadata()
            .ok()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
            .and_then(|duration| u64::try_from(duration.as_millis()).ok())
            .unwrap_or(0);

        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Study document")
            .to_owned();

        let black_player = record.metadata.black_player.unwrap_or_default();
        let white_player = record.metadata.white_player.unwrap_or_default();

        let fallback_title = match &metadata.origin {
            StudyOrigin::ProjectGame { game_id, .. } => {
                format!("Game {game_id}")
            }

            StudyOrigin::ExternalSgf { path } => Path::new(path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("External SGF")
                .to_owned(),

            StudyOrigin::Detached { description } => description.clone(),
        };

        let title = match (
            black_player.trim().is_empty(),
            white_player.trim().is_empty(),
        ) {
            (false, false) => format!("{} – {}", black_player.trim(), white_player.trim()),
            (false, true) => black_player.trim().to_owned(),
            (true, false) => white_player.trim().to_owned(),
            (true, true) => fallback_title,
        };

        let origin = match &metadata.origin {
            StudyOrigin::ProjectGame { game_id, .. } => {
                format!("Game database · game {game_id}")
            }

            StudyOrigin::ExternalSgf { path } => {
                let name = Path::new(path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(path.as_str());

                format!("External SGF · {name}")
            }

            StudyOrigin::Detached { description } => description.clone(),
        };

        entries.push((
            modified_millis,
            serde_json::json!({
                "path": path.to_string_lossy(),
                "fileName": file_name,
                "title": title,
                "blackPlayer": black_player,
                "whitePlayer": white_player,
                "date": record.metadata.date.unwrap_or_default(),
                "event": record.metadata.event.unwrap_or_default(),
                "result": record.metadata.result.unwrap_or_default(),
                "annotationCount": metadata.annotations.len(),
                "origin": origin,
                "modifiedMillis": modified_millis,
            }),
        ));
    }

    entries.sort_by(|left, right| right.0.cmp(&left.0));

    let entries = entries
        .into_iter()
        .map(|(_, value)| value)
        .collect::<Vec<_>>();

    serde_json::to_string(&entries)
        .map_err(|error| format!("encoding Study Library catalogue: {error}"))
}

fn study_library_root() -> Result<PathBuf, String> {
    let project_dirs = ProjectDirs::from("org", "Bermuda", "Bermuda")
        .ok_or_else(|| "could not determine the per-user Bermuda data directory".to_owned())?;

    Ok(project_dirs.data_local_dir().join(STUDY_LIBRARY_DIRECTORY))
}

fn new_study_library_path() -> Result<PathBuf, String> {
    let root = study_library_root()?;

    fs::create_dir_all(&root)
        .map_err(|error| format!("creating Study Library {}: {error}", root.display()))?;

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("reading system clock for Study Library: {error}"))?
        .as_nanos();

    let sequence = STUDY_DOCUMENT_SEQUENCE.fetch_add(1, Ordering::Relaxed);

    Ok(root.join(format!("study-{timestamp}-{sequence}.sgf")))
}

fn study_game_record(document: &LoadedDocument) -> Result<GameRecord, String> {
    let initial = document
        .positions
        .first()
        .ok_or_else(|| "the Study document has no position".to_owned())?;

    let board_size = initial.board.size();
    let point_count = u16::from(board_size) * u16::from(board_size);
    let mut setup = Vec::new();

    for point in 0..point_count {
        if let Some(colour) = initial.board.colour_at(point) {
            setup.push(SetupStone::Add { colour, point });
        }
    }

    let mut moves = Vec::with_capacity(document.positions.len().saturating_sub(1));

    for (index, position) in document.positions.iter().enumerate().skip(1) {
        let mv = position
            .last_move
            .ok_or_else(|| format!("Study position {index} has no recorded move"))?;

        moves.push(mv);
    }

    Ok(GameRecord {
        board_size,
        metadata: Metadata {
            black_rank: document.study.collection.as_ref().and_then(|c| c.trees.first()).and_then(|t| t.sequence.first()).and_then(|n| n.first("BR")).map(str::to_owned),
            white_rank: document.study.collection.as_ref().and_then(|c| c.trees.first()).and_then(|t| t.sequence.first()).and_then(|n| n.first("WR")).map(str::to_owned),
            black_player: document.black_player.clone(),
            white_player: document.white_player.clone(),
            date: None,
            event: None,
            result: document.result.clone(),
            komi: document.komi,
            handicap: None,
        },
        setup,
        moves,
    })
}

fn study_collection(document: &LoadedDocument) -> Result<Collection, String> {
    if let Some(collection) = &document.study.collection {
        return Ok(collection.clone());
    }

    let record = study_game_record(document)?;
    let sgf =
        write_game_record_sgf(&record).map_err(|error| format!("creating Study SGF: {error}"))?;

    parse_collection(sgf.as_bytes())
        .map_err(|error| format!("parsing generated Study SGF: {error}"))
}

fn study_history_entry(
    document: &LoadedDocument,
    move_number: i32,
    structural_node: Option<i32>,
) -> Result<StudyHistoryEntry, String> {
    let collection = study_collection(document)?;

    let structural_selection = structural_node
        .and_then(|node_id| usize::try_from(node_id).ok())
        .and_then(|node_id| {
            bermuda::build_study_structure_tree(&collection)
                .ok()?
                .nodes
                .get(node_id)
                .map(|node| node.source.clone())
        });

    let position_index = usize::try_from(move_number).ok();

    let replay_selection = position_index.and_then(|position_index| {
        let tree = document.study_tree.as_ref()?;

        let node_id = tree
            .active_path
            .get(position_index)
            .copied()
            .or_else(|| tree.main_path.get(position_index).copied())?;

        tree.nodes.get(node_id).map(|node| node.source.clone())
    });

    Ok(StudyHistoryEntry {
        collection,
        metadata: document.study.metadata.clone(),
        restructures_tree: false,
        selection: structural_selection.or(replay_selection),
        move_number,
    })
}

fn restore_study_history_entry(
    document: &mut LoadedDocument,
    entry: StudyHistoryEntry,
) -> Result<(i32, i32), String> {
    let library_path = document.study.library_path.clone();

    document.study.metadata = entry.metadata;
    document.study.collection = Some(entry.collection);
    document.study.library_path = library_path;

    let collection = document
        .study
        .collection
        .as_ref()
        .expect("Study history restored its SGF collection");

    let tree = build_study_tree(collection)
        .map_err(|error| format!("rebuilding Study tree from edit history: {error}"))?;

    document.study_tree = Some(tree);

    let structure = bermuda::build_study_structure_tree(collection)
        .map_err(|error| format!("rebuilding structural Study tree from edit history: {error}"))?;

    let selected_structure_node = entry
        .selection
        .as_ref()
        .and_then(|source| structure.node_id_for_source(source));

    let (display_move, structure_node) = if let Some(structure_node) = selected_structure_node {
        let display_move = activate_study_structure_node(document, structure_node)?;

        let structure_node = i32::try_from(structure_node)
            .map_err(|_| "restored SGF node is too large for the Qt interface".to_owned())?;

        (display_move, structure_node)
    } else {
        let position_index = usize::try_from(entry.move_number).map_err(|_| {
            format!(
                "invalid Study move number {} in edit history",
                entry.move_number
            )
        })?;

        let replay_node = document
            .study_tree
            .as_ref()
            .and_then(|tree| tree.main_path.get(position_index).copied())
            .ok_or_else(|| "restored Study position is outside the SGF tree".to_owned())?;

        let display_move = activate_study_tree_node(document, replay_node)?;

        let source = document
            .study_tree
            .as_ref()
            .and_then(|tree| tree.nodes.get(replay_node))
            .map(|node| node.source.clone());

        let structure_node = source
            .as_ref()
            .and_then(|source| structure.node_id_for_source(source))
            .and_then(|node_id| i32::try_from(node_id).ok())
            .unwrap_or(-1);

        (display_move, structure_node)
    };

    persist_study_document(document)?;

    Ok((display_move, structure_node))
}

fn step_study_history(
    document: &mut LoadedDocument,
    move_number: i32,
    structural_node: i32,
    undo: bool,
) -> Result<(i32, i32), String> {
    let previous = document.clone();

    let result = (|| {
        let mut current = study_history_entry(document, move_number, Some(structural_node))?;

        let target = if undo {
            document
                .study
                .history
                .undo
                .pop()
                .ok_or_else(|| "nothing to undo".to_owned())?
        } else {
            document
                .study
                .history
                .redo
                .pop()
                .ok_or_else(|| "nothing to redo".to_owned())?
        };

        current.restructures_tree = target.restructures_tree;
        if target.restructures_tree {
            document.study.history.start_path = None;
        }
        if undo {
            document.study.history.push_redo(current);
        } else {
            document.study.history.push_undo(current);
        }

        let selection = restore_study_history_entry(document, target)?;
        // Undo can remove the starting node. Forget it before a later move
        // can occupy the same child slot, even if the user subsequently redoes.
        if study_start_node(document).is_none() {
            document.study.history.start_path = None;
        }
        Ok(selection)
    })();

    match result {
        Ok(value) => Ok(value),

        Err(error) => {
            *document = previous;
            Err(error)
        }
    }
}

// Commit the in-memory destination only after persistence succeeds.
fn saved_study_copy(document: &LoadedDocument) -> Result<LoadedDocument, String> {
    let mut saved = document.clone();
    persist_study_document(&mut saved)?;
    Ok(saved)
}

fn persist_study_document(document: &mut LoadedDocument) -> Result<(), String> {
    save_study_document(document).map_err(|error| format!("Study not saved: {error}"))
}

fn save_study_document(document: &mut LoadedDocument) -> Result<(), String> {
    let mut collection = study_collection(document)?;

    document
        .study
        .metadata
        .apply_to_collection(&mut collection)
        .map_err(|error| format!("preparing Bermuda Study metadata: {error}"))?;

    let sgf = write_collection_sgf(&collection);

    let first_save = document.study.library_path.is_none();

    let path = match &document.study.library_path {
        Some(path) => path.clone(),
        None => new_study_library_path()?,
    };

    let saved = bermuda::study_file::save(&path, document.study.revision, sgf.as_bytes())
        .map_err(|error| format!("{}: {error:#}", path.display()))?;

    document.study.revision = Some(saved.revision);
    document.study.sync_warning = saved.sync_warning.map(|error| format!(
        "Saved {}, but could not confirm durability after replacement: {error}", path.display()
    ));
    document.study.collection = Some(collection);
    document.study.library_path = Some(path.clone());

    if first_save {
        eprintln!("Saved Study Library document: {}", path.display());
    }

    Ok(())
}

fn study_location(
    document: &LoadedDocument,
    slider_move_number: i32,
) -> Result<(Option<usize>, usize, usize), String> {
    let position_index = usize::try_from(slider_move_number)
        .map_err(|_| format!("invalid Study move number {slider_move_number}"))?;

    if document.positions.get(position_index).is_none() {
        return Err(format!(
            "Study move {slider_move_number} is outside the loaded variation"
        ));
    }

    let node_id = document
        .study_tree
        .as_ref()
        .and_then(|tree| tree.active_path.get(position_index))
        .copied();

    Ok((node_id, position_index, position_index))
}

fn qml_study_point(
    document: &LoadedDocument,
    position_index: usize,
    x: i32,
    y: i32,
) -> Result<u16, String> {
    let position = document
        .positions
        .get(position_index)
        .ok_or_else(|| "Study position is not available".to_owned())?;

    let qml_x = u8::try_from(x).map_err(|_| format!("invalid board coordinate {x},{y}"))?;
    let qml_y = u8::try_from(y).map_err(|_| format!("invalid board coordinate {x},{y}"))?;

    let core_y = qml_y_to_core(position.board.size(), qml_y)?;

    position
        .board
        .point(qml_x, core_y)
        .map_err(|error| error.to_string())
}

fn sgf_node_at_mut<'a>(
    collection: &'a mut Collection,
    location: &StudySourceLocation,
) -> Result<&'a mut Node, String> {
    let mut tree = collection
        .trees
        .first_mut()
        .ok_or_else(|| "Study SGF has no game tree".to_owned())?;

    for &variation_index in &location.variation_path {
        tree = tree.variations.get_mut(variation_index).ok_or_else(|| {
            format!(
                "Study SGF variation path {:?} no longer exists",
                location.variation_path
            )
        })?;
    }

    tree.sequence
        .get_mut(location.sequence_index)
        .ok_or_else(|| {
            format!(
                "Study SGF node {} at variation path {:?} no longer exists",
                location.sequence_index, location.variation_path
            )
        })
}

fn replace_collection_comment(
    collection: &mut Collection,
    source: &StudySourceLocation,
    comment_sources: &[StudySourceLocation],
    text: &str,
) -> Result<(), String> {
    /*
     * One displayed Study comment can be assembled from several SGF
     * comment-only nodes. Collapse those C properties onto the canonical
     * displayed node when the user edits the comment. The SGF nodes
     * themselves remain in place, so unrelated properties are preserved.
     */
    for location in comment_sources {
        if location == source {
            continue;
        }

        sgf_node_at_mut(collection, location)?
            .properties
            .remove("C");
    }

    let node = sgf_node_at_mut(collection, source)?;

    if text.trim().is_empty() {
        node.properties.remove("C");
    } else {
        node.properties
            .insert("C".to_owned(), vec![text.to_owned()]);
    }

    Ok(())
}

fn study_comment_edit_target(
    document: &mut LoadedDocument,
    slider_move_number: i32,
) -> Result<(StudySourceLocation, Vec<StudySourceLocation>), String> {
    let position_index = usize::try_from(slider_move_number)
        .map_err(|_| format!("invalid Study move number {slider_move_number}"))?;

    if document.study_tree.is_none() {
        let collection = study_collection(document)?;
        let tree = build_study_tree(&collection)
            .map_err(|error| format!("building Study tree for editing: {error}"))?;

        if position_index >= tree.main_path.len() {
            return Err(format!(
                "Study move {slider_move_number} is outside the SGF tree"
            ));
        }

        document.study.collection = Some(collection);
        document.study_tree = Some(tree);
    }

    let tree = document
        .study_tree
        .as_ref()
        .ok_or_else(|| "the Study document has no SGF game tree".to_owned())?;

    let node_id = tree
        .active_path
        .get(position_index)
        .copied()
        .or_else(|| tree.main_path.get(position_index).copied())
        .ok_or_else(|| {
            format!("Study move {slider_move_number} is outside the active SGF variation")
        })?;

    let node = tree
        .nodes
        .get(node_id)
        .ok_or_else(|| format!("Study tree node {node_id} does not exist"))?;

    Ok((node.source.clone(), node.comment_sources.clone()))
}

// Child ordinals survive SGF sequence splits and depth-first renumbering
// when adding a continuation. Deletion, promotion and insertion invalidate
// this path in both directions through history.
fn remember_study_start(document: &mut LoadedDocument, source: &StudySourceLocation) -> Result<(), String> {
    let collection = document.study.collection.as_ref().ok_or("Study collection unavailable")?;
    let tree = bermuda::build_study_structure_tree(collection)?;
    let mut id = tree.node_id_for_source(source).ok_or("Missing Study start")?;
    let mut path = Vec::new();
    while let Some(parent) = tree.nodes[id].parent {
        let index = tree.nodes[parent].children.iter().position(|&child| child == id)
            .ok_or("Missing Study child")?;
        path.push(index);
        id = parent;
    }
    path.reverse();
    document.study.history.start_path = Some(path);
    Ok(())
}

fn study_start_node(document: &LoadedDocument) -> Option<i32> {
    let path = document.study.history.start_path.as_ref()?;
    let tree = bermuda::build_study_structure_tree(document.study.collection.as_ref()?).ok()?;
    let mut id = tree.nodes.first()?.id;
    for &index in path {
        id = *tree.nodes.get(id)?.children.get(index)?;
    }
    i32::try_from(id).ok()
}

fn selected_study_source(
    document: &mut LoadedDocument, move_number: i32, selected: i32,
) -> Result<StudySourceLocation, String> {
    let fallback = study_comment_edit_target(document, move_number)?.0;
    if selected < 0 { return Ok(fallback); }
    let collection = document.study.collection.as_ref().ok_or("Study collection unavailable")?;
    let structure = bermuda::build_study_structure_tree(collection).map_err(|e| e.to_string())?;
    structure.nodes.get(selected as usize).map(|n| n.source.clone())
        .ok_or_else(|| "selected SGF node no longer exists".into())
}

fn update_study_comment(
    document: &mut LoadedDocument,
    slider_move_number: i32,
    selected_structure_node: i32,
    text: &str,
) -> Result<(i32, i32), String> {
    let previous = document.clone();
    let history_entry = study_history_entry(&previous, slider_move_number, Some(selected_structure_node))?;

    let result = (|| {
        let source = selected_study_source(document, slider_move_number, selected_structure_node)?;
        let comment_sources = vec![source.clone()];

        let mut collection = document
            .study
            .collection
            .clone()
            .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

        replace_collection_comment(&mut collection, &source, &comment_sources, text)?;

        let tree = build_study_tree(&collection)
            .map_err(|error| format!("rebuilding Study tree after comment edit: {error}"))?;

        let structure = bermuda::build_study_structure_tree(&collection).map_err(|e| e.to_string())?;
        let node_id = structure
            .node_id_for_source(&source)
            .ok_or_else(|| "edited SGF node disappeared while rebuilding Study".to_owned())?;

        document.study.collection = Some(collection);
        document.study_tree = Some(tree);

        let display_move = activate_study_structure_node(document, node_id)?;

        persist_study_document(document)?;

        document.study.history.record_edit(history_entry);

        Ok((display_move, node_id as i32))
    })();

    match result {
        Ok(display_move) => Ok(display_move),

        Err(error) => {
            *document = previous;
            Err(error)
        }
    }
}

fn update_study_delete_from_here(
    document: &mut LoadedDocument,
    slider_move_number: i32,
    selected_structure_node: i32,
) -> Result<(i32, i32), String> {
    let previous = document.clone();
    let history_entry =
        study_history_entry(&previous, slider_move_number, Some(selected_structure_node))?;

    let result = (|| {
        let position_index = usize::try_from(slider_move_number)
            .map_err(|_| format!("invalid Study move number {slider_move_number}"))?;

        if document.study_tree.is_none() {
            let collection = study_collection(document)?;
            let tree = build_study_tree(&collection)
                .map_err(|error| format!("building Study tree for deletion: {error}"))?;

            document.study.collection = Some(collection);
            document.study_tree = Some(tree);
        }

        let structure = {
            let collection = document
                .study
                .collection
                .as_ref()
                .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

            bermuda::build_study_structure_tree(collection)
                .map_err(|error| format!("building structural Study tree for deletion: {error}"))?
        };

        let selected_id = usize::try_from(selected_structure_node)
            .ok()
            .filter(|id| *id < structure.nodes.len())
            .or_else(|| {
                let replay = document.study_tree.as_ref()?;
                let replay_id = replay
                    .active_path
                    .get(position_index)
                    .copied()
                    .or_else(|| replay.main_path.get(position_index).copied())?;
                let source = &replay.nodes.get(replay_id)?.source;
                structure.node_id_for_source(source)
            })
            .ok_or_else(|| "the current Study position has no structural SGF node".to_owned())?;

        let source = structure.nodes[selected_id].source.clone();

        let mut collection = document
            .study
            .collection
            .clone()
            .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

        let selected_source = bermuda::delete_study_from_source(&mut collection, &source)?;

        let tree = build_study_tree(&collection)
            .map_err(|error| format!("rebuilding Study tree after deletion: {error}"))?;

        let new_structure = bermuda::build_study_structure_tree(&collection)
            .map_err(|error| format!("rebuilding structural Study tree after deletion: {error}"))?;

        let selected_id = new_structure
            .node_id_for_source(&selected_source)
            .ok_or_else(|| "the node before the deleted Study branch disappeared".to_owned())?;

        document.study.collection = Some(collection);
        document.study_tree = Some(tree);

        let display_move = activate_study_structure_node(document, selected_id)?;

        persist_study_document(document)?;
        document.study.history.record_tree_edit(history_entry);

        let selected_id = i32::try_from(selected_id)
            .map_err(|_| "selected SGF node is too large for the Qt interface".to_owned())?;

        Ok((display_move, selected_id))
    })();

    match result {
        Ok(value) => Ok(value),
        Err(error) => {
            *document = previous;
            Err(error)
        }
    }
}

fn update_study_main_variation(
    document: &mut LoadedDocument,
    slider_move_number: i32,
    selected_structure_node: i32,
) -> Result<(i32, i32), String> {
    let previous = document.clone();
    let history_entry =
        study_history_entry(&previous, slider_move_number, Some(selected_structure_node))?;

    let result = (|| {
        let position_index = usize::try_from(slider_move_number)
            .map_err(|_| format!("invalid Study move number {slider_move_number}"))?;

        if document.study_tree.is_none() {
            let collection = study_collection(document)?;
            let tree = build_study_tree(&collection)
                .map_err(|error| format!("building Study tree for variation promotion: {error}"))?;

            document.study.collection = Some(collection);
            document.study_tree = Some(tree);
        }

        let structure = {
            let collection = document
                .study
                .collection
                .as_ref()
                .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

            bermuda::build_study_structure_tree(collection).map_err(|error| {
                format!("building structural Study tree for variation promotion: {error}")
            })?
        };

        let selected_id = usize::try_from(selected_structure_node)
            .ok()
            .filter(|id| *id < structure.nodes.len())
            .or_else(|| {
                let replay = document.study_tree.as_ref()?;
                let replay_id = replay
                    .active_path
                    .get(position_index)
                    .copied()
                    .or_else(|| replay.main_path.get(position_index).copied())?;
                let source = &replay.nodes.get(replay_id)?.source;
                structure.node_id_for_source(source)
            })
            .ok_or_else(|| "the current Study position has no structural SGF node".to_owned())?;

        let source = structure.nodes[selected_id].source.clone();

        let mut collection = document
            .study
            .collection
            .clone()
            .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

        let selected_source = bermuda::promote_study_variation(&mut collection, &source)?;

        let tree = build_study_tree(&collection)
            .map_err(|error| format!("rebuilding Study tree after variation promotion: {error}"))?;

        let new_structure = bermuda::build_study_structure_tree(&collection).map_err(|error| {
            format!("rebuilding structural Study tree after variation promotion: {error}")
        })?;

        let selected_id = new_structure
            .node_id_for_source(&selected_source)
            .ok_or_else(|| "promoted Study variation disappeared while rebuilding".to_owned())?;

        document.study.collection = Some(collection);
        document.study_tree = Some(tree);

        let display_move = activate_study_structure_node(document, selected_id)?;

        persist_study_document(document)?;
        document.study.history.record_tree_edit(history_entry);

        let selected_id = i32::try_from(selected_id)
            .map_err(|_| "selected SGF node is too large for the Qt interface".to_owned())?;

        Ok((display_move, selected_id))
    })();

    match result {
        Ok(value) => Ok(value),

        Err(error) => {
            *document = previous;
            Err(error)
        }
    }
}

fn update_study_node_insertion(
    document: &mut LoadedDocument,
    slider_move_number: i32,
    selected_structure_node: i32,
) -> Result<(i32, i32), String> {
    let previous = document.clone();
    let history_entry =
        study_history_entry(&previous, slider_move_number, Some(selected_structure_node))?;

    let result = (|| {
        let position_index = usize::try_from(slider_move_number)
            .map_err(|_| format!("invalid Study move number {slider_move_number}"))?;

        if document.study_tree.is_none() {
            let collection = study_collection(document)?;
            let tree = build_study_tree(&collection)
                .map_err(|error| format!("building Study tree for node insertion: {error}"))?;

            document.study.collection = Some(collection);
            document.study_tree = Some(tree);
        }

        let structure = {
            let collection = document
                .study
                .collection
                .as_ref()
                .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

            bermuda::build_study_structure_tree(collection)
                .map_err(|error| format!("building structural Study tree for editing: {error}"))?
        };

        let selected_id = usize::try_from(selected_structure_node)
            .ok()
            .filter(|id| *id < structure.nodes.len())
            .or_else(|| {
                let replay = document.study_tree.as_ref()?;
                let replay_id = replay
                    .active_path
                    .get(position_index)
                    .copied()
                    .or_else(|| replay.main_path.get(position_index).copied())?;
                let source = &replay.nodes.get(replay_id)?.source;
                structure.node_id_for_source(source)
            })
            .ok_or_else(|| "the current Study position has no structural SGF node".to_owned())?;

        let source = structure.nodes[selected_id].source.clone();

        let mut collection = document
            .study
            .collection
            .clone()
            .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

        let inserted_source = bermuda::insert_study_node_after_source(&mut collection, &source)?;

        let tree = build_study_tree(&collection)
            .map_err(|error| format!("rebuilding Study tree after node insertion: {error}"))?;

        let new_structure = bermuda::build_study_structure_tree(&collection).map_err(|error| {
            format!("rebuilding structural Study tree after insertion: {error}")
        })?;

        let inserted_id = new_structure
            .node_id_for_source(&inserted_source)
            .ok_or_else(|| "inserted SGF node disappeared while rebuilding Study".to_owned())?;

        document.study.collection = Some(collection);
        document.study_tree = Some(tree);

        let display_move = activate_study_structure_node(document, inserted_id)?;

        persist_study_document(document)?;

        document.study.history.record_tree_edit(history_entry);

        let inserted_id = i32::try_from(inserted_id)
            .map_err(|_| "inserted SGF node is too large for the Qt interface".to_owned())?;

        Ok((display_move, inserted_id))
    })();

    match result {
        Ok(value) => Ok(value),

        Err(error) => {
            *document = previous;
            Err(error)
        }
    }
}

// Preview and Study must use exactly the same prefix, even at step zero.
fn review_line(engine: &[AnalysisVertex], steps: i32, manual: &str) -> Result<Vec<AnalysisVertex>, String> {
    let prefix = engine.get(..steps as usize).ok_or("Invalid preview step")?;
    let moves: Vec<AnalysisVertex> = serde_json::from_str(manual).map_err(|e| e.to_string())?;
    Ok(prefix.iter().copied().chain(moves).collect())
}

fn review_preview(
    mut board: Board, mut colour: Colour, vertices: &[AnalysisVertex], steps: usize,
) -> Result<serde_json::Value, String> {
    let mut last = None;
    let mut numbered: Vec<(u16, usize)> = Vec::new();
    for (index, vertex) in vertices.iter().enumerate() {
        let point = analysis_vertex_on_board(&board, *vertex)?;
        let captured = board.play(Move { colour, point }).map_err(|e| format!("Cannot preview continuation: {e}"))?;
        numbered.retain(|(p, _)| !captured.contains(p));
        if let Some(p) = point { numbered.push((p, index + 1)); }
        colour = colour.opponent();
        last = point;
    }
    let size = u16::from(board.size());
    let stones: serde_json::Value = serde_json::from_str(&board_stones_json(&board).to_string()).map_err(|e| e.to_string())?;
    let labels: Vec<_> = numbered.iter().map(|(p, number)| serde_json::json!({
        "x": p % size, "y": core_y_to_qml(size, p / size),
        "type": "label", "text": if *number > steps {
            format!("M{}", number - steps)
        } else { number.to_string() }
    })).collect();
    Ok(serde_json::json!({"stones": stones, "markup": labels,
        "lastX": last.map(|p| (p % size) as i32).unwrap_or(-1),
        "lastY": last.map(|p| core_y_to_qml(size, p / size) as i32).unwrap_or(-1),
        "step": steps, "nextPlayer": colour}))
}

// KataGo coordinates count from the bottom; Bermuda storage and QML count
// from the top. Use the same checked conversion for preview and Study edits.
fn analysis_vertex_on_board(board: &Board, vertex: AnalysisVertex) -> Result<Option<u16>, String> {
    match vertex {
        AnalysisVertex::Pass => Ok(None),
        AnalysisVertex::Point(point) => {
            if point.x >= board.size() || point.y >= board.size() {
                return Err("KataGo candidate lies outside the board".into());
            }
            board.point(point.x, board.size() - 1 - point.y)
                .map(Some).map_err(|error| error.to_string())
        }
    }
}

// Build the entire line in a copy: an illegal later move cannot leave a partial edit.
fn save_review_line(
    mut document: LoadedDocument,
    turn: i32,
    player: Colour,
    vertices: &[AnalysisVertex],
) -> Result<(LoadedDocument, i32), String> {
    let history = study_history_entry(&document, turn, None)?;
    let source = study_comment_edit_target(&mut document, turn)?.0;
    remember_study_start(&mut document, &source)?;
    let mut collection = document.study.collection.clone().ok_or("Study collection unavailable")?;
    let end = insert_analysis_continuation(&mut collection, &source, player, vertices)?;
    let tree = build_study_tree(&collection).map_err(|e| e.to_string())?;
    let node = tree.node_id_for_source(&end).ok_or("Saved continuation disappeared")?;
    document.study.collection = Some(collection);
    document.study_tree = Some(tree);
    let display_move = activate_study_tree_node(&mut document, node)?;
    persist_study_document(&mut document)?;
    document.study.history.record_edit(history);
    Ok((document, display_move))
}

fn insert_analysis_continuation(
    collection: &mut Collection, source: &StudySourceLocation, mut colour: Colour,
    vertices: &[AnalysisVertex],
) -> Result<StudySourceLocation, String> {
    if vertices.is_empty() { return Err("Empty continuation".into()); }
    let mut edited = collection.clone();
    let mut current = source.clone();
    for vertex in vertices {
        let position = bermuda::study_position_at_source(&edited, &current)?;
        let point = analysis_vertex_on_board(&position.board, *vertex)?;
        current = bermuda::branch_study_move_after_source(&mut edited, &current, Move { colour, point })?.source;
        colour = colour.opponent();
    }
    *collection = edited;
    Ok(current)
}

fn update_study_move(
    document: &mut LoadedDocument,
    slider_move_number: i32,
    selected_structure_node: i32,
    chosen_colour: &str,
    qml_point: Option<(i32, i32)>,
) -> Result<i32, String> {
    let previous = document.clone();
    let history_entry = study_history_entry(&previous, slider_move_number, Some(selected_structure_node))?;

    let result = (|| {
        let source = selected_study_source(document, slider_move_number, selected_structure_node)?;
        let mut collection = document.study.collection.clone().ok_or("Study collection unavailable")?;
        let position = bermuda::study_position_at_source(&collection, &source)?;
        let colour = match chosen_colour {
            "black" => Colour::Black,
            "white" => Colour::White,
            "auto" => position.occurrence.side_to_move,
            _ => return Err("unknown Study move colour".into()),
        };
        let point = match qml_point {
            None => None,
            Some((x, y)) => {
                let x = u8::try_from(x).map_err(|_| "invalid x coordinate")?;
                let y = u8::try_from(y).map_err(|_| "invalid y coordinate")?;
                let y = qml_y_to_core(position.board.size(), y)?;
                Some(position.board.point(x, y).map_err(|e| e.to_string())?)
            }
        };
        let mv = Move { colour, point };

        let insertion = bermuda::branch_study_move_after_source(&mut collection, &source, mv)?;

        let tree = build_study_tree(&collection)
            .map_err(|error| format!("rebuilding Study tree after move edit: {error}"))?;

        let new_node_id = tree.node_id_for_source(&insertion.source).ok_or_else(|| {
            "inserted SGF continuation disappeared while rebuilding Study".to_owned()
        })?;

        document.study.collection = Some(collection);
        document.study_tree = Some(tree);

        let display_move = activate_study_tree_node(document, new_node_id)?;

        if insertion.inserted {
            persist_study_document(document)?;
            document.study.history.record_edit(history_entry);
        }

        Ok(display_move)
    })();

    match result {
        Ok(display_move) => Ok(display_move),

        Err(error) => {
            *document = previous;
            Err(error)
        }
    }
}

fn study_tree_has_continuation(tree: &StudyTree, position_index: usize) -> bool {
    let node_id = tree
        .active_path
        .get(position_index)
        .copied()
        .or_else(|| tree.main_path.get(position_index).copied());

    node_id
        .and_then(|node_id| tree.nodes.get(node_id))
        .is_some_and(|node| !node.children.is_empty())
}

fn update_study_branch(
    document: &mut LoadedDocument,
    slider_move_number: i32,
    qml_point: Option<(i32, i32)>,
) -> Result<i32, String> {
    let previous = document.clone();
    let history_entry = study_history_entry(&previous, slider_move_number, None)?;

    let result = (|| {
        let position_index = usize::try_from(slider_move_number)
            .map_err(|_| format!("invalid Study move number {slider_move_number}"))?;

        /*
         * Database games do not carry an SGF Study tree while merely being
         * browsed. The first structural Study operation promotes the
         * displayed game into an in-memory SGF collection/tree.
         */
        if document.study_tree.is_none() {
            let collection = study_collection(document)?;
            let tree = build_study_tree(&collection)
                .map_err(|error| format!("building Study tree for editing: {error}"))?;

            document.study.collection = Some(collection);
            document.study_tree = Some(tree);
        }

        let (node_id, colour, point) = {
            let tree = document
                .study_tree
                .as_ref()
                .ok_or_else(|| "the Study document has no SGF game tree".to_owned())?;

            let node_id = tree
                .active_path
                .get(position_index)
                .copied()
                .or_else(|| tree.main_path.get(position_index).copied())
                .ok_or_else(|| {
                    format!("Study move {slider_move_number} is outside the active SGF variation")
                })?;

            let node = tree
                .nodes
                .get(node_id)
                .ok_or_else(|| format!("Study tree node {node_id} does not exist"))?;

            if node.children.is_empty() {
                return Err(
                    "the selected Study position has no continuation to branch from; ".to_owned()
                        + "use Add move instead",
                );
            }

            let point = match qml_point {
                None => None,

                Some((x, y)) => {
                    let qml_x =
                        u8::try_from(x).map_err(|_| format!("invalid board coordinate {x},{y}"))?;
                    let qml_y =
                        u8::try_from(y).map_err(|_| format!("invalid board coordinate {x},{y}"))?;

                    let board_size = node.position.board.size();
                    let core_y = qml_y_to_core(board_size, qml_y)?;

                    Some(
                        node.position
                            .board
                            .point(qml_x, core_y)
                            .map_err(|error| error.to_string())?,
                    )
                }
            };

            (node_id, node.position.occurrence.side_to_move, point)
        };

        let mv = Move { colour, point };

        let mut collection = document
            .study
            .collection
            .clone()
            .ok_or_else(|| "Study SGF collection is unavailable".to_owned())?;

        let insertion = {
            let tree = document
                .study_tree
                .as_ref()
                .expect("Study tree was created above");

            bermuda::branch_study_move(&mut collection, tree, node_id, mv)?
        };

        /*
         * Collection remains the editable source of truth. Rebuild the
         * displayed Study tree after every structural operation.
         */
        let tree = build_study_tree(&collection)
            .map_err(|error| format!("rebuilding Study tree after branch edit: {error}"))?;

        let new_node_id = tree.node_id_for_source(&insertion.source).ok_or_else(|| {
            "inserted SGF continuation disappeared while rebuilding Study".to_owned()
        })?;

        document.study.collection = Some(collection);
        document.study_tree = Some(tree);

        let display_move = activate_study_tree_node(document, new_node_id)?;

        if insertion.inserted {
            persist_study_document(document)?;
            document.study.history.record_edit(history_entry);
        }

        Ok(display_move)
    })();

    match result {
        Ok(display_move) => Ok(display_move),

        Err(error) => {
            *document = previous;
            Err(error)
        }
    }
}

fn study_annotation_kind(tool: &str, text: &str) -> Result<StudyAnnotationKind, String> {
    match tool {
        "cross" => Ok(StudyAnnotationKind::Cross),
        "triangle" => Ok(StudyAnnotationKind::Triangle),
        "circle" => Ok(StudyAnnotationKind::Circle),
        "square" => Ok(StudyAnnotationKind::Square),
        "letter" => Ok(StudyAnnotationKind::Letter),

        "number" => {
            let move_number = text
                .parse::<u32>()
                .map_err(|_| format!("invalid Study move-number label {text:?}"))?;

            Ok(StudyAnnotationKind::MoveNumber { move_number })
        }

        "label" => {
            let text = text.trim();

            if text.is_empty() {
                return Err("Study label must not be empty".to_owned());
            }

            Ok(StudyAnnotationKind::Label {
                text: text.to_owned(),
            })
        }

        other => Err(format!("unknown Study annotation tool {other:?}")),
    }
}

fn update_study_annotation(
    document: &mut LoadedDocument,
    slider_move_number: i32,
    x: i32,
    y: i32,
    tool: &str,
    text: &str,
) -> Result<(), String> {
    let (node_id, move_number, position_index) = study_location(document, slider_move_number)?;

    let point = qml_study_point(document, position_index, x, y)?;

    /*
     * Markup that came from the source SGF is evidence belonging to that
     * source document.  Study annotations may coexist with the source
     * analysis, but must not replace or obscure an existing source mark at
     * the same point.
     */
    if let (Some(tree), Some(node_id)) = (&document.study_tree, node_id)
        && let Some(node) = tree.nodes.get(node_id)
        && node.markup.iter().any(|mark| mark.point == point)
    {
        return Err("source SGF markup at this point is read-only".to_owned());
    }

    let kind = study_annotation_kind(tool, text)?;

    let previous = document.clone();
    let history_entry = study_history_entry(&previous, slider_move_number, None)?;

    document
        .study
        .metadata
        .set_annotation(node_id, move_number, point, kind);

    if let Err(error) = persist_study_document(document) {
        *document = previous;
        return Err(error);
    }

    document.study.history.record_edit(history_entry);

    Ok(())
}

fn looks_like_study_letter(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_uppercase())
}

fn study_letter(mut index: usize) -> String {
    index += 1;
    let mut characters = Vec::new();

    while index > 0 {
        index -= 1;
        characters.push((b'A' + (index % 26) as u8) as char);
        index /= 26;
    }

    characters.iter().rev().collect()
}

fn render_study_board_markup_json(document: &LoadedDocument, slider_move_number: i32) -> String {
    let Ok((node_id, move_number, position_index)) = study_location(document, slider_move_number)
    else {
        return "[]".to_owned();
    };

    let Some(position) = document.positions.get(position_index) else {
        return "[]".to_owned();
    };

    let board_size = u16::from(position.board.size());

    let source_json = match node_id {
        Some(node_id) => i32::try_from(node_id)
            .ok()
            .map(|node_id| study_markup_json(document.study_tree.as_ref(), node_id))
            .unwrap_or_else(|| "[]".to_owned()),

        None => "[]".to_owned(),
    };

    let mut rendered =
        serde_json::from_str::<Vec<serde_json::Value>>(&source_json).unwrap_or_default();

    let mut reserved_labels = HashSet::new();

    if let (Some(tree), Some(node_id)) = (&document.study_tree, node_id)
        && let Some(node) = tree.nodes.get(node_id)
    {
        for mark in &node.markup {
            if let StudyMarkupKind::Label(text) = &mark.kind
                && looks_like_study_letter(text)
            {
                reserved_labels.insert(text.clone());
            }
        }
    }

    for annotation in document.study.metadata.annotations_at(node_id, move_number) {
        if let StudyAnnotationKind::Label { text } = &annotation.kind
            && looks_like_study_letter(text)
        {
            reserved_labels.insert(text.clone());
        }
    }

    let mut letter_index = 0usize;

    for annotation in document.study.metadata.annotations_at(node_id, move_number) {
        let x = annotation.point % board_size;
        let core_y = annotation.point / board_size;
        let y = core_y_to_qml(board_size, core_y);

        let value = match &annotation.kind {
            StudyAnnotationKind::Cross => serde_json::json!({
                "type": "cross",
                "x": x,
                "y": y,
            }),

            StudyAnnotationKind::Triangle => serde_json::json!({
                "type": "triangle",
                "x": x,
                "y": y,
            }),

            StudyAnnotationKind::Circle => serde_json::json!({
                "type": "circle",
                "x": x,
                "y": y,
            }),

            StudyAnnotationKind::Square => serde_json::json!({
                "type": "square",
                "x": x,
                "y": y,
            }),

            StudyAnnotationKind::MoveNumber { move_number } => serde_json::json!({
                "type": "label",
                "x": x,
                "y": y,
                "text": move_number.to_string(),
            }),

            StudyAnnotationKind::Label { text } => serde_json::json!({
                "type": "label",
                "x": x,
                "y": y,
                "text": text,
            }),

            StudyAnnotationKind::Letter => {
                let text = loop {
                    let candidate = study_letter(letter_index);
                    letter_index += 1;

                    if reserved_labels.insert(candidate.clone()) {
                        break candidate;
                    }
                };

                serde_json::json!({
                    "type": "label",
                    "x": x,
                    "y": y,
                    "text": text,
                })
            }
        };

        rendered.push(value);
    }

    serde_json::to_string(&rendered).unwrap_or_else(|_| "[]".to_owned())
}

fn load_game_document(project_path: &str, game_id: i64) -> Result<LoadedDocument, String> {
    let project = ProjectManager::new()
        .open(Path::new(project_path))
        .map_err(|error| error.to_string())?;

    /*
     * Board positions come from the canonical game record, while metadata
     * comes from the catalogue's preferred source metadata.  A canonical
     * game can have several source records, so the move file is not the
     * authoritative source for the metadata Bermuda presents to the user.
     */
    let catalogue = project.catalogue().map_err(|error| error.to_string())?;
    let game = catalogue.get(game_id).map_err(|error| error.to_string())?;

    let store = project.game_store().map_err(|error| error.to_string())?;
    let original_sgf_path = store.original_sgf_path(game_id).map_err(|error| error.to_string())?
        .map(|path| path.to_string_lossy().into_owned());

    let mut record = store.load(game_id).map_err(|error| format!("{error:#}"))?;
    record.metadata.black_player = game.black_player.clone();
    record.metadata.white_player = game.white_player.clone();
    record.metadata.black_rank = game.black_rank.clone();
    record.metadata.white_rank = game.white_rank.clone();
    record.metadata.date = game.game_date.clone();
    record.metadata.event = game.event.clone();
    record.metadata.result = game.result.clone();
    record.metadata.komi = game.komi;
    let positions = replay_positions(&record).map_err(|error| error.to_string())?;
    // Retain source metadata when this database game becomes a saved study.
    let sgf = write_game_record_sgf(&record).map_err(|error| error.to_string())?;
    let collection = parse_collection(sgf.as_bytes()).map_err(|error| error.to_string())?;
    // The visible structural tree and its replay/navigation tree must be
    // available together, before any edit or save promotes this to a study.
    let study_tree = build_study_tree(&collection).map_err(|error| error.to_string())?;

    Ok(LoadedDocument {
        description: format!("game {game_id}"),
        original_sgf_path,
        positions,
        source_comments: Vec::new(),
        study_tree: Some(study_tree),
        study: StudyDocumentState {
            collection: Some(collection),
            ..StudyDocumentState::new(StudyOrigin::ProjectGame {
                project_path: project_path.to_owned(),
                game_id,
            })
        },
        editable: false,
        playable: false,
        finished: false,
        result: game.result,
        black_player: game.black_player,
        white_player: game.white_player,
        komi: game.komi,
        played_source_locator: None,
    })
}

fn load_sgf_document(sgf_path: &str) -> Result<LoadedDocument, String> {
    let path = Path::new(sgf_path);

    let bytes = fs::read(path).map_err(|error| format!("reading {}: {error}", path.display()))?;

    let collection =
        parse_collection(&bytes).map_err(|error| format!("parsing {}: {error}", path.display()))?;

    let study = study_document_state_from_collection(&collection, path, &bytes)?;
    let original_sgf_path = match &study.metadata.origin {
        StudyOrigin::ExternalSgf { path } => Some(path.clone()),
        StudyOrigin::Detached { .. } if study.library_path.is_none() =>
            Some(path.to_string_lossy().into_owned()),
        StudyOrigin::ProjectGame { .. } | StudyOrigin::Detached { .. } => None,
    };

    let source_comments = main_variation_comments(&collection);

    let study_tree = build_study_tree(&collection).map_err(|error| {
        format!(
            "building the Study game tree from {}: {error}",
            path.display()
        )
    })?;

    let record = extract_main_variation(&collection).map_err(|error| {
        format!(
            "extracting the main variation from {}: {error}",
            path.display()
        )
    })?;

    let positions = replay_positions(&record)
        .map_err(|error| format!("replaying {}: {error}", path.display()))?;

    if study_tree.main_path.len() != positions.len() {
        return Err(format!(
            "Study tree for {} has {} main-line positions, but replay has {}",
            path.display(),
            study_tree.main_path.len(),
            positions.len(),
        ));
    }

    Ok(LoadedDocument {
        description: format!("SGF {}", path.display()),
        original_sgf_path,
        positions,
        source_comments,
        study_tree: Some(study_tree),
        study,
        editable: false,
        playable: false,
        finished: false,
        result: record.metadata.result.clone(),
        black_player: record.metadata.black_player.clone(),
        white_player: record.metadata.white_player.clone(),
        komi: record.metadata.komi,
        played_source_locator: None,
    })
}

fn load_joseki_study_document(sgf_path: &str, node_id: &str) -> Result<LoadedDocument, String> {
    let mut document = load_sgf_document(sgf_path)?;

    let description = format!("OGS Joseki Explorer · position {node_id}");

    document.description = description.clone();
    document.study.metadata = StudyDocumentMetadata::new(StudyOrigin::Detached { description });
    document.study.library_path = None;
    document.study.revision = None;

    Ok(document)
}

fn new_position_document(board_size: i32) -> Result<LoadedDocument, String> {
    let board_size =
        u8::try_from(board_size).map_err(|_| format!("invalid board size {board_size}"))?;

    let board = Board::new(board_size).map_err(|error| error.to_string())?;

    Ok(LoadedDocument {
        description: "untitled position".to_owned(),
        original_sgf_path: None,
        positions: vec![editable_position_state(board)],
        source_comments: Vec::new(),
        study_tree: None,
        study: StudyDocumentState::new(StudyOrigin::Detached {
            description: "untitled position".to_owned(),
        }),
        editable: true,
        playable: false,
        finished: false,
        result: None,
        black_player: None,
        white_player: None,
        komi: None,
        played_source_locator: None,
    })
}

fn new_game_document(
    board_size: i32,
    black_player: Option<String>,
    white_player: Option<String>,
    komi: f32,
) -> Result<LoadedDocument, String> {
    let board_size =
        u8::try_from(board_size).map_err(|_| format!("invalid board size {board_size}"))?;

    let board = Board::new(board_size).map_err(|error| error.to_string())?;

    Ok(LoadedDocument {
        description: "untitled game".to_owned(),
        original_sgf_path: None,
        positions: vec![editable_position_state(board)],
        source_comments: Vec::new(),
        study_tree: None,
        study: StudyDocumentState::new(StudyOrigin::Detached {
            description: "untitled game".to_owned(),
        }),
        editable: false,
        playable: true,
        finished: false,
        result: None,
        black_player,
        white_player,
        komi: Some(komi),
        played_source_locator: Some(new_played_source_locator()),
    })
}

fn optional_player_name(name: &str) -> Option<String> {
    let name = name.trim();

    if name.is_empty() {
        None
    } else {
        Some(name.to_owned())
    }
}

fn editable_position_state(board: Board) -> PositionState {
    let side_to_move = Colour::Black;

    let occurrence = PositionOccurrence {
        move_number: 0,
        side_to_move,
        ko_point: board.ko_point(),
        fingerprint: position_fingerprint(&board, side_to_move),
    };

    PositionState {
        board,
        occurrence,
        last_move: None,
    }
}

fn new_played_source_locator() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();

    let sequence = PLAYED_GAME_LOCATOR_SEQUENCE.fetch_add(1, Ordering::Relaxed);

    format!("played:{nanos}:{}:{sequence}", std::process::id())
}

fn katago_environment_path(variable: &str) -> Result<Option<PathBuf>, String> {
    let Some(value) = env::var_os(variable) else {
        return Ok(None);
    };

    if value.is_empty() {
        return Err(format!("{variable} is empty"));
    }

    Ok(Some(PathBuf::from(value)))
}

fn validate_katago_file(path: PathBuf, source: &str) -> Result<PathBuf, String> {
    if !path.is_file() {
        return Err(format!("{source} does not name a file: {}", path.display()));
    }

    Ok(path)
}

fn katago_executable_path(saved_value: &QString) -> Result<PathBuf, String> {
    if let Some(path) = katago_environment_path("BERMUDA_KATAGO_EXECUTABLE")? {
        return validate_katago_file(path, "BERMUDA_KATAGO_EXECUTABLE");
    }

    let saved = saved_value.to_string();

    if saved.trim().is_empty() {
        /*
         * A bare command name is intentional here.  Process startup will
         * resolve it through PATH in the normal platform-specific way.
         */
        return Ok(PathBuf::from("katago"));
    }

    let path = PathBuf::from(saved.trim());
    if path.components().count() == 1 && !path.is_absolute() {
        return Ok(path);
    }
    validate_katago_file(path, "saved KataGo executable")
}

/// A remote engine's program, as saved: it must be chosen, and the
/// BERMUDA_KATAGO_* overrides, which describe your own installation, don't
/// apply to it.
fn remote_program_path(saved_value: &QString) -> Result<PathBuf, String> {
    let saved = saved_value.to_string();
    let saved = saved.trim();
    if saved.is_empty() {
        return Err("Choose the remote engine's program in Set up KataGo".to_owned());
    }
    let path = PathBuf::from(saved);
    if path.components().count() == 1 && !path.is_absolute() {
        return Ok(path);
    }
    validate_katago_file(path, "remote engine program")
}

fn configured_katago_file(
    variable: &str,
    saved_value: &QString,
    description: &str,
) -> Result<PathBuf, String> {
    if let Some(path) = katago_environment_path(variable)? {
        return validate_katago_file(path, variable);
    }

    let saved = saved_value.to_string();

    if saved.trim().is_empty() {
        return Err(format!("KataGo {description} is not configured"));
    }

    validate_katago_file(PathBuf::from(saved), &format!("saved KataGo {description}"))
}

pub(crate) fn katago_working_directory() -> Result<PathBuf, String> {
    let project_dirs = ProjectDirs::from("org", "Bermuda", "Bermuda")
        .ok_or_else(|| "could not determine the per-user Bermuda data directory".to_owned())?;

    Ok(project_dirs.data_local_dir().join("katago"))
}

fn analysis_vertex_name(vertex: &AnalysisVertex, board_size: u8) -> Result<String, String> {
    match vertex {
        AnalysisVertex::Pass => Ok("Pass".to_owned()),

        AnalysisVertex::Point(point) => {
            let board = Board::new(board_size).map_err(|error| error.to_string())?;

            if point.x >= board_size || point.y >= board_size {
                return Err("KataGo candidate lies outside the board".to_owned());
            }
            let core_point = board
                .point(point.x, board_size - 1 - point.y)
                .map_err(|error| error.to_string())?;

            board
                .point_name(core_point)
                .map_err(|error| error.to_string())
        }
    }
}

fn colour_name(colour: Colour) -> &'static str {
    match colour {
        Colour::Black => "Black",
        Colour::White => "White",
    }
}

fn personal_project_root() -> Result<PathBuf, String> {
    let project_dirs = ProjectDirs::from("org", "Bermuda", "Bermuda")
        .ok_or_else(|| "could not determine the per-user Bermuda data directory".to_owned())?;

    Ok(project_dirs
        .data_local_dir()
        .join(PERSONAL_PROJECT_DIRECTORY))
}

pub(crate) fn open_or_create_personal_project() -> Result<Project, String> {
    let root = personal_project_root()?;
    let manager = ProjectManager::new();

    if root.exists() {
        manager
            .open(&root)
            .map_err(|error| format!("opening My Games at {}: {error}", root.display()))
    } else {
        manager
            .create(PERSONAL_PROJECT_NAME, &root)
            .map_err(|error| format!("creating My Games at {}: {error}", root.display()))
    }
}

fn add_played_document_to_project(
    document: &LoadedDocument,
    project: &Project,
) -> Result<i64, String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    /*
     * The first implementation deliberately adds only completed games.
     * Correct support for an unfinished game requires update semantics.
     */
    if !document.finished {
        return Err("finish the game before adding it to My Games".to_owned());
    }

    let source_locator = document
        .played_source_locator
        .as_deref()
        .ok_or_else(|| "the played game has no provenance identifier".to_owned())?;

    let record = played_game_record(document)?;

    import_personal_record(project, PLAYED_GAME_SOURCE_NAME, PLAYED_GAME_SOURCE_VERSION,
        source_locator, &record)
}

fn opened_game_record(document: &LoadedDocument) -> Result<GameRecord, String> {
    if document.playable {
        return Err("Use Add Current Game for a completed played game".to_owned());
    }
    let collection = document.study.collection.as_ref()
        .ok_or_else(|| "Open an SGF game before adding it to My Games".to_owned())?;
    // Import the recorded main line, never the currently selected study variation.
    let record = bermuda::importer::extract_catalogue_game(collection).map_err(|e| e.to_string())?;
    if record.moves.is_empty() {
        return Err("This is a position without game moves".to_owned());
    }
    Ok(record)
}

fn import_personal_record(
    project: &Project, source_name: &str, source_version: &str,
    source_locator: &str, record: &GameRecord,
) -> Result<i64, String> {
    let mut importer = project
        .importer()
        .map_err(|error| format!("opening My Games importer: {error}"))?;

    let outcome = importer
        .import_record(
            source_name,
            source_version,
            source_locator,
            record,
        )
        .map_err(|error| format!("adding game to My Games: {error}"))?;

    let game_id = match outcome {
        ImportOutcome::Imported { game_id, .. } => game_id,

        ImportOutcome::AddedSource { game_id } => game_id,

        ImportOutcome::AlreadyImported { game_id } => game_id,

        ImportOutcome::SkippedBoardSize { board_size } => {
            return Err(format!(
                "My Games does not yet support {board_size}x{board_size} games"
            ));
        }
    };

    /*
     * Release the importer's database connection before opening the
     * position indexer.
     */
    drop(importer);

    /*
     * A newly added personal game should be searchable immediately.
     */
    let mut indexer = project
        .position_indexer()
        .map_err(|error| format!("opening My Games position index: {error}"))?;

    indexer
        .index_game_by_id(game_id, POSITION_INDEX_VERSION)
        .map_err(|error| format!("indexing My Games game {game_id}: {error}"))?;

    Ok(game_id)
}

fn add_played_document_to_my_games(document: &LoadedDocument) -> Result<i64, String> {
    let project = open_or_create_personal_project()?;

    add_played_document_to_project(document, &project)
}

fn played_game_record(document: &LoadedDocument) -> Result<GameRecord, String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    let initial = document
        .positions
        .first()
        .ok_or_else(|| "the game has no initial position".to_owned())?;

    if initial.last_move.is_some() {
        return Err("the initial game position unexpectedly has a last move".to_owned());
    }

    let mut moves = Vec::with_capacity(document.positions.len().saturating_sub(1));

    for (index, position) in document.positions.iter().enumerate().skip(1) {
        let mv = position
            .last_move
            .ok_or_else(|| format!("game position {index} has no recorded move"))?;

        moves.push(mv);
    }

    Ok(GameRecord {
        board_size: initial.board.size(),

        metadata: Metadata {
            black_rank: None,
            white_rank: None,
            black_player: document.black_player.clone(),
            white_player: document.white_player.clone(),
            date: None,
            event: None,
            result: document.result.clone(),
            komi: document.komi,
            handicap: None,
        },

        /*
         * Play Game currently starts from an empty board.
         *
         * When handicap/setup play is added, the initial board will
         * be converted into SetupStone entries here.
         */
        setup: Vec::new(),

        moves,
    })
}

fn save_played_document_sgf(document: &LoadedDocument, sgf_path: &str) -> Result<(), String> {
    let sgf_path = sgf_path.trim();

    if sgf_path.is_empty() {
        return Err("no SGF filename was selected".to_owned());
    }

    let record = played_game_record(document)?;

    let sgf = write_game_record_sgf(&record).map_err(|error| format!("creating SGF: {error}"))?;

    let path = Path::new(sgf_path);

    fs::write(path, sgf).map_err(|error| format!("writing {}: {error}", path.display()))?;

    Ok(())
}

fn play_document_point(document: &mut LoadedDocument, x: i32, y: i32) -> Result<i32, String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    let current = document
        .positions
        .last()
        .ok_or_else(|| "the game has no initial position".to_owned())?;

    let x = u8::try_from(x).map_err(|_| format!("invalid board coordinate {x},{y}"))?;

    let qml_y = u8::try_from(y).map_err(|_| format!("invalid board coordinate {x},{y}"))?;

    let core_y = qml_y_to_core(current.board.size(), qml_y)?;

    let point = current
        .board
        .point(x, core_y)
        .map_err(|error| error.to_string())?;

    let mv = Move {
        colour: current.occurrence.side_to_move,
        point: Some(point),
    };

    append_game_move(document, mv)
}

fn play_document_pass(document: &mut LoadedDocument) -> Result<i32, String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    let colour = document
        .positions
        .last()
        .ok_or_else(|| "the game has no initial position".to_owned())?
        .occurrence
        .side_to_move;

    append_game_move(
        document,
        Move {
            colour,
            point: None,
        },
    )
}

fn append_game_move(document: &mut LoadedDocument, mv: Move) -> Result<i32, String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    if document.finished {
        return Err("the game has already finished".to_owned());
    }

    let current = document
        .positions
        .last()
        .cloned()
        .ok_or_else(|| "the game has no initial position".to_owned())?;

    let mut board = current.board.clone();

    board.play(mv).map_err(|error| error.to_string())?;

    let move_number = current
        .occurrence
        .move_number
        .checked_add(1)
        .ok_or_else(|| "move number overflow".to_owned())?;

    let side_to_move = mv.colour.opponent();

    let occurrence = PositionOccurrence {
        move_number,
        side_to_move,
        ko_point: board.ko_point(),
        fingerprint: position_fingerprint(&board, side_to_move),
    };

    document.positions.push(PositionState {
        board,
        occurrence,
        last_move: Some(mv),
    });

    i32::try_from(move_number)
        .map_err(|_| "move number is too large for the Qt interface".to_owned())
}

fn undo_document_move(document: &mut LoadedDocument) -> Result<i32, String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    if document.finished {
        return Err("the game has already finished".to_owned());
    }

    if document.positions.len() <= 1 {
        return Err("there are no moves to undo".to_owned());
    }

    document.positions.pop();

    let move_number = document
        .positions
        .last()
        .ok_or_else(|| "the game has no initial position".to_owned())?
        .occurrence
        .move_number;

    i32::try_from(move_number)
        .map_err(|_| "move number is too large for the Qt interface".to_owned())
}

fn resign_document_game(document: &mut LoadedDocument) -> Result<String, String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    if document.finished {
        return Err("the game has already finished".to_owned());
    }

    let side_to_move = document
        .positions
        .last()
        .ok_or_else(|| "the game has no initial position".to_owned())?
        .occurrence
        .side_to_move;

    /*
     * The player whose turn it is resigns.
     */
    let result = match side_to_move {
        Colour::Black => "W+R",
        Colour::White => "B+R",
    }
    .to_owned();

    document.finished = true;
    document.result = Some(result.clone());

    Ok(result)
}

fn finish_document_game(document: &mut LoadedDocument, result: &str) -> Result<(), String> {
    if !document.playable {
        return Err("the loaded document is not a game being played".to_owned());
    }

    if document.finished {
        return Err("the game has already finished".to_owned());
    }

    let result = result.trim();

    if result.is_empty() {
        return Err("enter a result, for example B+3.5, W+0.5 or 0".to_owned());
    }

    document.finished = true;
    document.result = Some(result.to_owned());

    Ok(())
}

fn edit_document_position(
    document: &mut LoadedDocument,
    x: i32,
    y: i32,
    tool: &str,
) -> Result<(), String> {
    if !document.editable {
        return Err("the loaded document is read-only".to_owned());
    }

    let position = document
        .positions
        .first_mut()
        .ok_or_else(|| "the editable position is missing".to_owned())?;

    let x = u8::try_from(x).map_err(|_| format!("invalid board coordinate {x},{y}"))?;

    let qml_y = u8::try_from(y).map_err(|_| format!("invalid board coordinate {x},{y}"))?;

    let core_y = qml_y_to_core(position.board.size(), qml_y)?;

    let point = position
        .board
        .point(x, core_y)
        .map_err(|error| error.to_string())?;

    match tool {
        "black" => position
            .board
            .set_setup(Colour::Black, point)
            .map_err(|error| error.to_string())?,

        "white" => position
            .board
            .set_setup(Colour::White, point)
            .map_err(|error| error.to_string())?,

        "erase" => position
            .board
            .clear_setup(point)
            .map_err(|error| error.to_string())?,

        _ => {
            return Err(format!("unknown position-editing tool {tool:?}"));
        }
    }

    position.occurrence.ko_point = position.board.ko_point();

    position.occurrence.fingerprint =
        position_fingerprint(&position.board, position.occurrence.side_to_move);

    position.last_move = None;

    Ok(())
}

fn position_data(
    positions: &[PositionState],
    source_comments: &[String],
    document_description: &str,
    move_number: i32,
) -> Result<LoadedPosition, String> {
    let requested_move =
        usize::try_from(move_number).map_err(|_| "move number cannot be negative".to_owned())?;

    let move_count_usize = positions.len().saturating_sub(1);

    let position = positions.get(requested_move).ok_or_else(|| {
        format!(
            "requested move {move_number}, but {document_description} contains only \
     {move_count_usize} moves"
        )
    })?;

    let source_comment = source_comments
        .get(requested_move)
        .map(String::as_str)
        .unwrap_or("");

    let has_source_comments = source_comments.iter().any(|comment| !comment.is_empty());

    let board_size = i32::from(position.board.size());

    let (last_move_x, last_move_y) = match position.last_move.and_then(|mv| mv.point) {
        Some(point) => {
            let size = u16::from(position.board.size());

            let core_y = point / size;
            let qml_y = core_y_to_qml(size, core_y);

            (i32::from(point % size), i32::from(qml_y))
        }

        None => (-1, -1),
    };

    let current_move = i32::try_from(position.occurrence.move_number)
        .map_err(|_| "move number is too large for the Qt interface".to_owned())?;

    let move_count = i32::try_from(move_count_usize)
        .map_err(|_| "game contains too many moves for the Qt interface".to_owned())?;

    Ok(LoadedPosition {
        board_size,
        stones_json: board_stones_json(&position.board),
        source_comment: QString::from(source_comment),
        has_source_comments,
        move_number: current_move,
        move_count,
        last_move_x,
        last_move_y,
    })
}

fn qml_y_to_core(board_size: u8, qml_y: u8) -> Result<u8, String> {
    if qml_y >= board_size {
        return Err(format!(
            "board y-coordinate {qml_y} lies outside a {board_size}×{board_size} board"
        ));
    }

    // SGF storage and QML both count rows from the upper edge.
    Ok(qml_y)
}

fn core_y_to_qml(board_size: u16, core_y: u16) -> u16 {
    debug_assert!(core_y < board_size);
    core_y
}

fn board_stones_json(board: &Board) -> QString {
    let size = u16::from(board.size());
    let point_count = size * size;

    let mut json = String::from("[");
    let mut first = true;

    for point in 0..point_count {
        let Some(colour) = board.colour_at(point) else {
            continue;
        };

        if !first {
            json.push(',');
        }

        first = false;

        let x = point % size;
        let core_y = point / size;
        let y = core_y_to_qml(size, core_y);

        let colour_name = match colour {
            Colour::Black => "black",
            Colour::White => "white",
        };

        write!(json, r#"{{"x":{x},"y":{y},"color":"{colour_name}"}}"#)
            .expect("writing JSON to a String cannot fail");
    }

    json.push(']');

    QString::from(json)
} // closes board_stones_json()

#[cfg(test)]
mod played_game_record_tests {
    use super::*;

    fn assert_study_navigation(document: &mut LoadedDocument, source: StudySourceLocation, expected_move: i32) {
        let structure = bermuda::build_study_structure_tree(
            document.study.collection.as_ref().unwrap(),
        ).unwrap();
        let node = structure.node_id_for_source(&source).unwrap();
        let expected = bermuda::study_position_at_source(
            document.study.collection.as_ref().unwrap(), &source,
        ).unwrap();
        let move_number = activate_study_structure_node(document, node).unwrap();
        assert_eq!(move_number, expected_move);
        assert_eq!(document.positions[move_number as usize].board, expected.board);
        let replay_node = document.study_tree.as_ref().unwrap().active_path[move_number as usize];
        let (_, highlighted_node) = study_tree_presentation(document, replay_node as i32);
        assert_eq!(highlighted_node, node as i32);
        assert!(document.study.library_path.is_none());
        assert!(document.study.history.undo.is_empty());
    }

    #[test]
    fn study_navigation_database_game_works_before_editing_or_saving() {
        let temp = tempfile::tempdir().unwrap();
        let project = ProjectManager::new().create("Source", temp.path().join("project")).unwrap();
        let collection = parse_collection(b"(;SZ[19]PB[Black]PW[White];B[dd];W[pp])").unwrap();
        let record = extract_main_variation(&collection).unwrap();
        let locator = bermuda::canonical_hash_hex(&record).unwrap();
        let id = import_personal_record(&project, "Test source", "1", &locator, &record).unwrap();
        let mut document = load_game_document(project.root().to_str().unwrap(), id).unwrap();
        for index in [0, 2, 1, 0] {
            assert_study_navigation(&mut document, StudySourceLocation {
                variation_path: vec![], sequence_index: index,
            }, index as i32);
        }
    }

    #[test]
    fn analysis_origin_keeps_catalogue_study_and_original_sgf_references() {
        let temp = tempfile::tempdir().unwrap();
        let project = ProjectManager::new().create("Source", temp.path().join("project")).unwrap();
        let collection = parse_collection(b"(;SZ[19]PB[Black]PW[White];B[dd];W[pp])").unwrap();
        let record = extract_main_variation(&collection).unwrap();
        let locator = bermuda::canonical_hash_hex(&record).unwrap();
        let id = import_personal_record(&project, "Test source", "1", &locator, &record).unwrap();
        let mut catalogue_document = load_game_document(project.root().to_str().unwrap(), id).unwrap();
        catalogue_document.study.library_path = Some(temp.path().join("saved-study.sgf"));
        let catalogue_origin = analysis_origin_for_document(&catalogue_document);
        assert_eq!(catalogue_origin.catalogue.as_ref().unwrap().project_path, project.root().to_string_lossy());
        assert_eq!(catalogue_origin.catalogue.as_ref().unwrap().game_id, id);
        assert_eq!(catalogue_origin.study_path.as_deref(), Some(temp.path().join("saved-study.sgf").to_str().unwrap()));

        let sgf_path = temp.path().join("original.sgf");
        fs::write(&sgf_path, "(;SZ[19]PB[Black]PW[White];B[dd];W[pp])").unwrap();
        let mut external_document = load_sgf_document(sgf_path.to_str().unwrap()).unwrap();
        external_document.study.library_path = Some(temp.path().join("library-copy.sgf"));
        let external_origin = analysis_origin_for_document(&external_document);
        assert_eq!(external_origin.original_sgf_path.as_deref(), Some(sgf_path.to_str().unwrap()));
        assert_eq!(external_origin.study_path.as_deref(), Some(temp.path().join("library-copy.sgf").to_str().unwrap()));
    }

    #[test]
    fn study_navigation_external_sgf_preserves_source_and_variations() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("external.sgf");
        let original = "(;SZ[19]PB[Black]PW[White];B[dd](;W[pp]C[main])(;W[qq]C[variation]))";
        fs::write(&source, original).unwrap();
        let mut document = load_sgf_document(source.to_str().unwrap()).unwrap();
        for branch in [1, 0, 1] {
            assert_study_navigation(&mut document, StudySourceLocation {
                variation_path: vec![branch], sequence_index: 0,
            }, 2);
            assert_eq!(document.source_comments[2], if branch == 0 { "main" } else { "variation" });
        }
        assert_study_navigation(&mut document, StudySourceLocation {
            variation_path: vec![], sequence_index: 0,
        }, 0);
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[test]
    fn study_review_checks_exact_branch_and_preserves_analysed_continuation() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("siblings.sgf");
        let sgf = "(;SZ[19];B[dd];C[Shared](;W[pp]C[first])(;W[pp]C[second]))";
        fs::write(&source, sgf).unwrap();
        let mut doc = load_sgf_document(source.to_str().unwrap()).unwrap();
        assert_eq!(review_node(&doc, 3), Some((2, "first".into())));
        assert_eq!(review_node(&doc, 4), None);
        activate_study_structure_node(&mut doc, 4).unwrap();
        assert_eq!(review_node(&doc, 2), Some((1, "Shared".into())));
        assert_eq!(review_node(&doc, 3), None);
        assert_eq!(review_node(&doc, 4), Some((2, "second".into())));
        assert_eq!(fs::read_to_string(source).unwrap(), sgf);
    }

    fn variation_fixture(temp: &tempfile::TempDir) -> LoadedDocument {
        let source = temp.path().join("source.sgf");
        fs::write(&source, "(;SZ[19];B[dd]C[decision];W[pp])").unwrap();
        let mut document = load_sgf_document(source.to_str().unwrap()).unwrap();
        document.study.library_path = Some(temp.path().join("study.sgf"));
        document
    }

    #[test]
    fn study_review_handover_extends_saved_end_and_returns_without_editing() {
        let temp = tempfile::tempdir().unwrap();
        let original = variation_fixture(&temp);
        let line = [AnalysisVertex::Pass, AnalysisVertex::Point(bermuda::AnalysisPoint { x: 1, y: 1 })];
        let (mut doc, end) = save_review_line(original.clone(), 1, Colour::White, &line).unwrap();
        assert_eq!(end, 3);
        assert_eq!(doc.study.history.undo.len(), 1);
        assert_eq!(update_study_move(&mut doc, end, -1, "auto", None).unwrap(), 4);
        let saved = fs::read(temp.path().join("study.sgf")).unwrap();
        let start = study_start_node(&doc).unwrap();
        assert_eq!(activate_study_structure_node(&mut doc, start as usize).unwrap(), 1);
        assert_eq!(doc.positions[1].board, original.positions[1].board);
        assert_eq!(doc.study.history.undo.len(), 2);
        assert_eq!(fs::read(temp.path().join("study.sgf")).unwrap(), saved);
        let game = &doc.study.collection.as_ref().unwrap().trees[0];
        assert_eq!(game.sequence[1].first("C"), Some("decision"));
        assert_eq!(game.variations[0].sequence[0].first("W"), Some("pp"));
        assert_eq!(game.variations[1].sequence.len(), 3);
        assert_eq!(study_start_node(&original), None);
        assert_eq!(fs::read_to_string(temp.path().join("source.sgf")).unwrap(),
            "(;SZ[19];B[dd]C[decision];W[pp])");
    }

    #[test]
    fn study_start_survives_branch_split_and_history_but_never_reuses_removed_slot() {
        let temp = tempfile::tempdir().unwrap();
        let mut doc = variation_fixture(&temp);
        let source = selected_study_source(&mut doc, 2, 2).unwrap();
        remember_study_start(&mut doc, &source).unwrap();
        update_study_move(&mut doc, 1, 1, "auto", None).unwrap();
        assert_eq!(study_start_node(&doc), Some(2));
        step_study_history(&mut doc, 2, 3, true).unwrap();
        assert_eq!(study_start_node(&doc), Some(2));
        step_study_history(&mut doc, 1, 1, false).unwrap();
        assert_eq!(study_start_node(&doc), Some(2));
        let branch = selected_study_source(&mut doc, 2, 3).unwrap();
        remember_study_start(&mut doc, &branch).unwrap();
        assert_eq!(study_start_node(&doc), Some(3));
        step_study_history(&mut doc, 2, 3, true).unwrap();
        assert_eq!(study_start_node(&doc), None);
        step_study_history(&mut doc, 1, 1, false).unwrap();
        assert_eq!(study_start_node(&doc), None);
        remember_study_start(&mut doc, &branch).unwrap();
        update_study_delete_from_here(&mut doc, 2, 2).unwrap();
        assert_eq!(study_start_node(&doc), None);
        let remaining = selected_study_source(&mut doc, 2, 2).unwrap();
        remember_study_start(&mut doc, &remaining).unwrap();
        step_study_history(&mut doc, 2, 2, true).unwrap();
        assert_eq!(study_start_node(&doc), None);
    }

    #[test]
    fn study_save_preserves_variations_comments_and_reuses_destination() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.sgf");
        let original = "(;SZ[19]PB[Me]PW[Opponent]BR[2k]WR[1d];B[dd]C[note](;W[pp])(;W[qq]C[variation]))";
        fs::write(&source, original).unwrap();
        let mut document = load_sgf_document(source.to_str().unwrap()).unwrap();
        // Isolate the managed destination from the real user's Study Library.
        let destination = temp.path().join("saved.sgf");
        document.study.library_path = Some(destination.clone());
        let saved = saved_study_copy(&document).unwrap();
        let first = fs::read_to_string(&destination).unwrap();
        let collection = parse_collection(first.as_bytes()).unwrap();
        assert_eq!(collection.trees[0].variations.len(), 2);
        assert_eq!(collection.trees[0].sequence[1].first("C"), Some("note"));
        assert_eq!(collection.trees[0].sequence[0].first("WR"), Some("1d"));
        assert!(StudyDocumentMetadata::from_collection(&collection).unwrap().is_some());
        let again = saved_study_copy(&saved).unwrap();
        assert_eq!(again.study.library_path, Some(destination.clone()));
        assert_eq!(fs::read_to_string(&destination).unwrap(), first);
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
        // A failed save leaves the source document's state untouched.
        document.study.library_path = Some(temp.path().join("missing").join("blocked"));
        fs::write(temp.path().join("missing"), "not a directory").unwrap();
        assert!(saved_study_copy(&document).is_err());
        assert_eq!(document.study.library_path, Some(temp.path().join("missing").join("blocked")));
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
    }


    #[test]
    fn study_autosave_preserves_metadata_and_rolls_back_a_stale_edit() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.sgf");
        let original = "(;SZ[19];B[dd]C[note](;W[pp])(;W[qq]C[variation]))";
        fs::write(&source, original).unwrap();
        let mut document = load_sgf_document(source.to_str().unwrap()).unwrap();
        let destination = temp.path().join("study.sgf");
        document.study.library_path = Some(destination.clone());
        persist_study_document(&mut document).unwrap();
        let mut stale = document.clone();

        update_study_annotation(&mut document, 0, 2, 2, "triangle", "").unwrap();
        update_study_comment(&mut document, 1, 1, "edited note").unwrap();
        let saved = fs::read(&destination).unwrap();
        let collection = parse_collection(&saved).unwrap();
        assert_eq!(collection.trees[0].sequence[1].first("C"), Some("edited note"));
        assert_eq!(collection.trees[0].variations[1].sequence[0].first("C"), Some("variation"));
        assert_eq!(StudyDocumentMetadata::from_collection(&collection).unwrap().unwrap(),
            document.study.metadata);
        assert_eq!(document.study.metadata.annotations.len(), 1);

        // Undo and redo must use the latest disk revision, not the revision
        // that was current when the history entry was originally recorded.
        let (position, node) = step_study_history(&mut document, 1, 1, true).unwrap();
        let undone = parse_collection(&fs::read(&destination).unwrap()).unwrap();
        assert_eq!(undone.trees[0].sequence[1].first("C"), Some("note"));
        step_study_history(&mut document, position, node, false).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), saved);

        let error = update_study_annotation(&mut stale, 0, 3, 3, "circle", "").unwrap_err();
        assert!(error.contains("Study not saved") && error.contains("changed outside"));
        assert!(stale.study.metadata.annotations.is_empty());
        assert!(stale.study.history.undo.is_empty());
        assert_eq!(fs::read(&destination).unwrap(), saved);
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
    }

    #[test]
    fn deleting_saved_study_keeps_open_and_parked_work_unsaved() {
        let temp = tempfile::tempdir().unwrap();
        let library = temp.path().join("library");
        fs::create_dir(&library).unwrap();
        let source = temp.path().join("source.sgf");
        let original = "(;SZ[19]PB[Me]PW[Opponent];B[dd]C[note](;W[pp])(;W[qq]C[variation]))";
        fs::write(&source, original).unwrap();
        let mut document = load_sgf_document(source.to_str().unwrap()).unwrap();
        let saved_path = library.join("saved.sgf");
        document.study.library_path = Some(saved_path.clone());
        let saved = saved_study_copy(&document).unwrap();
        let mut unrelated = saved.clone();
        let other_path = library.join("other.sgf");
        unrelated.study.library_path = Some(other_path.clone());
        unrelated.study.revision = None;
        persist_study_document(&mut unrelated).unwrap();
        let before = write_collection_sgf(saved.study.collection.as_ref().unwrap());
        let mut app = BermudaAppRust::default();
        app.loaded_document = Some(saved.clone());
        app.played_game_document = Some(unrelated);
        app.search_source_snapshot = Some(SearchSourceSnapshot { document: saved.clone(), move_number: 1 });
        app.workspace_snapshot = Some(WorkspaceSnapshot {
            document: Some(saved.clone()), move_number: 2,
            search_source_snapshot: Some(SearchSourceSnapshot { document: saved, move_number: 1 }),
        });
        delete_study_library_document_in_root(&mut app, &saved_path, &library).unwrap();
        assert!(!saved_path.exists());
        assert!(other_path.exists());
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
        let parked = app.workspace_snapshot.as_ref().unwrap();
        for document in [app.loaded_document.as_ref().unwrap(),
            &app.search_source_snapshot.as_ref().unwrap().document,
            parked.document.as_ref().unwrap(),
            &parked.search_source_snapshot.as_ref().unwrap().document] {
            assert!(document.study.library_path.is_none());
            assert_eq!(write_collection_sgf(document.study.collection.as_ref().unwrap()), before);
        }
        assert_eq!(parked.move_number, 2);
        assert_eq!(app.played_game_document.as_ref().unwrap().study.library_path, Some(other_path));
        // A later save writes the retained content to a new destination.
        let mut retained = app.loaded_document.take().unwrap();
        retained.study.library_path = Some(library.join("new-copy.sgf"));
        persist_study_document(&mut retained).unwrap();
        assert!(!saved_path.exists());
        assert_eq!(fs::read_to_string(library.join("new-copy.sgf")).unwrap(), before);
    }

    #[test]
    fn rejected_study_deletion_preserves_open_destination_and_source_file() {
        let temp = tempfile::tempdir().unwrap();
        let library = temp.path().join("library");
        fs::create_dir(&library).unwrap();
        let source = library.join("ordinary.sgf");
        let original = "(;SZ[19];B[dd])";
        fs::write(&source, original).unwrap();
        let mut document = load_sgf_document(source.to_str().unwrap()).unwrap();
        document.study.library_path = Some(source.clone());
        let mut app = BermudaAppRust::default();
        app.loaded_document = Some(document);
        assert!(delete_study_library_document_in_root(&mut app, &source, &library).is_err());
        assert_eq!(app.loaded_document.as_ref().unwrap().study.library_path, Some(source.clone()));
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
    }

    #[test]
    fn candidate_coordinates_convert_both_edges_and_reject_out_of_bounds() {
        let collection = parse_collection(b"(;SZ[19])").unwrap();
        let source = StudySourceLocation { variation_path: vec![], sequence_index: 0 };
        let position = bermuda::study_position_at_source(&collection, &source).unwrap();
        let board = &position.board;
        let point = |x, y| AnalysisVertex::Point(bermuda::AnalysisPoint { x, y });
        assert_eq!(analysis_vertex_on_board(board, point(3, 15)).unwrap(), Some(board.point(3, 3).unwrap()));
        assert_eq!(analysis_vertex_on_board(board, point(0, 0)).unwrap(), Some(board.point(0, 18).unwrap()));
        assert_eq!(analysis_vertex_on_board(board, point(18, 18)).unwrap(), Some(board.point(18, 0).unwrap()));
        assert_eq!(analysis_vertex_on_board(board, AnalysisVertex::Pass).unwrap(), None);
        assert!(analysis_vertex_on_board(board, point(19, 0)).is_err());
        assert!(analysis_vertex_on_board(board, point(0, 19)).is_err());
    }

    #[test]
    fn candidate_manual_preview_replays_capture_pass_undo_and_illegal_move() {
        let collection = parse_collection(b"(;SZ[19]AW[ab])").unwrap();
        let source = StudySourceLocation { variation_path: vec![], sequence_index: 0 };
        let board = bermuda::study_position_at_source(&collection, &source).unwrap().board;
        let point = |x| AnalysisVertex::Point(bermuda::AnalysisPoint { x, y: 18 });
        let preview = |line: &[AnalysisVertex]| review_preview(board.clone(), Colour::Black, line, 1);
        let line = [point(0), point(1), AnalysisVertex::Pass, point(2)];
        let end = preview(&line).unwrap();
        assert_eq!(end["nextPlayer"], "Black");
        assert_eq!(end["markup"].as_array().unwrap().len(), 2);
        assert_eq!(end["markup"][0]["text"], "M1");
        assert_eq!(end["markup"][1]["text"], "M3");
        assert_eq!(preview(&line[..3]).unwrap()["lastX"], -1);
        assert!(preview(&[point(0), point(0)]).is_err());
        let undo = preview(&line[..1]).unwrap();
        assert_eq!(undo["markup"][0]["text"], "1");
        assert_eq!(undo["nextPlayer"], "White");
    }

    #[test]
    fn candidate_manual_line_branches_at_displayed_step_and_alternates_after_pass() {
        let first = AnalysisVertex::Point(bermuda::AnalysisPoint { x: 3, y: 15 });
        let engine = [first, AnalysisVertex::Point(bermuda::AnalysisPoint { x: 15, y: 3 })];
        let manual = r#"["Pass",{"Point":{"x":0,"y":18}}]"#;
        assert_eq!(review_line(&engine, 0, manual).unwrap().len(), 2);
        assert!(review_line(&engine, 3, manual).is_err());
        assert!(review_line(&engine, -1, manual).is_err());
        let line = review_line(&engine, 1, manual).unwrap();
        let mut collection = parse_collection(b"(;SZ[19])").unwrap();
        let source = StudySourceLocation { variation_path: vec![], sequence_index: 0 };
        insert_analysis_continuation(&mut collection, &source, Colour::Black, &line).unwrap();
        let nodes = &collection.trees[0].sequence;
        assert_eq!(nodes.len(), 4);
        assert_eq!(nodes[1].first("B"), Some("dd"));
        assert_eq!(nodes[2].first("W"), Some(""));
        assert_eq!(nodes[3].first("B"), Some("aa"));
    }

    #[test]
    fn candidate_save_adds_no_comments_to_new_moves() {
        let source = StudySourceLocation { variation_path: vec![], sequence_index: 0 };
        let line = [AnalysisVertex::Point(bermuda::AnalysisPoint { x: 3, y: 15 }), AnalysisVertex::Pass];
        for vertices in [&line[..1], &line[..]] {
            let mut collection = parse_collection(b"(;SZ[19])").unwrap();
            insert_analysis_continuation(&mut collection, &source, Colour::Black, vertices).unwrap();
            assert_eq!(collection.trees[0].sequence.len(), vertices.len() + 1);
            assert!(collection.trees[0].sequence.iter().all(|node| node.first("C").is_none()));
        }
    }

    #[test]
    fn candidate_save_preserves_main_line_comments_and_reuses_existing_moves() {
        let mut collection = parse_collection(b"(;SZ[19];B[dd]C[human note];W[pp])").unwrap();
        let source = StudySourceLocation { variation_path: vec![], sequence_index: 0 };
        // SGF dd is KataGo (3,15), but storage (3,3). Reuse it, then branch with a pass.
        let line = vec![AnalysisVertex::Point(bermuda::AnalysisPoint { x: 3, y: 15 }), AnalysisVertex::Pass];
        let original = write_collection_sgf(&collection);
        let end = insert_analysis_continuation(&mut collection, &source, Colour::Black, &line).unwrap();
        assert_eq!(collection.trees[0].sequence[1].first("C"), Some("human note"));
        assert_eq!(collection.trees[0].variations[0].sequence[0].first("W"), Some("pp"));
        assert_eq!(sgf_node_at_mut(&mut collection, &end).unwrap().first("W"), Some(""));
        let once = write_collection_sgf(&collection);
        insert_analysis_continuation(&mut collection, &source, Colour::Black, &line).unwrap();
        assert_eq!(write_collection_sgf(&collection), once);
        assert_ne!(once, original);
    }

    #[test]
    fn candidate_save_rejects_illegal_suffix_without_partial_changes() {
        let mut collection = parse_collection(b"(;SZ[19]AB[dd]C[source])").unwrap();
        let before = write_collection_sgf(&collection);
        let source = StudySourceLocation { variation_path: vec![], sequence_index: 0 };
        let line = vec![AnalysisVertex::Pass, AnalysisVertex::Point(bermuda::AnalysisPoint { x: 3, y: 15 })];
        assert!(insert_analysis_continuation(&mut collection, &source, Colour::White, &line).is_err());
        assert_eq!(write_collection_sgf(&collection), before);
    }

    #[test]
    fn comment_on_inserted_node_preserves_neighbouring_comments() {
        let mut collection = parse_collection(b"(;SZ[19];B[dd]C[before];;C[after]TR[pp];W[qq])").unwrap();
        let source = StudySourceLocation { variation_path: vec![], sequence_index: 2 };
        replace_collection_comment(&mut collection, &source, &[source.clone()], "inserted comment").unwrap();
        assert_eq!(collection.trees[0].sequence[1].first("C"), Some("before"));
        assert_eq!(collection.trees[0].sequence[2].first("C"), Some("inserted comment"));
        assert_eq!(collection.trees[0].sequence[3].first("C"), Some("after"));
        assert_eq!(collection.trees[0].sequence[3].first("TR"), Some("pp"));
        replace_collection_comment(&mut collection, &source, &[source.clone()], "").unwrap();
        assert_eq!(collection.trees[0].sequence[2].first("C"), None);
        assert_eq!(collection.trees[0].sequence[3].first("C"), Some("after"));
    }

    #[test]
    fn replaces_aggregated_sgf_comment_without_touching_other_properties() {
        let mut collection =
            parse_collection(b"(;FF[4]GM[1]SZ[19];B[dd]C[first];C[second]TR[pp];W[qq])")
                .expect("parse SGF");

        let tree = build_study_tree(&collection).expect("build Study tree");

        let node = &tree.nodes[1];

        assert_eq!(node.comment, "first\n\nsecond");
        assert_eq!(node.comment_sources.len(), 2);

        replace_collection_comment(
            &mut collection,
            &node.source,
            &node.comment_sources,
            "edited comment",
        )
        .expect("replace comment");

        let rebuilt = build_study_tree(&collection).expect("rebuild Study tree");

        assert_eq!(rebuilt.nodes[1].comment, "edited comment");

        /*
         * The comment-only node remains because it also carries TR.
         * Only its C property was removed.
         */
        assert_eq!(collection.trees[0].sequence[2].first("TR"), Some("pp"));
        assert_eq!(collection.trees[0].sequence[2].first("C"), None);
    }

    #[test]
    fn converts_live_game_to_core_game_record() {
        let mut document = new_game_document(
            19,
            Some("Black Player".to_owned()),
            Some("White Player".to_owned()),
            6.5,
        )
        .expect("create live game");

        let first_point = document.positions[0]
            .board
            .point(3, 3)
            .expect("board point");

        append_game_move(
            &mut document,
            Move {
                colour: Colour::Black,
                point: Some(first_point),
            },
        )
        .expect("play black move");

        append_game_move(
            &mut document,
            Move {
                colour: Colour::White,
                point: None,
            },
        )
        .expect("play white pass");

        document.finished = true;
        document.result = Some("B+R".to_owned());

        let record = played_game_record(&document).expect("convert live game");

        assert_eq!(record.board_size, 19);

        assert_eq!(
            record.metadata.black_player.as_deref(),
            Some("Black Player"),
        );

        assert_eq!(
            record.metadata.white_player.as_deref(),
            Some("White Player"),
        );

        assert_eq!(record.metadata.komi, Some(6.5));
        assert_eq!(record.metadata.result.as_deref(), Some("B+R"),);

        assert_eq!(record.metadata.date, None);
        assert_eq!(record.metadata.event, None);
        assert_eq!(record.metadata.handicap, None);

        assert!(record.setup.is_empty());
        assert_eq!(record.moves.len(), 2);

        assert_eq!(
            record.moves[0],
            Move {
                colour: Colour::Black,
                point: Some(first_point),
            },
        );

        assert_eq!(
            record.moves[1],
            Move {
                colour: Colour::White,
                point: None,
            },
        );
    }

    #[test]
    fn converts_unfinished_live_game() {
        let document =
            new_game_document(19, Some("Black".to_owned()), Some("White".to_owned()), 6.5)
                .expect("create live game");

        let record = played_game_record(&document).expect("convert live game");

        assert!(record.metadata.result.is_none());
        assert!(record.moves.is_empty());
    }

    #[test]
    fn rejects_non_playable_document() {
        let document = new_position_document(19).expect("create position");

        let error = played_game_record(&document).expect_err("position is not a played game");

        assert_eq!(error, "the loaded document is not a game being played",);
    }

    #[test]
    fn played_game_source_locators_are_unique() {
        let first = new_game_document(19, Some("Black".to_owned()), Some("White".to_owned()), 6.5)
            .expect("create first game");

        let second = new_game_document(19, Some("Black".to_owned()), Some("White".to_owned()), 6.5)
            .expect("create second game");

        assert_ne!(first.played_source_locator, second.played_source_locator,);
    }

    #[test]
    fn opened_study_with_late_setup_cannot_be_added_to_my_games() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("setup.sgf");
        fs::write(&source, "(;SZ[19];B[dd];AW[qq];W[pp])").unwrap();
        let document = load_sgf_document(source.to_str().unwrap()).unwrap();
        let error = opened_game_record(&document).unwrap_err();
        assert!(error.contains("AW setup after move 1"));
        assert!(error.contains("Study"));
    }

    #[test]
    fn opened_game_import_preserves_main_line_metadata_and_is_idempotent() {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("bermuda-opened-{unique}"));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("personal.sgf");
        let sgf = "(;GM[1]FF[4]SZ[19]PB[Black Player]PW[White Player]DT[2026-10-26]EV[Club]RE[B+R]KM[6.5];B[dd](;W[pp])(;W[qq]))";
        fs::write(&source, sgf).unwrap();
        let mut document = load_sgf_document(source.to_str().unwrap()).unwrap();
        // The visible replay can be shorter than the recorded main line.
        document.positions.truncate(1);
        let record = opened_game_record(&document).unwrap();
        assert_eq!(record.moves.len(), 2);
        assert_eq!(record.metadata.black_player.as_deref(), Some("Black Player"));
        assert_eq!(record.metadata.white_player.as_deref(), Some("White Player"));
        assert_eq!(record.metadata.date.as_deref(), Some("2026-10-26"));
        assert_eq!(record.metadata.event.as_deref(), Some("Club"));
        assert_eq!(record.metadata.result.as_deref(), Some("B+R"));
        let board = Board::new(19).unwrap();
        assert_eq!(record.moves[1].point, Some(board.point(15, 15).unwrap()));
        let project = ProjectManager::new().create("Test", &root.join("project")).unwrap();
        let locator = bermuda::canonical_hash_hex(&record).unwrap();
        let first = import_personal_record(&project, "Imported personal games", "1", &locator, &record).unwrap();
        let second = import_personal_record(&project, "Imported personal games", "1", &locator, &record).unwrap();
        assert_eq!(first, second);
        let connection = bermuda::database::open(&project.database_root()).unwrap();
        let counts: (i64, i64, i64) = connection.query_row(
            "SELECT (SELECT COUNT(*) FROM games), (SELECT COUNT(*) FROM game_sources), (SELECT COUNT(*) FROM indexed_games)",
            [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        assert_eq!(counts, (1, 1, 1));
        assert_eq!(fs::read_to_string(&source).unwrap(), sgf);
        drop(connection);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn adds_finished_game_once_and_indexes_it() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        let root =
            std::env::temp_dir().join(format!("bermuda-my-games-{unique}-{}", std::process::id()));

        let manager = ProjectManager::new();

        let project = manager
            .create("My Games Test", &root)
            .expect("create personal project");

        let mut document =
            new_game_document(19, Some("Black".to_owned()), Some("White".to_owned()), 6.5)
                .expect("create live game");

        let point = document.positions[0]
            .board
            .point(3, 3)
            .expect("board point");

        append_game_move(
            &mut document,
            Move {
                colour: Colour::Black,
                point: Some(point),
            },
        )
        .expect("play move");

        document.finished = true;
        document.result = Some("B+R".to_owned());

        let first_game_id =
            add_played_document_to_project(&document, &project).expect("first Add to My Games");

        /*
         * Same session, same source locator: this must be idempotent.
         */
        let second_game_id =
            add_played_document_to_project(&document, &project).expect("second Add to My Games");

        assert_eq!(first_game_id, second_game_id,);

        let connection =
            bermuda::database::open(&project.database_root()).expect("open personal database");

        let game_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM games", [], |row| row.get(0))
            .expect("count games");

        let source_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM game_sources", [], |row| row.get(0))
            .expect("count sources");

        let indexed_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM indexed_games", [], |row| row.get(0))
            .expect("count indexed games");

        let position_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM exact_positions", [], |row| row.get(0))
            .expect("count indexed positions");

        assert_eq!(game_count, 1);
        assert_eq!(source_count, 1);
        assert_eq!(indexed_count, 1);

        /*
         * Initial position + one move.
         */
        assert_eq!(position_count, 2);

        drop(connection);

        fs::remove_dir_all(&root).expect("remove personal test project");
    }

    #[test]
    fn refuses_to_add_unfinished_live_game() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        let root = std::env::temp_dir().join(format!(
            "bermuda-my-games-unfinished-{unique}-{}",
            std::process::id()
        ));

        let manager = ProjectManager::new();

        let project = manager
            .create("My Games Test", &root)
            .expect("create personal project");

        let document =
            new_game_document(19, Some("Black".to_owned()), Some("White".to_owned()), 6.5)
                .expect("create live game");

        let error = add_played_document_to_project(&document, &project)
            .expect_err("unfinished game must not be added");

        assert_eq!(error, "finish the game before adding it to My Games");

        fs::remove_dir_all(&root).expect("remove personal test project");
    }
}

#[cfg(test)]
mod orientation_tests {
    use super::*;

    #[test]
    fn sgf_and_qml_share_top_origin_coordinates() {
        let collection = parse_collection(b"(;SZ[19];B[po])").unwrap();
        let record = extract_main_variation(&collection).unwrap();
        let states = replay_positions(&record).unwrap();
        let board = &states.last().unwrap().board;
        let stones: serde_json::Value =
            serde_json::from_str(&board_stones_json(board).to_string()).unwrap();
        assert_eq!(stones[0]["x"], 15);
        assert_eq!(stones[0]["y"], 14); // Q5, not Q15
        assert_eq!(qml_y_to_core(19, 14).unwrap(), 14);
        assert_eq!(core_y_to_qml(19, 14), 14);
        assert!(qml_y_to_core(19, 19).is_err());
    }
}

// Conservative interactive defaults; the request supplies visits, rules and komi.
// Custom configurations remain separate and are never overwritten.
const BERMUDA_ANALYSIS_CONFIG: &str = "logToStderr = true\nnumAnalysisThreads = 1\nnumSearchThreadsPerAnalysisThread = 4\nnnMaxBatchSize = 4\nnnCacheSizePowerOfTwo = 18\nnnMutexPoolSizePowerOfTwo = 14\n";

#[cfg(test)]
mod katago_setup_tests {
    use super::*;
    use bermuda::AnalysisPoint;

    #[test]
    fn engine_vertex_names_keep_gtp_orientation() {
        for (x, y, expected) in [(0, 0, "A1"), (16, 3, "R4"), (3, 15, "D16"), (18, 18, "T19")] {
            let vertex = AnalysisVertex::Point(AnalysisPoint { x, y });
            assert_eq!(analysis_vertex_name(&vertex, 19).unwrap(), expected);
        }
        let invalid = AnalysisVertex::Point(AnalysisPoint { x: 0, y: 19 });
        assert!(analysis_vertex_name(&invalid, 19).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn why_not_this_uses_the_selected_remote_engine_for_a_remote_run() {
        use bermuda::game_analysis::{
            AnalysisStore, analyse_candidate, analyse_game_with, identify_run,
        };
        use std::{os::unix::fs::PermissionsExt, sync::atomic::AtomicBool};
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("forwarder");
        fs::write(&program, r#"#!/usr/bin/env python3
import sys,json
for line in sys.stdin:
 r=json.loads(line)
 if r.get('action')=='query_version':
  print(json.dumps({'id':r['id'],'action':'query_version','version':'1.18.1','identity':{'network':'kata1-b18','network_sha256':'net','analysis_config_sha256':'cfg'}}),flush=True)
  continue
 if r.get('action'): continue
 turn=len(r['moves'])
 print(json.dumps({'id':r['id'],'turnNumber':turn,'isDuringSearch':False,'rootInfo':{'currentPlayer':'B' if turn%2==0 else 'W','visits':r['maxVisits'],'scoreLead':1,'winrate':0.5},'moveInfos':[{'move':'pass','order':1,'visits':8,'scoreLead':2,'winrate':0.7},{'move':'D4','order':0,'visits':2,'scoreLead':1,'winrate':0.5,'pv':['D4']}]}),flush=True)
"#).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let moved = temp.path().join("moved-forwarder");
        fs::copy(&program, &moved).unwrap();
        let selected = |path: &Path| {
            remote_engine_in(
                &QString::from(path.to_str().unwrap()),
                &QString::from("cloud"),
                temp.path(),
            )
        };

        // A remote analysis of position 1.
        let config = selected(&program).unwrap();
        let request = AnalysisRequest {
            id: String::new(),
            board_size: 19,
            rules: "japanese".into(),
            komi: 6.5,
            initial_stones: vec![],
            initial_player: Colour::Black,
            moves: vec![
                bermuda::AnalysisMove {
                    colour: Colour::Black,
                    vertex: AnalysisVertex::Pass,
                },
                bermuda::AnalysisMove {
                    colour: Colour::White,
                    vertex: AnalysisVertex::Pass,
                },
            ],
            max_visits: 10,
        };
        let stop = AtomicBool::new(false);
        let store = AnalysisStore::open(&temp.path().join("analysis.sqlite3")).unwrap();
        let (run, engine) =
            identify_run(request, "Game".into(), &config, &stop, Some(1), &mut |_| {}).unwrap();
        let run = analyse_game_with(
            run,
            engine,
            &config,
            &store,
            &stop,
            |_, _| true,
            &mut |_| {},
        )
        .unwrap();
        assert!(run.complete());

        // Why not this, with the remote engine selected (its program has moved).
        let config =
            candidate_configuration(&run.provenance, Some(selected(&moved)), temp.path()).unwrap();
        assert_eq!(config.executable, moved.canonicalize().unwrap());
        let refined = analyse_candidate(
            &run.run_id,
            1,
            AnalysisVertex::Pass,
            100,
            &config,
            &store,
            &stop,
        )
        .unwrap();
        assert_eq!(refined.refinements[0].candidate.visits, 100);

        let report: serde_json::Value = serde_json::from_str(&whole_game_report(&refined)).unwrap();
        let row = &report["results"][1];
        assert_eq!(row["preferred_index"], 1);
        assert_eq!(row["candidates"][0]["ranking_visits"], 8);
        assert_eq!(row["candidates"][0]["visits"], 100);
        assert_eq!(row["candidates"][0]["order"], 1);
        assert_eq!(row["candidates"][1]["visits"], 2);
        let d4 = AnalysisVertex::Point(AnalysisPoint { x: 3, y: 3 });
        assert_eq!(refined.refinements[0].candidate.principal_variation, [AnalysisVertex::Pass, d4]);
        assert!(format_katago_analysis(&refined.results[0], 19).unwrap().starts_with("Suggested: D4 "));

        // With a local engine selected, or the remote engine's program missing.
        assert_eq!(
            candidate_configuration(&run.provenance, None, temp.path()).unwrap_err(),
            "This analysis was made with the remote engine \"cloud\". Choose it in Set up KataGo to deepen a candidate."
        );
        let missing = temp.path().join("missing");
        assert!(
            candidate_configuration(&run.provenance, Some(selected(&missing)), temp.path())
                .is_err()
        );
        assert_eq!(
            remote_engine_in(
                &QString::from(program.to_str().unwrap()),
                &QString::from(" "),
                temp.path()
            )
            .unwrap_err(),
            "Give the remote engine a name in Set up KataGo"
        );
        assert_eq!(
            remote_engine_in(&QString::from(" "), &QString::from("cloud"), temp.path())
                .unwrap_err(),
            "Choose the remote engine's program in Set up KataGo"
        );
    }
}

impl Drop for BermudaAppRust {
    fn drop(&mut self) {
        if let Some(cancel) = &self.katago_install_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

/// The KataGo setup saved by QML: local files, or a remote engine when
/// `engine` is "remote" (an absent setting means local).
pub(crate) struct KataGoSelection<'a> {
    pub executable: &'a QString,
    pub model: &'a QString,
    pub config: &'a QString,
    pub engine: &'a QString,
    pub remote_name: &'a QString,
}

/// The user's name for the selected remote engine, or `None` for a local engine.
fn remote_engine_name(engine: &QString, remote_name: &QString) -> Result<Option<String>, String> {
    if engine.to_string().trim() != "remote" {
        return Ok(None);
    }
    let name = remote_name.to_string().trim().to_owned();
    if name.is_empty() {
        return Err("Give the remote engine a name in Set up KataGo".into());
    }
    Ok(Some(name))
}

/// The remote engine selected in KataGo setup, if one is, for resuming or
/// deepening remote analysis. Its program may have moved since.
pub(crate) fn selected_remote_engine(
    executable: &QString,
    engine: &QString,
    remote_name: &QString,
) -> Option<Result<KataGoConfiguration, String>> {
    if engine.to_string().trim() != "remote" {
        return None;
    }
    Some(katago_working_directory().and_then(|working| {
        fs::create_dir_all(&working).map_err(|e| e.to_string())?;
        remote_engine_in(executable, remote_name, &working)
    }))
}

fn remote_engine_in(
    executable: &QString,
    remote_name: &QString,
    working: &Path,
) -> Result<KataGoConfiguration, String> {
    let (empty, engine) = (QString::default(), QString::from("remote"));
    selected_configuration(
        &KataGoSelection {
            executable,
            model: &empty,
            config: &empty,
            engine: &engine,
            remote_name,
        },
        working,
    )
}

/// The engine for a deeper candidate search: a local run's own files, as
/// before, or the remote engine selected now for a remote run. Whether it is
/// still the same engine is checked when it has been identified.
pub(crate) fn candidate_configuration(
    provenance: &bermuda::game_analysis::Provenance,
    remote: Option<Result<KataGoConfiguration, String>>,
    working: &Path,
) -> Result<KataGoConfiguration, String> {
    let current = match (&provenance.remote, remote) {
        (Some(_), Some(selected)) => Some(selected?),
        _ => None,
    };
    let name = provenance
        .remote
        .as_ref()
        .map(|remote| remote.name.as_str())
        .unwrap_or_default();
    bermuda::game_analysis::configuration_for_run(provenance, current.as_ref(), working).ok_or_else(
        || {
            format!(
                "This analysis was made with the remote engine \"{name}\". \
                 Choose it in Set up KataGo to deepen a candidate."
            )
        },
    )
}

/// Show what the engine is doing while a review waits for it, unless pausing.
fn show_engine_wait(
    qt_thread: &cxx_qt::CxxQtThread<ffi::BermudaApp>,
    stop: &AtomicBool,
    status: &str,
) {
    if stop.load(Ordering::Relaxed) {
        return;
    }
    let status = status.to_owned();
    let _ =
        qt_thread.queue(move |mut app| app.as_mut().set_whole_game_status(QString::from(status)));
}

pub(crate) fn review_configuration(selection: &KataGoSelection) -> Result<KataGoConfiguration, String> {
    let working = katago_working_directory()?;
    fs::create_dir_all(&working).map_err(|e| e.to_string())?;
    selected_configuration(selection, &working)
}

fn selected_configuration(selection: &KataGoSelection, working: &Path) -> Result<KataGoConfiguration, String> {
    let remote_name = remote_engine_name(selection.engine, selection.remote_name)?;
    let mut executable = match remote_name {
        Some(_) => remote_program_path(selection.executable)?,
        None => katago_executable_path(selection.executable)?,
    };
    if !executable.is_absolute() && executable.components().count() == 1 {
        let name = executable.clone();
        executable = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .flat_map(|dir| {
                let path = dir.join(&name);
                let mut paths = vec![path.clone()];
                if cfg!(windows) && path.extension().is_none() { paths.push(path.with_extension("exe")); }
                paths
            }).find(|p| p.is_file()).ok_or("KataGo executable was not found on PATH")?;
    }
    let executable = executable.canonicalize().map_err(|e| e.to_string())?;
    if let Some(name) = remote_name {
        return Ok(KataGoConfiguration::remote(executable, name, working));
    }
    let configuration = KataGoConfiguration::new(executable,
        configured_katago_file("BERMUDA_KATAGO_MODEL", selection.model, "model")?.canonicalize().map_err(|e| e.to_string())?,
        configured_katago_file("BERMUDA_KATAGO_CONFIG", selection.config, "configuration")?.canonicalize().map_err(|e| e.to_string())?, working);
    Ok(configuration)
}
