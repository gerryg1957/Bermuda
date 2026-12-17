#![allow(clippy::too_many_arguments)]
use cxx_qt::{CxxQtType, Threading};
use std::{fmt::Display, path::Path, pin::Pin};

use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};

use bermuda::{
    game_list::{
        GameColumn, GameListQuery, GameResultFilter, PersonalResultFilter, PlayerColour, SortField,
    },
    project_manager::ProjectManager,
};

pub(crate) use crate::search_result_model::SearchResultModelRust;

#[allow(non_camel_case_types)]
type QHash_i32_QByteArray = QHash<QHashPair_i32_QByteArray>;

const GAME_ID_ROLE: i32 = 0x0100;
const BLACK_PLAYER_ROLE: i32 = GAME_ID_ROLE + 1;
const WHITE_PLAYER_ROLE: i32 = GAME_ID_ROLE + 2;
const BLACK_RANK_ROLE: i32 = GAME_ID_ROLE + 3;
const WHITE_RANK_ROLE: i32 = GAME_ID_ROLE + 4;
const PLAYED_DATE_ROLE: i32 = GAME_ID_ROLE + 5;
const RESULT_ROLE: i32 = GAME_ID_ROLE + 6;
const EVENT_ROLE: i32 = GAME_ID_ROLE + 7;
const KOMI_ROLE: i32 = GAME_ID_ROLE + 8;
const HANDICAP_ROLE: i32 = GAME_ID_ROLE + 9;
const GAME_SOURCE_ID_ROLE: i32 = GAME_ID_ROLE + 10;
const PAIRED_ROLE: i32 = GAME_ID_ROLE + 12;
const REMOVAL_KEY_ROLE: i32 = GAME_ID_ROLE + 13;
const WINNER_ROLE: i32 = GAME_ID_ROLE + 11;

#[derive(Clone, Debug, Default)]
struct GameListRow {
    game_id: i64,
    game_source_id: i64,
    paired: bool,
    removal_key: String,
    black_player: String,
    white_player: String,
    black_rank: String,
    white_rank: String,
    played_date: String,
    winner: String,
    matching_count: i64,
    result: String,
    event: String,
    komi: String,
    handicap: String,
}

