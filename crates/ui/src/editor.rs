use crate::input::{Key, KeyCode};

const KEPT_STEPS: usize = 200;

#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub caret: usize,
    pub anchor: usize,
    pub offset: f32,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Edit {
    Ignored,
    Moved,
    Changed(String),
}

fn previous(text: &str, index: usize) -> usize {
    text[..index].char_indices().next_back().map_or(0, |(index, _)| index)
}

fn next(text: &str, index: usize) -> usize {
    text[index..].chars().next().map_or(index, |letter| index + letter.len_utf8())
}

fn word_start(text: &str, mut index: usize) -> usize {
    let before = |index: usize| text[..index].chars().next_back();
    while before(index).is_some_and(|letter| !letter.is_alphanumeric()) {
        index = previous(text, index);
    }
    while before(index).is_some_and(char::is_alphanumeric) {
        index = previous(text, index);
    }
    index
}

fn word_end(text: &str, mut index: usize) -> usize {
    let after = |index: usize| text[index..].chars().next();
    while after(index).is_some_and(|letter| !letter.is_alphanumeric()) {
        index = next(text, index);
    }
    while after(index).is_some_and(char::is_alphanumeric) {
        index = next(text, index);
    }
    index
}

impl Editor {
    pub fn fit(&mut self, text: &str) {
        let fit = |index: usize| (0..=index.min(text.len())).rev().find(|index| text.is_char_boundary(*index)).unwrap_or(0);
        (self.caret, self.anchor) = (fit(self.caret), fit(self.anchor));
    }

    pub fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected<'a>(&self, text: &'a str) -> &'a str {
        let (start, end) = self.range();
        &text[start..end]
    }

    pub fn select_all(&mut self, text: &str) {
        (self.anchor, self.caret) = (0, text.len());
    }

    pub fn select_word(&mut self, text: &str, index: usize) {
        self.anchor = if text[..index].chars().next_back().is_some_and(char::is_alphanumeric) { word_start(text, index) } else { index };
        self.caret = word_end(text, self.anchor);
    }

    pub fn move_to(&mut self, index: usize, extend: bool) {
        self.caret = index;
        if !extend {
            self.anchor = index;
        }
    }

    pub fn insert(&mut self, text: &str, added: &str) -> Edit {
        let (start, end) = self.range();
        self.replace(text, start, end, added)
    }

    fn replace(&mut self, text: &str, start: usize, end: usize, added: &str) -> Edit {
        if start == end && added.is_empty() {
            return Edit::Moved;
        }
        self.undo.push((text.to_owned(), self.caret));
        if self.undo.len() > KEPT_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.move_to(start + added.len(), false);
        Edit::Changed([&text[..start], added, &text[end..]].concat())
    }

    fn step(&mut self, text: &str, back: bool) -> Edit {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some((restored, caret)) = from.pop() else { return Edit::Moved };
        to.push((text.to_owned(), self.caret));
        self.move_to(caret.min(restored.len()), false);
        Edit::Changed(restored)
    }

    fn delete(&mut self, text: &str, target: usize) -> Edit {
        let (start, end) = self.range();
        if start != end {
            return self.replace(text, start, end, "");
        }
        self.replace(text, self.caret.min(target), self.caret.max(target), "")
    }

    pub fn press(&mut self, text: &str, key: &Key, read_only: bool) -> Edit {
        if key.alt {
            return Edit::Ignored;
        }
        let (start, end) = self.range();
        let collapse = start != end && !key.shift && !key.control;
        let target = match key.code {
            KeyCode::Left if collapse => start,
            KeyCode::Right if collapse => end,
            KeyCode::Left if key.control => word_start(text, self.caret),
            KeyCode::Right if key.control => word_end(text, self.caret),
            KeyCode::Left => previous(text, self.caret),
            KeyCode::Right => next(text, self.caret),
            KeyCode::Home => 0,
            KeyCode::End => text.len(),
            KeyCode::Letter('A') if key.control => {
                self.select_all(text);
                return Edit::Moved;
            }
            _ if read_only => return Edit::Ignored,
            KeyCode::Backspace if key.control => return self.delete(text, word_start(text, self.caret)),
            KeyCode::Backspace => return self.delete(text, previous(text, self.caret)),
            KeyCode::Delete if key.control => return self.delete(text, word_end(text, self.caret)),
            KeyCode::Delete => return self.delete(text, next(text, self.caret)),
            KeyCode::Letter('Z') if key.control => return self.step(text, !key.shift),
            KeyCode::Letter('Y') if key.control => return self.step(text, false),
            KeyCode::Space => return Edit::Moved,
            _ => return Edit::Ignored,
        };
        self.move_to(target, key.shift);
        Edit::Moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, control: bool, shift: bool) -> Key {
        Key { code, control, shift, alt: false }
    }

    fn at(caret: usize) -> Editor {
        Editor { caret, anchor: caret, ..Editor::default() }
    }

    #[test]
    fn accented_letters_are_moved_over_and_deleted_whole() {
        let mut editor = at("ő".len());
        assert_eq!(editor.press("őű", &key(KeyCode::Right, false, false), false), Edit::Moved);
        assert_eq!(editor.caret, 4);
        assert_eq!(editor.press("őű", &key(KeyCode::Backspace, false, false), false), Edit::Changed("ő".into()));
        assert_eq!(editor.caret, 2);
    }

    #[test]
    fn typing_replaces_the_selection_and_can_be_undone() {
        let mut editor = at(0);
        editor.press("egy kettő", &key(KeyCode::Right, true, true), false);
        assert_eq!(editor.selected("egy kettő"), "egy");
        assert_eq!(editor.insert("egy kettő", "x"), Edit::Changed("x kettő".into()));
        assert_eq!(editor.press("x kettő", &key(KeyCode::Letter('Z'), true, false), false), Edit::Changed("egy kettő".into()));
        assert_eq!(editor.press("egy kettő", &key(KeyCode::Letter('Y'), true, false), false), Edit::Changed("x kettő".into()));
    }

    #[test]
    fn words_are_jumped_selected_and_deleted() {
        let text = "D:\\Minta mappa";
        let mut editor = at(text.len());
        editor.press(text, &key(KeyCode::Left, true, false), false);
        assert_eq!(&text[editor.caret..], "mappa");
        editor.select_word(text, 5);
        assert_eq!(editor.selected(text), "Minta");
        assert_eq!(at(text.len()).press(text, &key(KeyCode::Backspace, true, false), false), Edit::Changed("D:\\Minta ".into()));
    }

    #[test]
    fn read_only_text_can_be_selected_but_not_changed() {
        let mut editor = at(0);
        editor.press("minta", &key(KeyCode::Letter('A'), true, false), true);
        assert_eq!(editor.selected("minta"), "minta");
        assert_eq!(editor.press("minta", &key(KeyCode::Delete, false, false), true), Edit::Ignored);
    }

    #[test]
    fn a_shortened_text_keeps_the_caret_inside() {
        let mut editor = at(9);
        editor.fit("aő");
        assert_eq!(editor.caret, 3);
        editor.caret = 2;
        editor.fit("aő");
        assert_eq!(editor.caret, 1);
    }
}
