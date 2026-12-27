#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCode {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Space,
    Escape,
    Tab,
    Delete,
    Backspace,
    Insert,
    Menu,
    F10,
    Letter(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub code: KeyCode,
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

impl Key {
    pub fn is_shortcut(&self, letter: char) -> bool {
        self.control && !self.alt && self.code == KeyCode::Letter(letter)
    }
}
