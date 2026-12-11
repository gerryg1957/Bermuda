#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod windows_check;
mod app;
mod katago_install;
mod database_operation_model;
mod game_list_model;
mod joseki_model;
mod player_identity_model;
mod personal_report_model;
mod horrors_model;
mod personal_import_model;
mod ogs_import_model;
mod personal_snapshot_model;
mod search_result_model;
use bermuda::Board;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};
use cxx_qt_lib_extras::QApplication;
use std::env;

fn main() {
    // Handle informational arguments before initializing Qt or opening any data.
    let version = option_env!("BERMUDA_PACKAGE_VERSION")
        .unwrap_or(env!("CARGO_PKG_VERSION"));
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("Bermuda {version}");
        return;
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("Bermuda {version}\nGo database and study\n\nUsage: bermuda-qt [OPTIONS]\n\n  -V, --version  Print version and exit\n  -h, --help     Print help and exit");
        return;
    }
    #[cfg(target_os = "windows")]
    if let Some(result) = windows_check::run_if_requested() {
        if let Err(error) = result {
            eprintln!("Windows check failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    // Confirm that the GUI crate is connected to bermuda.
    Board::new(19).expect("create 19x19 board");

    let mut app = QApplication::new();

    if let Some(app) = app.as_mut() {
        app.set_application_version(&QString::from(version));
    }

    QGuiApplication::set_desktop_file_name(&QString::from("org.bermuda.app"));

    if env::var("QT_QUICK_CONTROLS_STYLE").is_err() {
        let style = if cfg!(target_os = "windows") { "Fusion" } else { "org.kde.desktop" };
        QQuickStyle::set_style(&QString::from(style));
    }

    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        // Load the interface embedded by build.rs, independent of the source
        // checkout and the directory from which Bermuda was launched.
        engine.load(&QUrl::from(
            "qrc:/qt/qml/org/bermuda/app/src/qml/Main.qml",
        ));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
