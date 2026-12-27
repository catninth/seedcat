use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowSelection {
    pub selected: HashSet<String>,
    pub anchor: Option<String>,
    pub active: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKey {
    Down,
    Up,
    PageDown,
    PageUp,
    First,
    Last,
    Toggle,
    All,
    Clear,
}

impl RowSelection {
    pub fn select(&mut self, ids: &[String], index: usize, range: bool, toggle: bool) {
        let Some(id) = ids.get(index) else { return };
        self.active = Some(id.clone());
        if range && let Some(anchor) = self.anchor.as_ref().and_then(|anchor| ids.iter().position(|id| id == anchor)) {
            if !toggle {
                self.selected.clear();
            }
            self.selected.extend(ids[anchor.min(index)..=anchor.max(index)].iter().cloned());
            return;
        }
        self.anchor = Some(id.clone());
        if !toggle {
            self.selected = HashSet::from([id.clone()]);
        } else if !self.selected.remove(id) {
            self.selected.insert(id.clone());
        }
    }

    pub fn select_for_menu(&mut self, ids: &[String], index: usize) {
        match ids.get(index) {
            Some(id) if self.selected.contains(id) => self.active = Some(id.clone()),
            _ => self.select(ids, index, false, false),
        }
    }

    pub fn select_by_key(&mut self, ids: &[String], key: SelectionKey, control: bool, shift: bool, page_rows: usize) {
        let active = self.active.as_ref().and_then(|active| ids.iter().position(|id| id == active));
        let position = active.map_or(-1, |active| active as isize);
        let page = page_rows.saturating_sub(1).max(1) as isize;
        let target = match key {
            SelectionKey::Down => position + 1,
            SelectionKey::Up => position - 1,
            SelectionKey::PageDown => position + page,
            SelectionKey::PageUp => position - page,
            SelectionKey::First => 0,
            SelectionKey::Last => ids.len() as isize - 1,
            SelectionKey::Toggle => return active.into_iter().for_each(|active| self.select(ids, active, false, true)),
            SelectionKey::All => return self.selected = ids.iter().cloned().collect(),
            SelectionKey::Clear => return self.selected.clear(),
        };
        let index = target.clamp(0, (ids.len() as isize - 1).max(0)) as usize;
        if control && !shift {
            self.active = ids.get(index).cloned();
        } else {
            self.select(ids, index, shift, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Vec<String> {
        ["a", "b", "c", "d", "e"].map(Into::into).into()
    }

    fn chosen(selection: &RowSelection) -> String {
        let mut names: Vec<_> = selection.selected.iter().map(String::as_str).collect();
        names.sort_unstable();
        names.concat()
    }

    fn selected(index: usize) -> RowSelection {
        let mut selection = RowSelection::default();
        selection.select(&ids(), index, false, false);
        selection
    }

    #[test]
    fn a_range_starts_at_the_last_row_chosen_without_shift() {
        let mut selection = selected(1);
        selection.select(&ids(), 3, true, false);
        assert_eq!(chosen(&selection), "bcd");
        selection.select(&ids(), 0, true, false);
        assert_eq!(chosen(&selection), "ab");
    }

    #[test]
    fn toggling_adds_and_removes_a_single_row() {
        let mut selection = selected(1);
        selection.select(&ids(), 3, false, true);
        assert_eq!(chosen(&selection), "bd");
        selection.select(&ids(), 1, false, true);
        assert_eq!(chosen(&selection), "d");
    }

    #[test]
    fn opening_the_menu_keeps_a_selection_that_holds_the_row() {
        let mut all = RowSelection::default();
        all.select_by_key(&ids(), SelectionKey::All, true, false, 10);
        all.select_for_menu(&ids(), 2);
        assert_eq!(chosen(&all), "abcde");
        let mut other = selected(0);
        other.select_for_menu(&ids(), 2);
        assert_eq!(chosen(&other), "c");
    }

    #[test]
    fn keys_move_extend_and_clear_the_selection_within_the_list() {
        let mut selection = RowSelection::default();
        let press = |selection: &mut RowSelection, key, control, shift| selection.select_by_key(&ids(), key, control, shift, 10);
        press(&mut selection, SelectionKey::Down, false, false);
        assert_eq!(chosen(&selection), "a");
        let mut moved = selection.clone();
        press(&mut moved, SelectionKey::Down, true, false);
        assert_eq!((moved.active.as_deref(), chosen(&moved).as_str()), (Some("b"), "a"));
        press(&mut selection, SelectionKey::Last, false, true);
        assert_eq!(chosen(&selection), "abcde");
        press(&mut selection, SelectionKey::Clear, false, false);
        assert_eq!(chosen(&selection), "");
        RowSelection::default().select_by_key(&[], SelectionKey::Down, false, false, 10);
    }
}
