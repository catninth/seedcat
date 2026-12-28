use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use logic::columns::{HIDDEN_TORRENT_COLUMNS, TORRENT_COLUMNS, default_torrent_sort};
use logic::sort_rows::Sort;
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "layout.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DetailTab {
    #[default]
    Files,
    Info,
    Peers,
    Trackers,
    Chart,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub details_open: bool,
    pub details_height: f32,
    pub details_tab: DetailTab,
    pub column_widths: BTreeMap<String, f32>,
    pub visible_columns: BTreeMap<String, bool>,
    pub torrent_sort: Sort,
}

impl Default for Layout {
    fn default() -> Self {
        Self { details_open: true, details_height: 290.0, details_tab: DetailTab::Files, column_widths: BTreeMap::new(), visible_columns: BTreeMap::new(), torrent_sort: default_torrent_sort() }
    }
}

impl Layout {
    pub fn shows(&self, column: &str) -> bool {
        column == TORRENT_COLUMNS[0].id || self.visible_columns.get(column).copied().unwrap_or(!HIDDEN_TORRENT_COLUMNS.contains(&column))
    }
}

#[derive(Default)]
pub struct StoredLayout {
    pub layout: Layout,
    saved: Layout,
    path: PathBuf,
}

impl StoredLayout {
    pub fn load(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join(FILE_NAME);
        let mut layout: Layout = fs::read(&path).ok().and_then(|content| serde_json::from_slice(&content).ok()).unwrap_or_default();
        if TORRENT_COLUMNS.iter().all(|column| column.id != layout.torrent_sort.column) {
            layout.torrent_sort = default_torrent_sort();
        }
        Self { saved: layout.clone(), layout, path }
    }

    pub fn save(&mut self) {
        if self.layout == self.saved || self.path.as_os_str().is_empty() {
            return;
        }
        if serde_json::to_vec(&self.layout).is_ok_and(|content| fs::write(&self.path, content).is_ok()) {
            self.saved = self.layout.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_layout_returns_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let mut stored = StoredLayout::load(folder.path());
        stored.save();
        assert!(!folder.path().join(FILE_NAME).exists());
        stored.layout.column_widths.insert("size".into(), 120.0);
        stored.layout.details_tab = DetailTab::Peers;
        stored.save();
        assert_eq!(StoredLayout::load(folder.path()).layout, stored.layout);
    }

    #[test]
    fn damaged_or_outdated_layouts_fall_back_to_the_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let load = |content: &str| {
            fs::write(folder.path().join(FILE_NAME), content).unwrap();
            StoredLayout::load(folder.path()).layout
        };
        assert_eq!(load("{"), Layout::default());
        assert_eq!(load(r#"{"torrentSort":{"column":"regi","descending":true}}"#), Layout::default());
    }

    #[test]
    fn the_name_is_always_shown() {
        let mut layout = Layout::default();
        assert!(layout.shows("size") && !layout.shows("path"));
        layout.visible_columns.extend([("name".to_owned(), false), ("path".to_owned(), true)]);
        assert!(layout.shows("name") && layout.shows("path"));
    }
}
