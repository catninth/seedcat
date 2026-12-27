use std::sync::Arc;
use std::thread;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::errors::Answer;
use crate::program::Program;
use crate::window;

const OPEN: &str = "open";
const PAUSE_ALL: &str = "pause-all";
const START_ALL: &str = "start-all";
const QUIT: &str = "quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item(OPEN, "Megnyitás")?,
            &PredefinedMenuItem::separator(app)?,
            &item(PAUSE_ALL, "Összes leállítása")?,
            &item(START_ALL, "Összes indítása")?,
            &PredefinedMenuItem::separator(app)?,
            &item(QUIT, "Kilépés")?,
        ],
    )?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("SeedCat")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            PAUSE_ALL => run(app, Program::pause_all),
            START_ALL => run(app, Program::start_all),
            QUIT => window::quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                window::show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn run(app: &AppHandle, action: fn(&Program) -> Answer<()>) {
    let program = Arc::clone(&app.state::<Arc<Program>>());
    thread::spawn(move || action(&program));
}
