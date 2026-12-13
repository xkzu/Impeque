// Sin consola detrás de la ventana en las compilaciones de release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod ui;

use std::fs::{self, File};
use std::process::ExitCode;

use impeque::app_data::{self, UNINSTALL_FLAG};
use impeque::platform;
use simplelog::{ConfigBuilder, LevelFilter, WriteLogger};

/// Si el log supera este tamaño se empieza de nuevo, para que nunca crezca sin límite.
const MAX_LOG_BYTES: u64 = 1024 * 1024;

fn main() -> ExitCode {
    // El desinstalador llama con este argumento: se borran los datos y se sale sin abrir la
    // ventana ni iniciar el log (que volvería a crear la carpeta que se acaba de borrar).
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == UNINSTALL_FLAG)
    {
        let report = app_data::purge(&platform::app_data_dirs());
        return if report.failed.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    init_logging();
    log::info!(
        "impeque {} iniciado (administrador: {})",
        env!("CARGO_PKG_VERSION"),
        platform::is_elevated()
    );
    match ui::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("no se pudo abrir la ventana: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Log local en `%LOCALAPPDATA%\impeque\impeque.log`. Nada sale del equipo.
fn init_logging() {
    let Some(dir) = platform::local_app_data_dir() else {
        return;
    };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("impeque.log");
    let too_big = fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG_BYTES);
    let file = if too_big {
        File::create(&path)
    } else {
        File::options().create(true).append(true).open(&path)
    };
    if let Ok(file) = file {
        let config = ConfigBuilder::new().build();
        // Si ya había un logger configurado no hay nada más que hacer.
        let _ = WriteLogger::init(LevelFilter::Info, config, file);
    }
}
