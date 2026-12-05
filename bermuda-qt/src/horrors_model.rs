use std::{path::Path, pin::Pin};
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QUrl};
#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
    }
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, report_json)]
        #[qproperty(QString, error_message)]
        #[qproperty(bool, loading)]
        type HorrorsModel = super::HorrorsModelRust;
        #[qinvokable]
        fn refresh(self: Pin<&mut HorrorsModel>, project: &QString, options: &QString);
        #[qinvokable]
        #[cxx_name = "refreshMap"]
        fn refresh_map(self: Pin<&mut HorrorsModel>, project: &QString, from: &QString, to: &QString);
        #[qinvokable]
        #[cxx_name = "exportReport"]
        fn export_report(self: Pin<&mut HorrorsModel>, project: &QString) -> QUrl;
    }
    impl cxx_qt::Threading for HorrorsModel {}
}
#[derive(Default)]
pub struct HorrorsModelRust {
    report_json: QString,
    error_message: QString,
    loading: bool,
}
impl ffi::HorrorsModel {
    fn refresh(mut self: Pin<&mut Self>, project: &QString, options: &QString) {
        if self.rust().loading { return; }
        self.as_mut().set_loading(true);
        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_report_json(QString::from("{}"));
        let path = project.to_string();
        let options = options.to_string();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<_> {
                let project = bermuda::project_manager::ProjectManager::new().open(Path::new(&path))?;
                let analysis = crate::app::katago_working_directory().map_err(anyhow::Error::msg)?.join("game-analysis.sqlite3");
                let options = serde_json::from_str(&options)?;
                bermuda::horrors::build(&project, &analysis, &options)
            })();
            let _ = thread.queue(move |mut model| {
                model.as_mut().set_loading(false);
                match result {
                    Ok(report) => model.as_mut().set_report_json(QString::from(report.to_string())),
                    Err(error) => model.as_mut().set_error_message(QString::from(format!("{error:#}"))),
                }
            });
        });
    }
    fn refresh_map(mut self: Pin<&mut Self>, project: &QString, from: &QString, to: &QString) {
        if self.rust().loading { return; }
        self.as_mut().set_loading(true);
        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_report_json(QString::from("{}"));
        let (path, from, to) = (project.to_string(), from.to_string(), to.to_string());
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<_> {
                let project = bermuda::project_manager::ProjectManager::new().open(Path::new(&path))?;
                let analysis = crate::app::katago_working_directory().map_err(anyhow::Error::msg)?.join("game-analysis.sqlite3");
                bermuda::move_map::build(&project, &analysis, &from, &to)
            })();
            let _ = thread.queue(move |mut model| {
                model.as_mut().set_loading(false);
                match result {
                    Ok(report) => model.as_mut().set_report_json(QString::from(report.to_string())),
                    Err(error) => model.as_mut().set_error_message(QString::from(format!("{error:#}"))),
                }
            });
        });
    }
    fn export_report(mut self: Pin<&mut Self>, project: &QString) -> QUrl {
        let result = (|| -> anyhow::Result<_> {
            let report: serde_json::Value = serde_json::from_str(&self.rust().report_json.to_string())?;
            let project = bermuda::project_manager::ProjectManager::new().open(project.to_string())?;
            let dir = project.cache_path().join("chamber-of-horrors");
            std::fs::create_dir_all(&dir)?;
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
            let path = dir.join(format!("chamber-of-horrors-{stamp}.html"));
            std::fs::write(&path, bermuda::horrors::html(&report))?;
            Ok(QUrl::from_local_file(&QString::from(path.to_string_lossy().as_ref())))
        })();
        match result {
            Ok(url) => url,
            Err(error) => { self.as_mut().set_error_message(QString::from(error.to_string())); QUrl::default() }
        }
    }
}
