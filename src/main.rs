#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod closing;
mod commands;
mod components;
mod errors;
mod exporting;
mod features;
mod importing;
mod launch;
mod paths;
mod pickers;
mod program;
mod registration;
#[cfg(test)]
mod samples;
#[cfg(test)]
mod screens;
mod shell;
mod stored_layout;
mod updating;

use std::path::PathBuf;
use std::sync::Arc;
use std::{env, process, thread};

use ui::{Options, Sender, Size};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{HSTRING, w};

use app::{App, Loaded, TRAY_MENU};
use closing::Closing;
use errors::{Answer, engine_error};
use launch::{Launch, Profile};
use program::Program;
use registration::Registration;
use updating::Updating;

const IDENTIFIER: &str = "hu.seedcat.app";
const WINDOW_SIZE: Size = Size { width: 1440.0, height: 900.0 };
const SMALLEST_WINDOW: Size = Size { width: 760.0, height: 600.0 };

fn main() {
    let launch = Launch::parse(env::args_os().skip(1), &env::current_dir().unwrap_or_default());
    if launch.unregister {
        process::exit(i32::from(shell::apply_registration(Registration::default()).is_err()));
    }
    let Some(profile) = Profile::choose(launch.data_dir.clone()) else { fail("A Windows felhasználói adatmappája nem található.") };
    let identifier = profile.identifier(IDENTIFIER);
    let Some(_only_instance) = claim(&identifier) else {
        ui::deliver(&identifier, &serde_json::to_string(&launch).unwrap_or_default());
        return;
    };
    let sender = Sender::default();
    let app = App::new(sender.clone(), &profile.data_dir, launch.sources);
    let (loading, closing) = (sender.clone(), app.closing.clone());
    thread::spawn(move || match load(&loading, &profile, closing) {
        Ok(loaded) => loading.send(|app, context| app.start(context, loaded)),
        Err(reason) => fail(&reason),
    });
    let options = Options { title: "SeedCat", class: identifier, size: WINDOW_SIZE, smallest: SMALLEST_WINDOW, shown: !launch.in_tray, tray_menu: &TRAY_MENU };
    if ui::run(options, sender, app).is_err() {
        fail("Az ablak nem hozható létre.");
    }
}

fn load(sender: &Sender<App>, profile: &Profile, closing: Closing) -> Answer<Loaded> {
    let downloads = downloads_folder().ok_or("A Windows Letöltések mappája nem található.")?;
    let updates = sender.clone();
    let program = Arc::new(Program::start(&profile.data_dir, downloads, !profile.isolated, move |update| updates.send(|app, _| app.receive(update)))?);
    let updating = if profile.isolated { None } else { Updating::start(sender.clone(), program.clone(), closing) };
    let torrents = program.engine.list().map_err(engine_error);
    let unreadable = program.engine.unreadable_torrents().map_or(0, |torrents| torrents.len());
    Ok(Loaded { torrents, unreadable, updating, program })
}

fn claim(identifier: &str) -> Option<HANDLE> {
    unsafe {
        let mutex = CreateMutexW(None, false, &HSTRING::from(identifier)).ok()?;
        (GetLastError() != ERROR_ALREADY_EXISTS).then_some(mutex)
    }
}

fn downloads_folder() -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let folder = path.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(path.0.cast()));
        folder
    }
}

fn fail(reason: &str) -> ! {
    unsafe { MessageBoxW(None, &HSTRING::from(reason), w!("A SeedCat nem indult el"), MB_OK | MB_ICONERROR) };
    process::exit(1)
}
