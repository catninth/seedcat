use crate::clipboard;
use crate::geometry::{Point, Rect, Size};
use crate::node::{Id, id};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCommand {
    Show,
    Hide,
    Close,
    FieldMenu,
}

#[derive(Default)]
pub struct Context {
    pub size: Size,
    pub(crate) origin: Rect,
    pub(crate) scrolled_areas: Vec<(Id, Rect)>,
    pub(crate) focus: Option<Id>,
    pub(crate) reveal: Option<(Id, f32, f32)>,
    pub(crate) reset: Vec<Id>,
    pub(crate) window: Vec<WindowCommand>,
    pub(crate) copied: Option<String>,
}

impl Context {
    pub fn focus(&mut self, name: &str) {
        self.focus = Some(id(name));
    }

    pub fn reveal(&mut self, name: &str, top: f32, height: f32) {
        self.reveal = Some((id(name), top, height));
    }

    pub fn scroll_to_start(&mut self, name: &str) {
        self.reset.push(id(name));
    }

    pub fn window(&mut self, command: WindowCommand) {
        self.window.push(command);
    }

    pub fn copy(&mut self, text: String) {
        self.copied = Some(text);
    }

    pub fn copied_text(&self) -> Option<String> {
        clipboard::read()
    }

    pub fn origin(&self) -> Rect {
        self.origin
    }

    pub fn scrolled_area(&self, name: &str) -> Option<Rect> {
        let wanted = id(name);
        self.scrolled_areas.iter().find(|(id, _)| *id == wanted).map(|(_, area)| *area)
    }

    pub fn below(&self) -> Point {
        Point { x: self.origin.x, y: self.origin.bottom() + 4.0 }
    }
}
