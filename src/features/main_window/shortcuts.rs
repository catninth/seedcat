use logic::row_selection::SelectionKey;
use logic::torrent_source::is_magnet;
use model::{QueueMove, TorrentSource};
use ui::{Context, Key, KeyCode};

use crate::app::{App, Request, TorrentMenu, TorrentQuestion};
use crate::features::main_window::torrent_table::menu_position;

impl App {
    pub fn main_shortcut(&mut self, context: &mut Context, key: &Key, scrolled: f32) -> bool {
        if self.settings.is_none() || self.wizard.is_some() || self.dialog.is_some() || self.popup.is_some() {
            return false;
        }
        if key.is_shortcut('O') {
            self.ask(Request::Add(None));
        } else if key.is_shortcut('F') {
            context.focus("search");
        } else if key.is_shortcut('V') {
            let uri = context.copied_text().map(|text| text.trim().to_owned()).filter(|text| is_magnet(text));
            let Some(uri) = uri else { return false };
            self.ask(Request::Add(Some(TorrentSource::Magnet { uri })));
        } else if key.code == KeyCode::Menu || (key.code == KeyCode::F10 && key.shift) {
            let Some(position) = menu_position(self, context, scrolled) else { return false };
            if self.selected_ids().is_empty() {
                self.notify("Előbb jelölj ki egy torrentet.");
            }
            self.open_menu(TorrentMenu::Actions, position);
        } else {
            return false;
        }
        true
    }

    pub fn torrent_shortcut(&mut self, key: &Key) -> bool {
        match key.code {
            KeyCode::Delete => self.question(TorrentQuestion::Remove { trash_data: key.shift }),
            KeyCode::Up if key.control => self.move_selected_in_queue(QueueMove::Up),
            KeyCode::Down if key.control => self.move_selected_in_queue(QueueMove::Down),
            KeyCode::Enter => self.open_selected_folder(),
            _ => return false,
        }
        true
    }
}

pub fn selection_key(key: &Key) -> Option<SelectionKey> {
    Some(match key.code {
        KeyCode::Down => SelectionKey::Down,
        KeyCode::Up => SelectionKey::Up,
        KeyCode::PageDown => SelectionKey::PageDown,
        KeyCode::PageUp => SelectionKey::PageUp,
        KeyCode::Home => SelectionKey::First,
        KeyCode::End => SelectionKey::Last,
        KeyCode::Space => SelectionKey::Toggle,
        KeyCode::Escape => SelectionKey::Clear,
        _ if key.is_shortcut('A') => SelectionKey::All,
        _ => return None,
    })
}
