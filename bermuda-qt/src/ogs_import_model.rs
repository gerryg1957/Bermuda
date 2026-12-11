use bermuda::ogs_import::{self, Account, OgsClient};
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use std::{
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, busy)]
        #[qproperty(QString, status_message)]
        #[qproperty(QString, settings_json)]
        #[qproperty(QString, account_json)]
        #[qproperty(QString, result_json)]
        #[qproperty(QString, error_message)]
        type OgsImportModel = super::OgsImportModelRust;
        #[qinvokable]
        #[cxx_name = "loadSettings"]
        fn load_settings(self: Pin<&mut OgsImportModel>);
        #[qinvokable]
        #[cxx_name = "clearAccount"]
        fn clear_account(self: Pin<&mut OgsImportModel>);
        #[qinvokable]
        #[cxx_name = "findAccount"]
        fn find_account(self: Pin<&mut OgsImportModel>, input: &QString);
        #[qinvokable]
        #[cxx_name = "getGames"]
        fn get_games(self: Pin<&mut OgsImportModel>, since: &QString, until: &QString, is_me: bool);
        #[qinvokable]
        fn stop(self: Pin<&mut OgsImportModel>);
    }
    impl cxx_qt::Threading for OgsImportModel {}
}

#[derive(Default)]
pub struct OgsImportModelRust {
    busy: bool,
    status_message: QString,
    settings_json: QString,
    account_json: QString,
    result_json: QString,
    error_message: QString,
    account: Option<Account>,
    stop: Option<Arc<AtomicBool>>,
}

impl ffi::OgsImportModel {
    fn load_settings(mut self: Pin<&mut Self>) {
        if self.rust().busy {
            return;
        }
        self.as_mut().set_result_json(QString::default());
        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_settings_json(QString::default());
        self.as_mut().clear_account();
        let result = (|| -> anyhow::Result<_> {
            let project =
                crate::app::open_or_create_personal_project().map_err(anyhow::Error::msg)?;
            ogs_import::load_settings(&project)
        })();
        match result {
            Ok(Some(settings)) => {
                self.as_mut().set_settings_json(QString::from(
                    serde_json::to_string(&settings).unwrap_or_default(),
                ));
                self.as_mut().set_account_json(QString::from(
                    serde_json::to_string(&settings.account).unwrap_or_default(),
                ));
                self.as_mut().rust_mut().account = Some(settings.account);
            }
            Ok(None) => {}
            Err(error) => self
                .as_mut()
                .set_error_message(QString::from(format!("{error:#}"))),
        }
    }
    fn clear_account(mut self: Pin<&mut Self>) {
        if self.rust().busy {
            return;
        }
        self.as_mut().rust_mut().account = None;
        self.as_mut().set_account_json(QString::default());
    }
    fn begin(mut self: Pin<&mut Self>, message: &str) -> Arc<AtomicBool> {
        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_result_json(QString::default());
        self.as_mut().set_status_message(QString::from(message));
        let stop = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().stop = Some(stop.clone());
        self.as_mut().set_busy(true);
        stop
    }
    fn find_account(mut self: Pin<&mut Self>, input: &QString) {
        if self.rust().busy {
            return;
        }
        self.as_mut().clear_account();
        let input = input.to_string();
        let stop = self.as_mut().begin("Finding OGS account…");
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = OgsClient::new().and_then(|mut client| client.resolve(&input, &stop));
            let _ = thread.queue(move |mut model| {
                match result {
                    Ok(account) => {
                        model.as_mut().set_account_json(QString::from(
                            serde_json::to_string(&account).unwrap_or_default(),
                        ));
                        model.as_mut().rust_mut().account = Some(account);
                    }
                    Err(error) => model
                        .as_mut()
                        .set_error_message(QString::from(format!("{error:#}"))),
                }
                model.as_mut().set_busy(false);
            });
        });
    }
    fn get_games(mut self: Pin<&mut Self>, since: &QString, until: &QString, is_me: bool) {
        if self.rust().busy {
            return;
        }
        let Some(account) = self.rust().account.clone().filter(|_| is_me) else {
            self.as_mut().set_error_message(QString::from(
                "Find your account and confirm that it is yours",
            ));
            return;
        };
        let (since, until) = (since.to_string(), until.to_string());
        if let Err(error) = ogs_import::validate_range(&since, &until) {
            self.as_mut()
                .set_error_message(QString::from(error.to_string()));
            return;
        }
        let stop = self.as_mut().begin("Checking OGS history…");
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<_> {
                let project =
                    crate::app::open_or_create_personal_project().map_err(anyhow::Error::msg)?;
                let mut client = OgsClient::new()?;
                ogs_import::fetch(
                    &project,
                    &account,
                    &since,
                    &until,
                    &mut client,
                    &stop,
                    |message| {
                        let _ = thread.queue(move |mut model| {
                            model.as_mut().set_status_message(QString::from(message))
                        });
                    },
                )
            })();
            let _ = thread.queue(move |mut model| {
                match result {
                    Ok(summary) => model.as_mut().set_result_json(QString::from(
                        serde_json::to_string(&summary).unwrap_or_default(),
                    )),
                    Err(error) => model
                        .as_mut()
                        .set_error_message(QString::from(format!("{error:#}"))),
                }
                model.as_mut().set_busy(false);
            });
        });
    }
    fn stop(self: Pin<&mut Self>) {
        if let Some(stop) = &self.rust().stop {
            stop.store(true, Ordering::Relaxed);
        }
    }
}
impl Drop for OgsImportModelRust {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Relaxed);
        }
    }
}
