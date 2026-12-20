use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QUrl};
use std::{path::Path, pin::Pin};

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
        include!("report_pdf.h");
        #[namespace = "bermuda_pdf"]
        fn save_report_pdf(json: &QString, filename: &QString) -> QString;
    }
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, minimum_loss)]
        #[qproperty(bool, busy)]
        #[qproperty(QString, games_json)]
        #[qproperty(QString, archive_json)]
        #[qproperty(QString, live_json)]
        #[qproperty(QString, weekly_preview_json)]
        #[qproperty(QString, live_error)]
        #[qproperty(QString, error_message)]
        #[qproperty(QString, notice)]
        #[qproperty(QUrl, report_url)]
        type PersonalSnapshotModel = super::PersonalSnapshotModelRust;
        #[qinvokable]
        #[cxx_name = "previewWeekly"]
        fn preview_weekly(self: Pin<&mut PersonalSnapshotModel>, project_path: &QString, today: &QString, reset: bool);
        #[qinvokable]
        #[cxx_name = "buildWeekly"]
        fn build_weekly(self: Pin<&mut PersonalSnapshotModel>, project_path: &QString, preview: &QString);
        #[qinvokable]
        fn refresh(self: Pin<&mut PersonalSnapshotModel>, project_path: &QString);
        #[qinvokable]
        #[cxx_name = "removeReport"]
        fn remove_report(self: Pin<&mut PersonalSnapshotModel>, project_path: &QString, id: i32);
        #[qinvokable]
        #[cxx_name = "removeGroup"]
        fn remove_group(self: Pin<&mut PersonalSnapshotModel>, project_path: &QString, id: i32);
        #[qinvokable]
        #[cxx_name = "createGroup"]
        fn create_group(
            self: Pin<&mut PersonalSnapshotModel>,
            project_path: &QString,
            name: &QString,
            ids: &QString,
        );
        #[qinvokable]
        #[cxx_name = "saveSnapshot"]
        fn save_snapshot(
            self: Pin<&mut PersonalSnapshotModel>,
            project_path: &QString,
            group_id: i32,
            label: &QString,
        );
        #[qinvokable]
        #[cxx_name = "savePdf"]
        fn save_pdf(self: Pin<&mut PersonalSnapshotModel>, project_path: &QString, snapshot_id: i32, filename: &QString);
        #[qinvokable]
        #[cxx_name = "openReport"]
        fn open_report(
            self: Pin<&mut PersonalSnapshotModel>,
            project_path: &QString,
            snapshot_id: i32,
        );
    }
    impl cxx_qt::Threading for PersonalSnapshotModel {}
}
#[derive(Default)]
pub struct PersonalSnapshotModelRust {
    minimum_loss: i32,
    busy: bool,
    games_json: QString,
    archive_json: QString,
    live_json: QString,
    weekly_preview_json: QString,
    live_error: QString,
    error_message: QString,
    notice: QString,
    report_url: QUrl,
}
enum Action {
    PreviewWeekly(String, bool),
    BuildWeekly(String),
    Refresh,
    RemoveReport(i64),
    RemoveGroup(i64),
    Create(String, String),
    Capture(i64, String),
    Export(i64),
    Pdf(i64, String),
}
impl ffi::PersonalSnapshotModel {
    fn preview_weekly(self: Pin<&mut Self>, path: &QString, today: &QString, reset: bool) {
        self.perform(path.to_string(), Action::PreviewWeekly(today.to_string(), reset));
    }
    fn build_weekly(self: Pin<&mut Self>, path: &QString, preview: &QString) {
        self.perform(path.to_string(), Action::BuildWeekly(preview.to_string()));
    }
    fn remove_report(self: Pin<&mut Self>, path: &QString, id: i32) {
        self.perform(path.to_string(), Action::RemoveReport(i64::from(id)));
    }
    fn remove_group(self: Pin<&mut Self>, path: &QString, id: i32) {
        self.perform(path.to_string(), Action::RemoveGroup(i64::from(id)));
    }
    fn refresh(self: Pin<&mut Self>, path: &QString) {
        self.perform(path.to_string(), Action::Refresh);
    }
    fn create_group(self: Pin<&mut Self>, path: &QString, name: &QString, ids: &QString) {
        self.perform(
            path.to_string(),
            Action::Create(name.to_string(), ids.to_string()),
        );
    }
    fn save_snapshot(self: Pin<&mut Self>, path: &QString, group_id: i32, label: &QString) {
        self.perform(
            path.to_string(),
            Action::Capture(i64::from(group_id), label.to_string()),
        );
    }
    fn save_pdf(self: Pin<&mut Self>, path: &QString, snapshot_id: i32, filename: &QString) {
        self.perform(path.to_string(), Action::Pdf(i64::from(snapshot_id), filename.to_string()));
    }
    fn open_report(self: Pin<&mut Self>, path: &QString, snapshot_id: i32) {
        self.perform(path.to_string(), Action::Export(i64::from(snapshot_id)));
    }
    fn perform(mut self: Pin<&mut Self>, path: String, action: Action) {
        if self.rust().busy {
            return;
        }
        self.as_mut().set_weekly_preview_json(QString::default());
        self.as_mut().set_busy(true);
        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_notice(QString::default());
        // Reset first so opening the same saved report again emits a change.
        self.as_mut().set_report_url(QUrl::default());
        let minimum = self.rust().minimum_loss;
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<_> {
                let project =
                    bermuda::project_manager::ProjectManager::new().open(Path::new(&path))?;
                let store = bermuda::personal_snapshots::SnapshotStore::open(&project)?;
                let mut exported = None;
                let mut preview = String::new();
                let live = if matches!(&action, Action::Refresh | Action::BuildWeekly(_)) {
                    Some((|| -> anyhow::Result<_> {
                        let analysis = crate::app::katago_working_directory()
                            .map_err(anyhow::Error::msg)?.join("game-analysis.sqlite3");
                        bermuda::personal_report::build_live(&project, &analysis, &[], 0, minimum)
                    })().map_err(|error| format!("{error:#}")))
                } else { None };
                let notice = match action {
                    Action::Refresh => String::new(),
                    Action::PreviewWeekly(today, reset) => {
                        preview = store.preview_weekly(&project, &today, reset)?.to_string();
                        "Preview ready. No reports have been changed.".into()
                    }
                    Action::BuildWeekly(plan) => {
                        let analysis = crate::app::katago_working_directory()
                            .map_err(anyhow::Error::msg)?.join("game-analysis.sqlite3");
                        let count = store.replace_with_weekly(&project, &analysis, &serde_json::from_str(&plan)?)?;
                        format!("{count} weekly reports saved. Games and KataGo analysis are unchanged.")
                    }
                    Action::RemoveReport(id) => {
                        store.remove_report(id)?;
                        "Report removed from the library. Games and analysis are unchanged.".into()
                    }
                    Action::RemoveGroup(id) => {
                        store.remove_empty_group(id)?;
                        "Game group removed. Its games and analysis are unchanged.".into()
                    }
                    Action::Create(name, ids) => {
                        let ids: Vec<i64> = serde_json::from_str(&ids)?;
                        store.create_group(&project, &name, &ids)?;
                        "Group saved. Enter a report name, then click Save new report."
                            .into()
                    }
                    Action::Capture(id, label) => {
                        let analysis = crate::app::katago_working_directory()
                            .map_err(anyhow::Error::msg)?
                            .join("game-analysis.sqlite3");
                        store.capture(id, &label, &analysis)?;
                        "Report saved separately. Find it in Reports library or open it below. No new analysis was run.".into()
                    }
                    Action::Pdf(id, filename) => {
                        anyhow::ensure!(!filename.trim().is_empty(), "Choose a local PDF filename");
                        let data = store.pdf_data(id)?.to_string();
                        let error = ffi::save_report_pdf(&QString::from(data), &QString::from(filename.as_str())).to_string();
                        anyhow::ensure!(error.is_empty(), "{error}");
                        format!("PDF saved: {filename}")
                    }
                    Action::Export(id) => {
                        let dir = project.cache_path().join("snapshot-reports");
                        std::fs::create_dir_all(&dir)?;
                        let file = dir.join(format!("snapshot-{id}.html"));
                        store.export_html(id, &file)?;
                        exported = Some(file);
                        "Opening the preserved report in your browser. Use Print / Save as PDF there.".into()
                    }
                };
                Ok((
                    serde_json::to_string(&bermuda::personal_snapshots::available_games(
                        &project,
                    )?)?,
                    store.listing()?.to_string(),
                    notice,
                    exported,
                    live,
                    preview,
                ))
            })();
            let _ =
                thread.queue(move |mut model| {
                    match result {
                        Ok((games, archive, notice, exported, live, preview)) => {
                            if let Some(live) = live {
                                match live {
                                    Ok(report) => {
                                        model.as_mut().set_live_json(QString::from(report.to_string()));
                                        model.as_mut().set_live_error(QString::default());
                                    }
                                    Err(error) => {
                                        model.as_mut().set_live_json(QString::from("{}"));
                                        model.as_mut().set_live_error(QString::from(error));
                                    }
                                }
                            }
                            model.as_mut().set_weekly_preview_json(QString::from(preview));
                            model.as_mut().set_games_json(QString::from(games));
                            model.as_mut().set_archive_json(QString::from(archive));
                            model.as_mut().set_notice(QString::from(notice));
                            if let Some(path) = exported {
                                model.as_mut().set_report_url(QUrl::from_local_file(
                                    &QString::from(path.to_string_lossy().as_ref()),
                                ));
                            }
                        }
                        Err(error) => model
                            .as_mut()
                            .set_error_message(QString::from(format!("{error:#}"))),
                    }
                    model.as_mut().set_busy(false);
                });
        });
    }
}
