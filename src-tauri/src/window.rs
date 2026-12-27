use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use model::TorrentSource;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::launch::{Launch, torrent_file};
use crate::program::{Program, lock};

const MAIN: &str = "main";
const OPEN_REQUEST: &str = "open-request";
const QUIT_TIMEOUT: Duration = Duration::from_secs(20);
const SUBSCRIPTION_TIME: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct Closing(AtomicBool);

impl Closing {
    pub fn begin(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }

    pub fn cancel(&self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn create(app: &AppHandle, data_directory: Option<PathBuf>, visible: bool) -> tauri::Result<()> {
    let config = app.config().app.windows[0].clone();
    let mut builder = WebviewWindowBuilder::from_config(app, &config)?.visible(visible).focused(visible).on_navigation(|url| url.host_str().is_some_and(|host| host == "tauri.localhost" || (cfg!(debug_assertions) && host == "localhost")));
    builder = builder.on_page_load(|window, page| {
        if page.event() == PageLoadEvent::Started {
            lock(&window.state::<Arc<Program>>().open_requests).page_loading();
        }
    });
    if let Some(folder) = data_directory {
        builder = builder.data_directory(folder);
    }
    let window = builder.build()?;
    let app = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if app.state::<Arc<Program>>().closes_to_tray() {
                hide(&app);
            } else {
                quit(&app);
            }
        }
        WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => open(&app, paths.iter().filter_map(|path| torrent_file(path)).collect()),
        _ => {}
    });
    Ok(())
}

pub fn show(app: &AppHandle) {
    if let Some(window) = main(app) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = main(app) {
        let _ = window.hide();
    }
}

fn main(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

pub fn receive(app: &AppHandle, launch: Launch) {
    if !app.state::<Closing>().0.load(Ordering::Acquire) {
        open(app, launch.sources);
        if !launch.in_tray {
            show(app);
        }
    }
}

pub fn open(app: &AppHandle, sources: Vec<TorrentSource>) {
    let deliverable = lock(&app.state::<Arc<Program>>().open_requests).add(sources);
    deliver(app, &deliverable);
}

pub fn screen_opened(app: &AppHandle) {
    let waiting = lock(&app.state::<Arc<Program>>().open_requests).screen_opened();
    if waiting.is_empty() {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(SUBSCRIPTION_TIME);
        deliver(&app, &waiting);
    });
}

fn deliver(app: &AppHandle, sources: &[TorrentSource]) {
    for source in sources {
        let _ = app.emit(OPEN_REQUEST, source);
    }
}

pub fn quit(app: &AppHandle) {
    if !app.state::<Closing>().begin() {
        return;
    }
    hide(app);
    let app = app.clone();
    thread::spawn(move || {
        app.state::<Arc<Program>>().shutdown(QUIT_TIMEOUT);
        app.exit(0);
    });
}