#[derive(Default)]
pub struct GameListModelRust {
    rows: Vec<GameListRow>,
    database_name: QString,
    database_game_count: i64,
    matching_count: i64,
    error_message: QString,
    loading: bool,
    loading_more: bool,
    has_more: bool,
    load_generation: u64,
    occurrence_mode: bool,
    project_path: String,
    query: Option<GameListQuery>,
    analysis_status_json: QString,
    analysis_error: QString,
    analysis_loading: bool,
}

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++Qt" {
        include!(<QtCore/QAbstractListModel>);

        #[qobject]
        type QAbstractListModel;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qbytearray.h");
        include!("cxx-qt-lib/qhash.h");
        include!("cxx-qt-lib/qmodelindex.h");
        include!("cxx-qt-lib/qstring.h");
        include!("cxx-qt-lib/qvariant.h");

        type QByteArray = cxx_qt_lib::QByteArray;
        type QHash_i32_QByteArray = super::QHash_i32_QByteArray;
        type QModelIndex = cxx_qt_lib::QModelIndex;
        type QString = cxx_qt_lib::QString;
        type QVariant = cxx_qt_lib::QVariant;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QAbstractListModel]
        #[qproperty(QString, error_message)]
        #[qproperty(QString, database_name)]
        #[qproperty(i64, database_game_count)]
        #[qproperty(i64, matching_count)]
        #[qproperty(bool, loading)]
        #[qproperty(bool, loading_more)]
        #[qproperty(bool, has_more)]
        #[qproperty(bool, occurrence_mode)]
        #[qproperty(QString, analysis_status_json)]
        #[qproperty(QString, analysis_error)]
        #[qproperty(bool, analysis_loading)]
        type GameListModel = super::GameListModelRust;

        #[qinvokable]
        #[cxx_name = "refreshAnalysis"]
        fn refresh_analysis(self: Pin<&mut GameListModel>) -> bool;

        #[qinvokable]
        #[cxx_name = "loadMore"]
        fn load_more(self: Pin<&mut GameListModel>) -> bool;

        #[qinvokable]
        #[cxx_name = "loadProject"]
        fn load_project(self: Pin<&mut GameListModel>, project_path: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "loadSortedProject"]
        fn load_sorted_project(
            self: Pin<&mut GameListModel>,
            project_path: &QString,
            column: &QString,
            ascending: bool,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "loadFilteredProject"]
        fn load_filtered_project(
            self: Pin<&mut GameListModel>,
            project_path: &QString,
            column: &QString,
            ascending: bool,
            then_column: &QString,
            then_ascending: bool,
            third_column: &QString,
            third_ascending: bool,
            player: &QString,
            versus: &QString,
            colour: &QString,
            event: &QString,
            date_from: &QString,
            date_to: &QString,
            result: &QString,
            partial_names: bool,
            personal_result: i32,
        ) -> bool;

        #[qsignal]
        #[cxx_name = "loadFinished"]
        fn load_finished(self: Pin<&mut GameListModel>, success: bool);

        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &GameListModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &GameListModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &GameListModel) -> QHash_i32_QByteArray;

        #[inherit]
        #[rust_name = "begin_reset_model"]
        fn beginResetModel(self: Pin<&mut GameListModel>);

        #[inherit]
        #[rust_name = "end_reset_model"]
        fn endResetModel(self: Pin<&mut GameListModel>);

        #[inherit]
        #[rust_name = "begin_insert_rows"]
        fn beginInsertRows(
            self: Pin<&mut GameListModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[inherit]
        #[rust_name = "end_insert_rows"]
        fn endInsertRows(self: Pin<&mut GameListModel>);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QAbstractListModel]
        #[qproperty(QString, error_message)]
        #[qproperty(QString, next_move_distribution_json)]
        #[qproperty(QString, outcome_summary_json)]
        #[qproperty(i32, total_occurrences)]
        #[qproperty(bool, search_in_progress)]
        #[qproperty(bool, occurrence_load_in_progress)]
        #[qproperty(bool, cancel_requested)]
        #[qproperty(bool, search_cancelled)]
        #[qproperty(i32, games_examined)]
        #[qproperty(i32, total_games)]
        #[qproperty(i32, matching_games)]
        #[qproperty(i32, matches_found)]
        type SearchResultModel = super::SearchResultModelRust;

        #[qinvokable]
        #[cxx_name = "searchProject"]
        fn search_project(
            self: Pin<&mut SearchResultModel>,
            project_path: &QString,
            board_size: i32,
            stones_json: &QString,
            left: i32,
            bottom: i32,
            width: i32,
            height: i32,
            include_handicap_games: bool,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "clearResults"]
        fn clear_results(self: Pin<&mut SearchResultModel>);

        #[qinvokable]
        #[cxx_name = "filterResults"]
        fn filter_results(
            self: Pin<&mut SearchResultModel>,
            player: &QString,
            versus: &QString,
            colour: &QString,
            event: &QString,
            date_from: &QString,
            date_to: &QString,
            result: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "sortResults"]
        fn sort_results(
            self: Pin<&mut SearchResultModel>,
            column: &QString,
            ascending: bool,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "filterContinuationAtOccurrence"]
        fn filter_continuation_at_occurrence(
            self: Pin<&mut SearchResultModel>,
            board_x: i32,
            core_y: i32,
            left: i32,
            bottom: i32,
            transformation: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "continuationAtOccurrenceIsSelected"]
        fn continuation_at_occurrence_is_selected(
            self: Pin<&mut SearchResultModel>,
            board_x: i32,
            core_y: i32,
            left: i32,
            bottom: i32,
            transformation: &QString,
        ) -> bool;

        #[qinvokable]
        #[cxx_name = "continuationGameCountAtOccurrence"]
        fn continuation_game_count_at_occurrence(
            self: Pin<&mut SearchResultModel>,
            board_x: i32,
            core_y: i32,
            left: i32,
            bottom: i32,
            transformation: &QString,
        ) -> i32;

        #[qinvokable]
        #[cxx_name = "continuationOutcomeSummaryAtOccurrence"]
        fn continuation_outcome_summary_at_occurrence(
            self: Pin<&mut SearchResultModel>,
            board_x: i32,
            core_y: i32,
            left: i32,
            bottom: i32,
            transformation: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "clearContinuationFilter"]
        fn clear_continuation_filter(self: Pin<&mut SearchResultModel>);

        #[qinvokable]
        #[cxx_name = "cancelSearch"]
        fn cancel_search(self: Pin<&mut SearchResultModel>);

        #[qinvokable]
        #[cxx_name = "loadOccurrences"]
        fn load_occurrences(self: Pin<&mut SearchResultModel>, row_number: i32) -> bool;

        #[qsignal]
        #[cxx_name = "occurrencesLoaded"]
        fn occurrences_loaded(
            self: Pin<&mut SearchResultModel>,
            row_number: i32,
            occurrences_json: QString,
            error_message: QString,
        );

        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &SearchResultModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &SearchResultModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &SearchResultModel) -> QHash_i32_QByteArray;

        #[inherit]
        #[rust_name = "begin_reset_model"]
        fn beginResetModel(self: Pin<&mut SearchResultModel>);

        #[inherit]
        #[rust_name = "end_reset_model"]
        fn endResetModel(self: Pin<&mut SearchResultModel>);
    }

    impl cxx_qt::Threading for GameListModel {}
    impl cxx_qt::Threading for SearchResultModel {}
}

