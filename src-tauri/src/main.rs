#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod errors;
mod exporting;
mod importing;
mod launch;
mod open_requests;
mod paths;
mod program;
mod registration;
#[cfg(test)]
mod samples;
mod shell;
mod tray;
mod updating;
mod window;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use std::{env, process};

use rfd::{MessageDialog, MessageLevel};
use tauri::{App, Emitter, Manager, RunEvent};

use errors::Answer;
use launch::{Launch, Profile};
use program::Program;
use registration::Registration;
use updating::Updating;

const TORRENT_UPDATE: &str = "torrent-update";
const SESSION_END_TIMEOUT: Duration = Duration::from_secs(4);

fn main() {
    let launch = Launch::parse(env::args_os().skip(1), &env::current_dir().unwrap_or_default());
    if launch.unregister {
        process::exit(i32::from(shell::apply_registration(Registration::default()).is_err()));
    }
    let Some(profile) = Profile::choose(launch.data_dir.clone()) else { fail("A Windows felhasználói adatmappája nem található.") };
    let mut context = tauri::generate_context!();
    context.config_mut().identifier = profile.identifier(&context.config().identifier);
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, arguments, folder| {
            window::receive(app, Launch::parse(arguments.into_iter().skip(1).map(Into::into), Path::new(&folder)));
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(commands::handler())
        .setup(move |app| {
            if let Err(reason) = start(app, launch, &profile) {
                fail(&reason);
            }
            Ok(())
        })
        .build(context);
    match app {
        Ok(app) => app.run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Arc<Program>>().shutdown(SESSION_END_TIMEOUT);
            }
        }),
        Err(_) => fail("Az ablak nem hozható létre. Ellenőrizd, hogy telepítve van-e a Microsoft Edge WebView2."),
    }
}

fn start(app: &App, launch: Launch, profile: &Profile) -> Answer<()> {
    let app = app.handle();
    let downloads = app.path().download_dir().map_err(|_| "A Windows Letöltések mappája nem található.")?;
    let updates = app.clone();
    let program = Program::start(&profile.data_dir, downloads, !profile.isolated, move |update| drop(updates.emit(TORRENT_UPDATE, update)))?;
    app.manage(Arc::new(program));
    app.manage(window::Closing::default());
    app.manage(if profile.isolated { Updating::default() } else { Updating::start(app) });
    window::open(app, launch.sources);
    let browser_data = profile.isolated.then(|| profile.data_dir.join("webview"));
    window::create(app, browser_data, !launch.in_tray).map_err(|_| "Az ablak nem hozható létre. Ellenőrizd, hogy telepítve van-e a Microsoft Edge WebView2.")?;
    tray::create(app).map_err(|_| "A tálcaikon nem hozható létre.".to_owned())
}

fn fail(reason: &str) -> ! {
    MessageDialog::new().set_level(MessageLevel::Error).set_title("A SeedCat nem indult el").set_description(reason).show();
    process::exit(1)
}
