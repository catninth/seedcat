pub mod add_torrent;
pub mod export_dialog;
pub mod import_panel;
pub mod main_window;
pub mod settings_dialog;
pub mod settings_fields;
pub mod setup_wizard;
pub mod torrent_dialogs;
pub mod update;

use ui::{Frame, Role, Tint, column, row, text};

use crate::app::{App, Dialog};
use crate::components::View;
use crate::components::toast::toast;

pub fn view(app: &App, frame: &Frame) -> View {
    let Some(settings) = &app.settings else {
        return row().cover().centered().background(Tint::Background).child(text("Betöltés…").muted().role(Role::Status));
    };
    let window = main_window::view(app, frame, settings);
    let dialog = match (&app.wizard, &app.dialog) {
        (Some(wizard), _) => Some(setup_wizard::view(app, frame, wizard)),
        (None, Some(Dialog::Add(dialog))) => Some(add_torrent::view(app, frame, dialog)),
        (None, Some(Dialog::Import(panel))) => Some(import_panel::dialog_view(frame, panel)),
        (None, Some(Dialog::Export(dialog))) => Some(export_dialog::view(app, dialog)),
        (None, Some(Dialog::Settings(dialog))) => Some(settings_dialog::view(app, frame, dialog)),
        (None, Some(Dialog::Torrent(dialog))) => Some(torrent_dialogs::view(app, dialog)),
        (None, None) => None,
    };
    let popup = app.popup.as_ref().and_then(|popup| main_window::menus::view(app, popup));
    let scrolled = frame.scroll(main_window::torrent_table::GRID).y;
    let layer = |content: View, key: &'static str| content.key((key, app.dialog_number));
    column()
        .cover()
        .background(Tint::Surface)
        .child(window)
        .children(dialog.map(|dialog| layer(dialog, "dialog")))
        .children(popup)
        .children(toast(&app.toast))
        .on_key(move |app, context, key| app.main_shortcut(context, key, scrolled))
}