impl ffi::GameListModel {
    fn refresh_analysis(mut self: Pin<&mut Self>) -> bool {
        if self.rust().analysis_loading || self.rust().loading || self.rust().loading_more
            || self.rust().project_path.is_empty() { return false; }
        let path = self.rust().project_path.clone();
        let generation = self.rust().load_generation;
        let row_count = self.rust().rows.len();
        let ids: std::collections::BTreeSet<_> = self.rust().rows.iter().map(|row| row.game_id).collect();
        self.as_mut().set_analysis_loading(true);
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<_> {
                let project = ProjectManager::new().open(&path)?;
                let games = project.game_store()?;
                let mut positions = Vec::new();
                for id in &ids {
                    let states = games.positions(*id)?;
                    positions.push(bermuda::analysis_position_from_states(&states, states.len().saturating_sub(1))?);
                }
                let analysis = crate::app::katago_working_directory().map_err(anyhow::Error::msg)?
                    .join("game-analysis.sqlite3");
                let catalogue = project.catalogue()?;
                let komis = ids.iter().map(|id| Ok(catalogue.get(*id)?.komi)).collect::<anyhow::Result<Vec<_>>>()?;
                let coverage = bermuda::game_analysis::AnalysisStore::coverage_with_komi(&analysis, &positions, &komis)?;
                let mut states = serde_json::Map::new();
                for (id, saved) in ids.into_iter().zip(coverage) {
                    states.insert(id.to_string(), saved.map(|s| serde_json::json!({
                        "version_changed": s.version_changed,
                        "different": !s.compatible,
                        "state": if s.completed >= s.total { "complete" } else { "partial" },
                        "completed": s.completed, "total": s.total, "run_id": s.run_id
                    })).unwrap_or_else(|| serde_json::json!({"state": "none"})));
                }
                Ok(serde_json::Value::Object(states).to_string())
            })();
            let _ = qt_thread.queue(move |mut model| {
                model.as_mut().set_analysis_loading(false);
                if model.rust().load_generation != generation || model.rust().rows.len() != row_count {
                    model.as_mut().refresh_analysis();
                    return;
                }
                match result {
                    Ok(json) => {
                        model.as_mut().set_analysis_status_json(QString::from(json));
                        model.as_mut().set_analysis_error(QString::default());
                    }
                    Err(error) => {
                        model.as_mut().set_analysis_status_json(QString::from("{}"));
                        model.as_mut().set_analysis_error(QString::from(error.to_string()));
                    }
                }
            });
        });
        true
    }

    fn row_count(&self, parent: &QModelIndex) -> i32 {
        if parent.is_valid() {
            return 0;
        }

        i32::try_from(self.rust().rows.len()).unwrap_or(i32::MAX)
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        if !index.is_valid() {
            return QVariant::default();
        }

        let row_number = index.row();

        if row_number < 0 {
            return QVariant::default();
        }

        let Some(row) = self.rust().rows.get(row_number as usize) else {
            return QVariant::default();
        };

        match role {
            GAME_ID_ROLE => QVariant::from(&row.game_id),
            BLACK_PLAYER_ROLE => QVariant::from(&QString::from(&row.black_player)),
            WHITE_PLAYER_ROLE => QVariant::from(&QString::from(&row.white_player)),
            BLACK_RANK_ROLE => QVariant::from(&QString::from(&row.black_rank)),
            WHITE_RANK_ROLE => QVariant::from(&QString::from(&row.white_rank)),
            PLAYED_DATE_ROLE => QVariant::from(&QString::from(&row.played_date)),
            WINNER_ROLE => QVariant::from(&QString::from(&row.winner)),
            RESULT_ROLE => QVariant::from(&QString::from(&row.result)),
            EVENT_ROLE => QVariant::from(&QString::from(&row.event)),
            KOMI_ROLE => QVariant::from(&QString::from(&row.komi)),
            HANDICAP_ROLE => QVariant::from(&QString::from(&row.handicap)),
            PAIRED_ROLE => QVariant::from(&row.paired),
            REMOVAL_KEY_ROLE => QVariant::from(&QString::from(&row.removal_key)),
            GAME_SOURCE_ID_ROLE => QVariant::from(&row.game_source_id),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash_i32_QByteArray {
        let mut roles = QHash_i32_QByteArray::default();

        roles.insert(GAME_ID_ROLE, QByteArray::from("gameId"));
        roles.insert(BLACK_PLAYER_ROLE, QByteArray::from("blackPlayer"));
        roles.insert(WHITE_PLAYER_ROLE, QByteArray::from("whitePlayer"));
        roles.insert(BLACK_RANK_ROLE, QByteArray::from("blackRank"));
        roles.insert(WHITE_RANK_ROLE, QByteArray::from("whiteRank"));
        roles.insert(PLAYED_DATE_ROLE, QByteArray::from("playedDate"));
        roles.insert(WINNER_ROLE, QByteArray::from("winner"));
        roles.insert(RESULT_ROLE, QByteArray::from("result"));
        roles.insert(EVENT_ROLE, QByteArray::from("event"));
        roles.insert(KOMI_ROLE, QByteArray::from("komi"));
        roles.insert(HANDICAP_ROLE, QByteArray::from("handicap"));
        roles.insert(PAIRED_ROLE, QByteArray::from("pairedSources"));
        roles.insert(REMOVAL_KEY_ROLE, QByteArray::from("removalKey"));
        roles.insert(GAME_SOURCE_ID_ROLE, QByteArray::from("gameSourceId"));

        roles
    }

    fn load_project(mut self: Pin<&mut Self>, project_path: &QString) -> bool {
        self.as_mut()
            .load_with_query(project_path, GameListQuery::default())
    }

    fn load_sorted_project(
        mut self: Pin<&mut Self>,
        project_path: &QString,
        column: &QString,
        ascending: bool,
    ) -> bool {
        let column_name = column.to_string();

        let game_column = match column_name.as_str() {
            "black" => GameColumn::BlackPlayer,
            "white" => GameColumn::WhitePlayer,
            "date" => GameColumn::Date,
            "result" => GameColumn::Result,
            "event" => GameColumn::Event,

            _ => {
                self.as_mut().rust_mut().error_message =
                    QString::from(format!("unknown sort column: {column_name}"));

                return false;
            }
        };

        let primary_sort = if ascending {
            SortField::ascending(game_column)
        } else {
            SortField::descending(game_column)
        };

        let query = GameListQuery {
            sort_fields: vec![primary_sort],
            ..GameListQuery::default()
        };

        self.as_mut().load_with_query(project_path, query)
    }

    fn load_filtered_project(
        mut self: Pin<&mut Self>,
        project_path: &QString,
        column: &QString,
        ascending: bool,
        then_column: &QString,
        then_ascending: bool,
        third_column: &QString,
        third_ascending: bool,
        player: &QString,
        versus: &QString,
        colour: &QString,
        event: &QString,
        date_from: &QString,
        date_to: &QString,
        result: &QString,
        partial_names: bool,
        personal_result: i32,
    ) -> bool {
        let mut sort_fields = Vec::new();
        let mut seen_columns = Vec::new();

        for (sort_column, sort_ascending) in [
            (column, ascending),
            (then_column, then_ascending),
            (third_column, third_ascending),
        ] {
            let column_name = sort_column.to_string();
            let column_name = column_name.trim();

            if column_name.is_empty() || column_name == "none" {
                continue;
            }

            if seen_columns
                .iter()
                .any(|seen: &String| seen.as_str() == column_name)
            {
                continue;
            }

            let game_column = match column_name {
                "black" => GameColumn::BlackPlayer,
                "white" => GameColumn::WhitePlayer,
                "date" => GameColumn::Date,
                "result" => GameColumn::Result,
                "event" => GameColumn::Event,

                _ => {
                    self.as_mut().set_error_message(QString::from(format!(
                        "unknown sort column: {column_name}"
                    )));
                    return false;
                }
            };

            let sort_field = if sort_ascending {
                SortField::ascending(game_column)
            } else {
                SortField::descending(game_column)
            };

            seen_columns.push(column_name.to_owned());
            sort_fields.push(sort_field);
        }

        if sort_fields.is_empty() {
            sort_fields = GameListQuery::default().sort_fields;
        }

        let colour_name = colour.to_string();

        let player_colour = match colour_name.as_str() {
            "black" => PlayerColour::Black,
            "white" => PlayerColour::White,
            "either" => PlayerColour::Either,

            _ => {
                self.as_mut().set_error_message(QString::from(format!(
                    "unknown player colour filter: {colour_name}"
                )));
                return false;
            }
        };

        let result_name = result.to_string();

        let result_filter = match result_name.as_str() {
            "any" => GameResultFilter::Any,
            "black-win" => GameResultFilter::BlackWin,
            "white-win" => GameResultFilter::WhiteWin,
            "jigo" => GameResultFilter::Jigo,
            "void" => GameResultFilter::Void,

            _ => {
                self.as_mut().set_error_message(QString::from(format!(
                    "unknown game result filter: {result_name}"
                )));
                return false;
            }
        };

        fn optional_filter(value: &QString) -> Option<String> {
            let value = value.to_string();
            let value = value.trim();

            (!value.is_empty()).then(|| value.to_owned())
        }

        let query = GameListQuery {
            partial_names,
            player: optional_filter(player),
            versus: optional_filter(versus),
            colour: player_colour,
            event: optional_filter(event),
            date_from: optional_filter(date_from),
            date_to: optional_filter(date_to),
            result: result_filter,
            personal_result: match personal_result {
                1 => PersonalResultFilter::Win,
                2 => PersonalResultFilter::Loss,
                3 => PersonalResultFilter::Draw,
                4 => PersonalResultFilter::Unknown,
                _ => PersonalResultFilter::All,
            },
            sort_fields,
            ..GameListQuery::default()
        };

        self.as_mut().load_with_query(project_path, query)
    }

    fn load_with_query(
        mut self: Pin<&mut Self>,
        project_path: &QString,
        mut query: GameListQuery,
    ) -> bool {
        let path = project_path.to_string();
        self.as_mut().set_database_name(QString::default());
        self.as_mut().set_database_game_count(0);
        self.as_mut().set_matching_count(0);

        /*
         * Catalogue queries are deliberately paged. GameListQuery's default
         * limit is the catalogue page size; do not replace it with u32::MAX.
         */
        query.offset = 0;
        let page_limit = query.limit;

        if path.trim().is_empty() {
            self.as_mut().set_loading(false);
            self.as_mut().set_loading_more(false);
            self.as_mut().set_has_more(false);
            return false;
        }

        let generation = {
            let mut rust = self.as_mut().rust_mut();

            rust.load_generation = rust.load_generation.wrapping_add(1);
            rust.project_path = path.clone();
            rust.query = Some(query.clone());

            rust.load_generation
        };

        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_analysis_status_json(QString::from("{}"));
        self.as_mut().set_analysis_error(QString::default());
        self.as_mut().set_loading(true);
        self.as_mut().set_loading_more(false);
        self.as_mut().set_has_more(false);

        let occurrence_mode = self.rust().occurrence_mode;
        let qt_thread = self.qt_thread();

        std::thread::spawn(move || {
            let result = load_catalogue_page(&path, &query, occurrence_mode).and_then(|rows| {
                let project = ProjectManager::new()
                    .open(&path)
                    .map_err(|e| e.to_string())?;
                // Count canonical games, not sources, filtered rows or loaded pages.
                // This runs in the worker and does not load the corpus into memory.
                let connection =
                    bermuda::database::open(&project.database_root()).map_err(|e| e.to_string())?;
                let count: i64 = connection
                    .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
                    .map_err(|e| e.to_string())?;
                // A cleanup failure must not prevent browsing the surviving games.
                let mut warning = String::new();
                if occurrence_mode {
                    if let Err(error) = project.game_store().and_then(|mut store| store.recover_removals()) {
                        warning = format!("Could not finish cleanup for a previous removal. {error:#}");
                    }
                }
                Ok((rows, project.name().to_owned(), count, warning))
            });

            let _ = qt_thread.queue(move |mut model| {
                if model.rust().load_generation != generation {
                    return;
                }

                match result {
                    Ok((rows, name, count, warning)) => {
                        model.as_mut().set_database_name(QString::from(name));
                        model.as_mut().set_database_game_count(count);
                        let matches = rows.first().map_or(0, |r| r.matching_count);
                        model.as_mut().set_matching_count(matches);
                        let has_more = if occurrence_mode {
                            matches > rows.len() as i64
                        } else {
                            page_limit > 0 && rows.len() == page_limit as usize
                        };

                        model.as_mut().begin_reset_model();
                        model.as_mut().rust_mut().rows = rows;
                        model.as_mut().end_reset_model();

                        model.as_mut().set_has_more(has_more);
                        model.as_mut().set_error_message(QString::from(warning));
                        model.as_mut().set_loading(false);
                        model.as_mut().load_finished(true);
                    }

                    Err(error) => {
                        model.as_mut().begin_reset_model();
                        model.as_mut().rust_mut().rows.clear();
                        model.as_mut().end_reset_model();

                        model.as_mut().set_has_more(false);
                        model.as_mut().set_error_message(QString::from(error));
                        model.as_mut().set_loading(false);
                        model.as_mut().load_finished(false);
                    }
                }
            });
        });

        true
    }

    fn load_more(mut self: Pin<&mut Self>) -> bool {
        if self.rust().loading || self.rust().loading_more || !self.rust().has_more {
            return false;
        }

        let (path, mut query, occurrence_mode, generation, offset) = {
            let rust = self.rust();

            let Some(query) = rust.query.clone() else {
                return false;
            };

            let Ok(offset) = u32::try_from(rust.rows.len()) else {
                self.as_mut().set_error_message(QString::from(
                    "catalogue contains too many rows to continue paging",
                ));
                self.as_mut().set_has_more(false);
                return false;
            };

            (
                rust.project_path.clone(),
                query,
                rust.occurrence_mode,
                rust.load_generation,
                offset,
            )
        };

        query.offset = offset;
        let page_limit = query.limit;

        self.as_mut().set_loading_more(true);

        let qt_thread = self.qt_thread();

        std::thread::spawn(move || {
            let result = load_catalogue_page(&path, &query, occurrence_mode);

            let _ = qt_thread.queue(move |mut model| {
                if model.rust().load_generation != generation {
                    return;
                }

                match result {
                    Ok(rows) => {
                        let has_more = if occurrence_mode {
                            rows.first().is_some_and(|row| {
                                row.matching_count > i64::from(offset) + rows.len() as i64
                            })
                        } else {
                            page_limit > 0 && rows.len() == page_limit as usize
                        };

                        if !rows.is_empty() {
                            let first = model.rust().rows.len();
                            let last = first + rows.len() - 1;

                            let (Ok(first), Ok(last)) = (i32::try_from(first), i32::try_from(last))
                            else {
                                model.as_mut().set_error_message(QString::from(
                                    "catalogue contains too many rows to append to the Qt model",
                                ));
                                model.as_mut().set_has_more(false);
                                model.as_mut().set_loading_more(false);
                                return;
                            };

                            let parent = QModelIndex::default();

                            model.as_mut().begin_insert_rows(&parent, first, last);

                            model.as_mut().rust_mut().rows.extend(rows);

                            model.as_mut().end_insert_rows();
                        }

                        model.as_mut().set_has_more(has_more);
                        model.as_mut().set_error_message(QString::default());
                        model.as_mut().set_loading_more(false);
                    }

                    Err(error) => {
                        /*
                         * Keep rows already displayed. A failed later page
                         * must not destroy a successfully loaded catalogue.
                         */
                        model.as_mut().set_has_more(false);
                        model.as_mut().set_error_message(QString::from(error));
                        model.as_mut().set_loading_more(false);
                    }
                }
            });
        });

        true
    }
}

fn load_catalogue_page(
    path: &str,
    query: &GameListQuery,
    occurrence_mode: bool,
) -> Result<Vec<GameListRow>, String> {
    ProjectManager::new()
        .open(Path::new(path))
        .and_then(|project| project.catalogue())
        .and_then(|catalogue| {
            if occurrence_mode {
                catalogue.list_occurrences(query).map(|games| {
                    games
                        .into_iter()
                        .map(|game| GameListRow {
                            game_id: game.game_id,
                            game_source_id: game.game_source_id,
                            paired: game.paired,
                            removal_key: game.removal_key,
                            matching_count: game.matching_count,
                            winner: match game.winner {
                                Some(PlayerColour::Black) => "black",
                                Some(PlayerColour::White) => "white",
                                _ => "",
                            }.to_owned(),
                            black_player: optional_text(&game.black_player_display),
                            white_player: optional_text(&game.white_player_display),
                            black_rank: optional_text(&game.black_rank),
                            white_rank: optional_text(&game.white_rank),
                            played_date: optional_text(&game.game_date),
                            result: optional_text(&game.result),
                            event: optional_text(&game.event),
                            komi: optional_number(&game.komi),
                            handicap: String::new(),
                        })
                        .collect::<Vec<_>>()
                })
            } else {
                catalogue.list(query).map(|games| {
                    games
                        .into_iter()
                        .map(|game| GameListRow {
                            game_id: game.game_id,
                            game_source_id: -1,
                            paired: false,
                            removal_key: String::new(),
                            matching_count: 0,
                            winner: String::new(),
                            black_player: optional_text(&game.black_player_display),
                            white_player: optional_text(&game.white_player_display),
                            black_rank: optional_text(&game.black_rank),
                            white_rank: optional_text(&game.white_rank),
                            played_date: optional_text(&game.game_date),
                            result: optional_text(&game.result),
                            event: optional_text(&game.event),
                            komi: optional_number(&game.komi),
                            handicap: String::new(),
                        })
                        .collect::<Vec<_>>()
                })
            }
        })
        .map_err(|error| format!("{error:#}"))
}

fn optional_text(value: &Option<String>) -> String {
    value.clone().unwrap_or_default()
}

fn optional_number<T>(value: &Option<T>) -> String
where
    T: Display,
{
    match value {
        Some(value) => value.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_catalogue_open_preserves_files_and_allows_another_project() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let manager = ProjectManager::new();
        let broken = dir.path().join("broken");
        let load = |path: &Path| {
            load_catalogue_page(path.to_str().unwrap(), &GameListQuery::default(), false)
        };
        assert!(load(&broken).is_err());
        assert!(!broken.exists());

        let project = manager.create("Broken", &broken)?;
        let metadata = bermuda::database::metadata_path(&project.database_root());
        std::fs::write(&metadata, b"invalid SQLite data")?;
        let Err(error) = load(&broken) else {
            panic!("corrupt catalogue opened");
        };
        assert!(error.contains("not a database"), "{error}");
        assert_eq!(std::fs::read(&metadata)?, b"invalid SQLite data");

        let other = manager.create("Other", dir.path().join("other"))?;
        assert!(load(other.root()).is_ok());
        Ok(())
    }
}
