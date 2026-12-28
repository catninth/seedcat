use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::clipboard;
use crate::context::{Context, WindowCommand};
use crate::editor::{Edit, Editor};
use crate::geometry::{Point, Rect, Size};
use crate::input::{Key, KeyCode};
use crate::layout::{Item, Layout, Scroll, topmost};
use crate::node::{FocusRing, Content, Cursor, Drag, Field, Font, Id, MouseButton, Node, Press, TextAlign, id};
use crate::painter::{Canvas, Graphics, Paragraph};
use crate::theme::Tint;

pub const FALLBACK_FOCUS: &str = "grid";

const TOOLTIP_DELAY: Duration = Duration::from_millis(500);
const TOOLTIP_WIDTH: f32 = 420.0;
const BAR_WIDTH: f32 = 10.0;
const SHORTEST_THUMB: f32 = 28.0;
const KEY_SCROLL: f32 = 40.0;
const SELECTION_OPACITY: f32 = 0.3;

pub struct Frame<'a> {
    pub size: Size,
    pub dark: bool,
    scrolls: &'a HashMap<Id, Scroll>,
}

impl Frame<'_> {
    pub fn scroll(&self, name: &str) -> Scroll {
        self.scrolls.get(&id(name)).copied().unwrap_or(Scroll { viewport: self.size, ..Scroll::default() })
    }
}

struct Scope {
    id: Id,
    step: u64,
    opener: Option<Id>,
}

#[derive(Clone, Copy)]
enum Grip {
    Click(Id),
    Drag { id: Id, start: Point, area: Rect },
    Text(Id),
    Bar { id: Id, vertical: bool, from: f32, offset: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldCommand {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

type View<S> = Box<dyn Fn(&S, &Frame) -> Node<S>>;

pub struct Ui<S> {
    pub graphics: Rc<Graphics>,
    pub(crate) items: Vec<Item<S>>,
    pub(crate) focus: Option<Id>,
    pub(crate) commands: Vec<WindowCommand>,
    view: View<S>,
    size: Size,
    scrolls: HashMap<Id, Scroll>,
    editors: HashMap<Id, Editor>,
    scopes: Vec<Scope>,
    grip: Option<Grip>,
    pointer: Option<Point>,
    hovered: Vec<Id>,
    hover_since: Instant,
    tooltip_shown: bool,
    from_keyboard: bool,
    caret_shown: bool,
    asleep: bool,
    dark: bool,
}

impl<S> Ui<S> {
    pub fn new(graphics: Rc<Graphics>, size: Size, view: impl Fn(&S, &Frame) -> Node<S> + 'static) -> Self {
        Self {
            graphics,
            items: Vec::new(),
            focus: None,
            commands: Vec::new(),
            view: Box::new(view),
            size,
            scrolls: HashMap::new(),
            editors: HashMap::new(),
            scopes: Vec::new(),
            grip: None,
            pointer: None,
            hovered: Vec::new(),
            hover_since: Instant::now(),
            tooltip_shown: false,
            from_keyboard: false,
            caret_shown: true,
            asleep: false,
            dark: false,
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn resize(&mut self, state: &S, size: Size) {
        self.size = size;
        self.rebuild(state);
    }

    pub fn darken(&mut self, state: &S, dark: bool) {
        if std::mem::replace(&mut self.dark, dark) != dark {
            self.rebuild(state);
        }
    }

    fn build(&mut self, state: &S) {
        let node = (self.view)(state, &Frame { size: self.size, dark: self.dark, scrolls: &self.scrolls });
        self.items = Layout::run(&self.graphics, node, self.size, &mut self.scrolls);
    }

    pub fn rebuild(&mut self, state: &S) {
        if self.asleep {
            return;
        }
        let before: Vec<_> = self.scrolls.values().map(|scroll| (scroll.viewport, scroll.x, scroll.y)).collect();
        self.build(state);
        if before != self.scrolls.values().map(|scroll| (scroll.viewport, scroll.x, scroll.y)).collect::<Vec<_>>() {
            self.build(state);
        }
        self.settle_scopes();
        if self.focus.is_some_and(|focus| self.find(focus).is_none()) {
            self.focus = None;
        }
        let items = &self.items;
        self.editors.retain(|id, _| items.iter().any(|item| item.id == *id));
        self.hovered = self.chain_at(self.pointer);
    }

    fn settle_scopes(&mut self) {
        let shown: Vec<_> = self.items.iter().enumerate().filter_map(|(index, item)| Some((index, item.id, item.behaviour.modal?.step))).collect();
        while let Some(position) = self.scopes.iter().rposition(|scope| shown.iter().all(|(_, id, _)| *id != scope.id)) {
            let closed = self.scopes.remove(position);
            let returned = closed.opener.filter(|opener| self.find(*opener).is_some_and(|index| self.can_focus(index)));
            self.focus = returned.or_else(|| Some(id(FALLBACK_FOCUS)).filter(|id| self.find(*id).is_some()));
        }
        for (index, id, step) in shown {
            match self.scopes.iter_mut().find(|scope| scope.id == id) {
                Some(scope) if scope.step == step => {}
                Some(scope) => {
                    scope.step = step;
                    self.focus = self.first_focus(index);
                }
                None => {
                    self.scopes.push(Scope { id, step, opener: self.focus });
                    self.focus = self.first_focus(index);
                }
            }
        }
    }

    fn first_focus(&mut self, scope: usize) -> Option<Id> {
        let inside = scope..self.items[scope].end;
        let chosen = inside.clone().find(|index| self.items[*index].behaviour.autofocus && self.can_focus(*index));
        let found = chosen.or_else(|| self.stops(inside).first().copied()).map(|index| (index, self.items[index].id));
        if let Some((index, id)) = found
            && let Content::Field(field) = &self.items[index].content
        {
            self.editors.entry(id).or_default().select_all(&field.text);
        }
        found.map(|(_, id)| id)
    }

    pub(crate) fn find(&self, id: Id) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    fn can_focus(&self, index: usize) -> bool {
        let behaviour = &self.items[index].behaviour;
        behaviour.focusable && !behaviour.disabled
    }

    fn stops(&self, range: std::ops::Range<usize>) -> Vec<usize> {
        range.filter(|index| self.can_focus(*index) && !self.items[*index].behaviour.skipped_by_tab).collect()
    }

    fn scope(&self) -> usize {
        self.items.iter().rposition(|item| item.behaviour.modal.is_some()).unwrap_or(0)
    }

    fn up(&self, from: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(from), |index| self.items[*index].parent)
    }

    fn chain_at(&self, point: Option<Point>) -> Vec<Id> {
        let hit = point.and_then(|point| topmost(&self.items, point));
        hit.map(|hit| self.up(hit).map(|index| self.items[index].id).collect()).unwrap_or_default()
    }

    fn run(&mut self, state: &mut S, origin: usize, action: impl FnOnce(&mut S, &mut Context)) {
        let scrolled_areas = self.items.iter().filter_map(|item| Some((item.id, item.scroll?))).collect();
        let mut context = Context { size: self.size, origin: self.items[origin].rect, scrolled_areas, ..Context::default() };
        action(state, &mut context);
        self.settle(state, context);
    }

    fn settle(&mut self, state: &S, mut context: Context) {
        self.commands.append(&mut context.window);
        if let Some(text) = context.copied {
            let _ = clipboard::write(&text);
        }
        for id in context.reset {
            self.scrolls.remove(&id);
        }
        self.rebuild(state);
        if let Some((id, index)) = context.focus.and_then(|id| Some((id, self.find(id)?))) {
            if let Content::Field(field) = &self.items[index].content {
                self.editors.entry(id).or_default().select_all(&field.text);
            }
            self.focus = Some(id);
            self.show_focus(state);
        }
        if let Some((id, top, height)) = context.reveal
            && let Some(index) = self.find(id)
        {
            self.reveal(index, top, height);
            self.rebuild(state);
        }
    }

    fn reveal(&mut self, index: usize, top: f32, height: f32) {
        let item = &self.items[index];
        let (Some(visible), Some(scroll)) = (item.scroll, self.scrolls.get_mut(&item.id)) else { return };
        let header = scroll.viewport.height - visible.height;
        scroll.y = scroll.y.min(top - header).max(top + height - scroll.viewport.height);
        *scroll = scroll.limited();
    }

    fn show_focus(&mut self, state: &S) {
        let Some(index) = self.focus.and_then(|focus| self.find(focus)) else { return };
        let rect = self.items[index].rect;
        let holders: Vec<_> = self.up(index).skip(1).filter(|holder| self.items[*holder].scroll.is_some()).collect();
        for holder in holders {
            let area = self.items[holder].scroll.unwrap_or_default();
            let known = self.scrolls.get(&self.items[holder].id).copied().unwrap_or_default();
            if rect.height > area.height {
                continue;
            }
            let hidden = known.viewport.height - area.height;
            self.reveal(holder, rect.y - area.y + hidden + known.y - 6.0, rect.height + 12.0);
        }
        self.rebuild(state);
    }

    pub fn set_focus(&mut self, state: &mut S, target: Option<Id>) {
        if self.focus == target {
            return;
        }
        let blur = self.focus.and_then(|focus| self.find(focus)).and_then(|index| Some((index, self.items[index].handlers.blur.clone()?)));
        self.focus = target;
        self.caret_shown = true;
        if let Some((index, blur)) = blur {
            self.run(state, index, |state, context| blur(state, context));
        }
    }

    fn move_focus(&mut self, state: &mut S, back: bool) {
        let scope = self.scope();
        let stops = self.stops(scope..self.items[scope].end.max(scope + 1));
        if stops.is_empty() {
            return;
        }
        let now = self.focus.and_then(|focus| self.find(focus));
        let next = match now {
            Some(now) if back => stops.iter().rev().find(|stop| **stop < now).or(stops.last()),
            Some(now) => stops.iter().find(|stop| **stop > now).or(stops.first()),
            None if back => stops.last(),
            None => stops.first(),
        };
        self.focus_item(state, next.copied());
    }

    pub(crate) fn focus_item(&mut self, state: &mut S, index: Option<usize>) {
        let Some(index) = index else { return };
        let id = self.items[index].id;
        if let Content::Field(field) = &self.items[index].content {
            self.editors.entry(id).or_default().select_all(&field.text);
        }
        self.set_focus(state, Some(id));
        self.show_focus(state);
    }

    fn field(&self, index: usize) -> Option<&Field> {
        match &self.items[index].content {
            Content::Field(field) => Some(field),
            _ => None,
        }
    }

    fn focused_field(&self) -> Option<(usize, Field)> {
        let index = self.find(self.focus?)?;
        Some((index, self.field(index)?.clone()))
    }

    fn field_text(&self, index: usize, field: &Field) -> (Paragraph, Point) {
        let item = &self.items[index];
        let paragraph = if field.wrap {
            self.graphics.paragraph(&field.text, &item.font, true, field.align, Some(item.inner.width))
        } else {
            self.graphics.paragraph(&field.text, &item.font, false, TextAlign::Start, None)
        };
        let offset = self.editors.get(&item.id).map_or(0.0, |editor| editor.offset);
        let origin = Point { x: item.inner.x - offset, y: item.inner.y + ((item.inner.height - paragraph.size.height) / 2.0).max(0.0) };
        (paragraph, origin)
    }

    fn follow_caret(&mut self, index: usize) {
        let Some(field) = self.field(index).cloned().filter(|field| !field.wrap) else { return };
        let (paragraph, _) = self.field_text(index, &field);
        let (id, width) = (self.items[index].id, self.items[index].inner.width);
        let editor = self.editors.entry(id).or_default();
        editor.fit(&field.text);
        let x = paragraph.position(&field.text, editor.caret).x;
        editor.offset = editor.offset.min(x).max(x - width + 1.0).min((paragraph.size.width - width + 1.0).max(0.0)).max(0.0);
    }

    fn finish_edit(&mut self, state: &mut S, index: usize, edit: Edit) -> bool {
        self.caret_shown = true;
        let id = self.items[index].id;
        match edit {
            Edit::Ignored => return false,
            Edit::Moved => {}
            Edit::Changed(text) => {
                if let Some(change) = self.items[index].handlers.change.clone() {
                    self.run(state, index, |state, context| change(state, context, text));
                }
            }
        }
        if let Some(index) = self.find(id) {
            self.follow_caret(index);
        }
        true
    }

    pub fn character(&mut self, state: &mut S, letter: char) {
        self.insert(state, letter.encode_utf8(&mut [0; 4]));
    }

    fn insert(&mut self, state: &mut S, added: &str) {
        let Some((index, field)) = self.focused_field().filter(|(_, field)| !field.read_only) else { return };
        let added: String = added.chars().map(|letter| if letter == '\n' { ' ' } else { letter }).filter(|letter| !letter.is_control()).collect();
        if !added.is_empty() {
            let editor = self.editors.entry(self.items[index].id).or_default();
            editor.fit(&field.text);
            let edit = editor.insert(&field.text, &added);
            self.finish_edit(state, index, edit);
        }
    }

    pub fn can_change_field(&self) -> Option<bool> {
        self.focused_field().map(|(_, field)| !field.read_only)
    }

    pub fn command(&mut self, state: &mut S, command: FieldCommand) {
        let Some((index, field)) = self.focused_field() else { return };
        let editor = self.editors.entry(self.items[index].id).or_default();
        editor.fit(&field.text);
        let selected = editor.selected(&field.text).to_owned();
        match command {
            FieldCommand::SelectAll => editor.select_all(&field.text),
            FieldCommand::Paste => {
                if let Some(text) = clipboard::read() {
                    self.insert(state, text.trim_end_matches(['\r', '\n']));
                }
            }
            FieldCommand::Copy | FieldCommand::Cut if selected.is_empty() => {}
            FieldCommand::Copy | FieldCommand::Cut => {
                if clipboard::write(&selected).is_ok() && command == FieldCommand::Cut && !field.read_only {
                    let edit = editor.insert(&field.text, "");
                    self.finish_edit(state, index, edit);
                }
            }
        }
    }

    fn edit_by_key(&mut self, state: &mut S, key: &Key) -> bool {
        let Some((index, field)) = self.focused_field() else { return false };
        let command = match key.code {
            KeyCode::Letter('C') | KeyCode::Insert if key.control => Some(FieldCommand::Copy),
            KeyCode::Letter('X') if key.control => Some(FieldCommand::Cut),
            KeyCode::Letter('V') if key.control && !field.read_only => Some(FieldCommand::Paste),
            KeyCode::Insert if key.shift && !field.read_only => Some(FieldCommand::Paste),
            _ => None,
        };
        if let Some(command) = command.filter(|_| !key.alt) {
            self.command(state, command);
            return true;
        }
        if key.code == KeyCode::Enter
            && let Some(submit) = self.items[index].handlers.submit.clone()
        {
            self.run(state, index, |state, context| submit(state, context));
            return true;
        }
        let editor = self.editors.entry(self.items[index].id).or_default();
        editor.fit(&field.text);
        let edit = editor.press(&field.text, key, field.read_only);
        self.finish_edit(state, index, edit)
    }

    pub fn key(&mut self, state: &mut S, key: &Key) -> bool {
        self.from_keyboard = true;
        self.tooltip_shown = false;
        if self.items.is_empty() {
            return false;
        }
        if self.edit_by_key(state, key) {
            return true;
        }
        let scope = self.scope();
        let start = self.focus.and_then(|focus| self.find(focus)).unwrap_or(scope);
        if key.code == KeyCode::Tab && !key.control && !key.alt {
            self.move_focus(state, key.shift);
            return true;
        }
        let activates = matches!(key.code, KeyCode::Enter | KeyCode::Space) && !key.control && !key.alt;
        for index in self.up(start).collect::<Vec<_>>() {
            if let Some(handler) = self.items[index].handlers.key.clone() {
                let mut handled = false;
                self.run(state, index, |state, context| handled = handler(state, context, key));
                if handled {
                    return true;
                }
            }
            let Some(item) = self.items.get(index) else { return true };
            if activates && index == start && !item.behaviour.disabled && item.handlers.click.is_some() {
                self.click(state, index);
                return true;
            }
            if index == scope {
                break;
            }
        }
        self.arrow_focus(state, key) || self.scroll_by_key(state, start, key)
    }

    fn arrow_focus(&mut self, state: &mut S, key: &Key) -> bool {
        let scope = self.scope();
        if !self.items[scope].behaviour.modal.is_some_and(|modal| modal.arrows) {
            return false;
        }
        let stops = self.stops(scope..self.items[scope].end);
        match key.code {
            KeyCode::Down => self.move_focus(state, false),
            KeyCode::Up => self.move_focus(state, true),
            KeyCode::Home => self.focus_item(state, stops.first().copied()),
            KeyCode::End => self.focus_item(state, stops.last().copied()),
            _ => return false,
        }
        true
    }

    fn scroll_by_key(&mut self, state: &S, start: usize, key: &Key) -> bool {
        let Some(holder) = self.up(start).find(|index| self.items[*index].scroll.is_some()) else { return false };
        let id = self.items[holder].id;
        let page = self.scrolls.get(&id).map_or(0.0, |scroll| scroll.viewport.height * 0.9);
        let step = match key.code {
            KeyCode::Down => KEY_SCROLL,
            KeyCode::Up => -KEY_SCROLL,
            KeyCode::PageDown => page,
            KeyCode::PageUp => -page,
            KeyCode::Home => f32::MIN,
            KeyCode::End => f32::MAX,
            _ => return false,
        };
        self.scroll_by(state, id, 0.0, step)
    }

    fn scroll_by(&mut self, state: &S, id: Id, x: f32, y: f32) -> bool {
        let Some(scroll) = self.scrolls.get_mut(&id) else { return false };
        let moved = Scroll { x: scroll.x + x, y: scroll.y + y, ..*scroll }.limited();
        let changed = moved != *scroll;
        *scroll = moved;
        if changed {
            self.rebuild(state);
        }
        changed
    }

    pub fn wheel(&mut self, state: &S, point: Point, x: f32, y: f32) {
        self.tooltip_shown = false;
        let Some(hit) = topmost(&self.items, point) else { return };
        for index in self.up(hit).collect::<Vec<_>>() {
            if self.items[index].scroll.is_some() && self.scroll_by(state, self.items[index].id, x, y) {
                return;
            }
        }
    }

    fn click(&mut self, state: &mut S, index: usize) {
        if let Some(click) = self.items[index].handlers.click.clone() {
            self.run(state, index, |state, context| click(state, context));
        }
    }

    pub(crate) fn activate(&mut self, state: &mut S, index: usize) {
        if let Some(action) = self.items[index].handlers.press.clone() {
            self.run(state, index, |state, context| action(state, context, Press { button: MouseButton::Left, shift: false, control: false }));
        } else {
            self.click(state, index);
        }
    }

    pub(crate) fn change(&mut self, state: &mut S, index: usize, text: String) {
        if let Some(change) = self.items[index].handlers.change.clone() {
            self.run(state, index, |state, context| change(state, context, text));
        }
    }

    pub fn act(&mut self, state: &mut S, action: impl FnOnce(&mut S, &mut Context)) {
        let mut context = Context { size: self.size, ..Context::default() };
        action(state, &mut context);
        self.settle(state, context);
    }

    pub fn sleep(&mut self) {
        self.asleep = true;
        self.items = Vec::new();
        self.pointer = None;
        self.grip = None;
    }

    pub fn wake(&mut self, state: &S) {
        if std::mem::take(&mut self.asleep) {
            self.rebuild(state);
        }
    }

    fn bars(&self, index: usize) -> [Option<(Rect, Rect)>; 2] {
        let item = &self.items[index];
        let (Some(area), Some(scroll)) = (item.scroll, self.scrolls.get(&item.id)) else { return [None, None] };
        let bar = |viewport: f32, content: f32, offset: f32, length: f32| {
            (content > viewport + 0.5).then(|| {
                let thumb = (length * viewport / content).max(SHORTEST_THUMB).min(length);
                (thumb, (length - thumb) * offset / (content - viewport))
            })
        };
        let down = bar(scroll.viewport.height, scroll.content.height, scroll.y, area.height).map(|(thumb, start)| {
            let track = Rect::new(area.right() - BAR_WIDTH, area.y, BAR_WIDTH, area.height);
            (track, Rect { y: track.y + start, height: thumb, ..track })
        });
        let across = bar(scroll.viewport.width, scroll.content.width, scroll.x, area.width).map(|(thumb, start)| {
            let track = Rect::new(area.x, area.bottom() - BAR_WIDTH, area.width, BAR_WIDTH);
            (track, Rect { x: track.x + start, width: thumb, ..track })
        });
        [down, across]
    }

    fn bar_at(&self, hit: usize, point: Point) -> Option<(Id, bool, Rect, Rect)> {
        self.up(hit).filter(|index| self.items[*index].clip.contains(point)).find_map(|index| {
            let bars = self.bars(index).into_iter().zip([true, false]);
            bars.filter_map(|(bar, vertical)| bar.map(|(track, thumb)| (self.items[index].id, vertical, track, thumb))).find(|(_, _, track, _)| track.contains(point))
        })
    }

    pub fn press(&mut self, state: &mut S, point: Point, press: Press, double: bool) {
        self.from_keyboard = false;
        self.tooltip_shown = false;
        self.pointer = Some(point);
        let Some(hit) = topmost(&self.items, point) else { return };
        if press.button == MouseButton::Left
            && let Some((id, vertical, track, thumb)) = self.bar_at(hit, point)
        {
            let (at, start, length) = if vertical { (point.y, thumb.y, thumb.height) } else { (point.x, thumb.x, thumb.width) };
            if thumb.contains(point) {
                let offset = self.scrolls.get(&id).map_or(0.0, |scroll| if vertical { scroll.y } else { scroll.x });
                self.grip = Some(Grip::Bar { id, vertical, from: at, offset });
            } else {
                let page = (if vertical { track.height } else { track.width }) * if at < start { -0.9 } else { 0.9 } * f32::from(length > 0.0);
                self.scroll_by(state, id, if vertical { 0.0 } else { page }, if vertical { page } else { 0.0 });
            }
            return;
        }
        let chain: Vec<_> = self.up(hit).map(|index| self.items[index].id).collect();
        if self.up(hit).any(|index| self.items[index].behaviour.disabled) {
            return;
        }
        let focus = self.up(hit).find(|index| self.can_focus(*index)).map(|index| self.items[index].id);
        self.set_focus(state, focus);
        if let Some(index) = focus.and_then(|focus| self.find(focus))
            && let Some(field) = self.field(index).cloned()
        {
            self.press_text(index, &field, point, press, double);
            return;
        }
        for id in chain {
            let Some(index) = self.find(id) else { return };
            let (rect, handlers) = (self.items[index].rect, self.items[index].handlers.clone());
            if let Some(action) = handlers.press {
                self.run(state, index, |state, context| action(state, context, press));
            }
            if press.button == MouseButton::Right {
                if let Some(action) = handlers.context {
                    return self.run(state, index, |state, context| action(state, context, point));
                }
                continue;
            }
            if let Some(action) = handlers.double_click.filter(|_| double) {
                return self.run(state, index, |state, context| action(state, context));
            }
            if let Some(action) = handlers.drag {
                self.grip = Some(Grip::Drag { id, start: point, area: rect });
                return self.run(state, index, |state, context| action(state, context, Drag { start: point, now: point, area: rect }));
            }
            if handlers.click.is_some() {
                self.grip = Some(Grip::Click(id));
                return;
            }
        }
    }

    fn press_text(&mut self, index: usize, field: &Field, point: Point, press: Press, double: bool) {
        let at = self.text_index(index, field, point);
        let id = self.items[index].id;
        let editor = self.editors.entry(id).or_default();
        editor.fit(&field.text);
        let (start, end) = editor.range();
        if press.button == MouseButton::Right {
            if start == end || !(start..=end).contains(&at) {
                editor.move_to(at, false);
            }
            self.commands.push(WindowCommand::FieldMenu);
        } else if double {
            editor.select_word(&field.text, at);
        } else {
            editor.move_to(at, press.shift);
            self.grip = Some(Grip::Text(id));
        }
        self.caret_shown = true;
    }

    fn text_index(&self, index: usize, field: &Field, point: Point) -> usize {
        let (paragraph, origin) = self.field_text(index, field);
        paragraph.index_at(&field.text, Point { x: point.x - origin.x, y: point.y - origin.y })
    }

    pub fn release(&mut self, state: &mut S, point: Point) {
        self.pointer = Some(point);
        if let Some(Grip::Click(id)) = self.grip.take()
            && self.chain_at(Some(point)).contains(&id)
            && let Some(index) = self.find(id)
        {
            self.click(state, index);
        }
    }

    pub fn is_held(&self) -> bool {
        self.grip.is_some()
    }

    pub fn lose_grip(&mut self) {
        self.grip = None;
    }

    pub fn pointer(&mut self, state: &mut S, point: Option<Point>) -> bool {
        self.pointer = point;
        if let (Some(grip), Some(point)) = (self.grip, point) {
            return self.pull(state, grip, point);
        }
        let chain = self.chain_at(point);
        let changed = chain.first() != self.hovered.first();
        if changed {
            self.hover_since = Instant::now();
            self.tooltip_shown = false;
        }
        let left = std::mem::replace(&mut self.hovered, chain);
        let mut watched = false;
        let outside = Point { x: f32::MIN, y: f32::MIN };
        for id in left.iter().filter(|_| changed).chain(&self.hovered.clone()) {
            let Some(index) = self.find(*id) else { continue };
            let inside = self.hovered.contains(id);
            if let Some(action) = self.items[index].handlers.hover.clone().filter(|_| inside != left.contains(id) || inside) {
                let now = point.filter(|_| inside).unwrap_or(outside);
                let area = self.items[index].rect;
                self.run(state, index, |state, context| action(state, context, Drag { start: now, now, area }));
                watched = true;
            }
        }
        changed || watched
    }

    fn pull(&mut self, state: &mut S, grip: Grip, point: Point) -> bool {
        match grip {
            Grip::Click(_) => return false,
            Grip::Drag { id, start, area } => {
                let Some(index) = self.find(id) else { return false };
                if let Some(action) = self.items[index].handlers.drag.clone() {
                    self.run(state, index, |state, context| action(state, context, Drag { start, now: point, area }));
                }
            }
            Grip::Text(id) => {
                let Some(index) = self.find(id) else { return false };
                let Some(field) = self.field(index).cloned() else { return false };
                let at = self.text_index(index, &field, point);
                self.editors.entry(id).or_default().move_to(at, true);
                self.follow_caret(index);
            }
            Grip::Bar { id, vertical, from, offset } => {
                let Some(index) = self.find(id) else { return false };
                let [down, across] = self.bars(index);
                let (Some((track, thumb)), Some(scroll)) = (if vertical { down } else { across }, self.scrolls.get_mut(&id)) else { return false };
                let (moved, free, hidden) = if vertical {
                    (point.y - from, track.height - thumb.height, scroll.content.height - scroll.viewport.height)
                } else {
                    (point.x - from, track.width - thumb.width, scroll.content.width - scroll.viewport.width)
                };
                let target = offset + if free > 0.0 { moved * hidden / free } else { 0.0 };
                *(if vertical { &mut scroll.y } else { &mut scroll.x }) = target;
                *scroll = scroll.limited();
                self.rebuild(state);
            }
        }
        true
    }

    pub fn cursor(&self) -> Cursor {
        let held = match self.grip {
            Some(Grip::Drag { id, .. }) => self.find(id).and_then(|index| self.items[index].behaviour.cursor),
            _ => None,
        };
        let hovered = || self.hovered.iter().filter_map(|id| self.find(*id)).find_map(|index| {
            let behaviour = &self.items[index].behaviour;
            if behaviour.disabled { Some(Cursor::Arrow) } else { behaviour.cursor }
        });
        held.or_else(hovered).unwrap_or_default()
    }

    pub fn tick(&mut self) -> bool {
        let mut changed = false;
        if self.can_change_field().is_some() {
            self.caret_shown = !self.caret_shown;
            changed = true;
        }
        if !self.tooltip_shown && self.grip.is_none() && self.hover_since.elapsed() >= TOOLTIP_DELAY && self.tooltip().is_some() {
            self.tooltip_shown = true;
            changed = true;
        }
        changed
    }

    fn tooltip(&self) -> Option<Rc<str>> {
        self.pointer?;
        self.hovered.iter().filter_map(|id| self.find(*id)).find_map(|index| {
            let item = &self.items[index];
            if item.tooltip.is_some() {
                return item.tooltip.clone();
            }
            let Content::Text(text) = &item.content else { return None };
            let natural = self.graphics.paragraph(&text.text, &item.font, false, TextAlign::Start, None);
            (!text.wrap && natural.size.width > item.inner.width + 0.5).then(|| text.text.clone())
        })
    }

    pub fn caret(&self) -> Option<Rect> {
        let (index, field) = self.focused_field()?;
        let (paragraph, origin) = self.field_text(index, &field);
        let mut editor = self.editors.get(&self.items[index].id).cloned().unwrap_or_default();
        editor.fit(&field.text);
        let at = paragraph.position(&field.text, editor.caret);
        let font = self.items[index].font;
        Some(Rect::new(origin.x + at.x, origin.y + at.y, 1.0, font.size * font.line_height))
    }

    pub fn paint(&self, canvas: &Canvas) {
        let mut clip: Option<Rect> = None;
        let set_clip = |clip: &mut Option<Rect>, next: Option<Rect>| {
            if *clip != next {
                if clip.is_some() {
                    canvas.unclip();
                }
                if let Some(rect) = next {
                    canvas.clip(rect);
                }
                *clip = next;
            }
        };
        let mut open: Vec<usize> = Vec::new();
        for index in 0..=self.items.len() {
            while let Some(finished) = open.pop_if(|holder| self.items[*holder].end <= index) {
                set_clip(&mut clip, Some(self.items[finished].clip));
                self.paint_bars(canvas, finished);
            }
            let Some(item) = self.items.get(index) else { break };
            if item.scroll.is_some() {
                open.push(index);
            }
            if !item.rect.expanded(if item.paint.shadow { 60.0 } else { 0.0 }).intersection(item.clip).is_empty() {
                set_clip(&mut clip, Some(item.clip));
                canvas.set_opacity(item.opacity);
                self.paint_item(canvas, index);
            }
        }
        canvas.set_opacity(1.0);
        if let Some(index) = self.focus.and_then(|focus| self.find(focus)) {
            let item = &self.items[index];
            let field = matches!(item.content, Content::Field(_));
            let shown = if field { self.field(index).is_some_and(|field| !field.read_only) } else { self.from_keyboard && item.behaviour.modal.is_none() };
            if shown && item.paint.focus_ring != FocusRing::Hidden {
                set_clip(&mut clip, Some(item.clip));
                let distance = if item.paint.focus_ring == FocusRing::Inner { 0.0 } else { 4.0 };
                let ring = item.rect.expanded(distance);
                let radius = if distance > 0.0 { item.paint.corners[0].max(2.0) + 3.0 } else { item.paint.corners[0].max(2.0) };
                canvas.outline(ring, radius, 2.0, Tint::Down, false);
            }
        }
        set_clip(&mut clip, None);
        if self.tooltip_shown
            && let (Some(text), Some(point)) = (self.tooltip(), self.pointer)
        {
            self.paint_tooltip(canvas, &text, point);
        }
    }

    fn paint_item(&self, canvas: &Canvas, index: usize) {
        let item = &self.items[index];
        let paint = &item.paint;
        if paint.shadow {
            canvas.shadow(item.rect, paint.corners[0]);
        }
        let hovered = paint.hover.filter(|_| self.grip.is_none_or(|grip| matches!(grip, Grip::Click(_))) && !item.behaviour.disabled && self.hovered.contains(&item.id));
        if let Some(tint) = hovered.or(paint.background) {
            canvas.fill_corners(item.rect, paint.corners, tint);
        }
        if let Some(tint) = paint.border.tint {
            canvas.outline(item.rect, paint.corners[0], paint.border.width, tint, paint.border.dashed);
        }
        let Rect { x, y, width, height } = item.rect;
        let sides = [
            (paint.lines.left, Rect::new(x, y, 1.0, height)),
            (paint.lines.top, Rect::new(x, y, width, 1.0)),
            (paint.lines.right, Rect::new(x + width - 1.0, y, 1.0, height)),
            (paint.lines.bottom, Rect::new(x, y + height - 1.0, width, 1.0)),
        ];
        sides.into_iter().filter(|(shown, _)| *shown).for_each(|(_, side)| canvas.fill(side, 0.0, Tint::Line));
        if paint.marker {
            canvas.fill(Rect::new(x, y, 3.0, height), 0.0, Tint::Accent);
        }
        match &item.content {
            Content::None => {}
            Content::Text(text) => canvas.text(&text.text, &item.font, item.inner, text.wrap, text.align),
            Content::Icon { path, turned } => canvas.icon(path, item.inner, *turned, item.font.tint),
            Content::Drawing(draw) => draw(canvas, item.inner),
            Content::Field(field) => self.paint_field(canvas, index, field),
        }
    }

    fn paint_field(&self, canvas: &Canvas, index: usize, field: &Field) {
        let item = &self.items[index];
        let (paragraph, origin) = self.field_text(index, field);
        let focused = self.focus == Some(item.id);
        canvas.clip(Rect { width: item.inner.width + 1.0, ..item.inner }.intersection(item.clip));
        if field.text.is_empty() {
            canvas.text(&field.placeholder.into(), &Font { tint: Tint::Muted, ..item.font }, Rect { y: origin.y, ..item.inner }, false, TextAlign::Start);
        }
        if focused && let Some(editor) = self.editors.get(&item.id) {
            let mut editor = editor.clone();
            editor.fit(&field.text);
            let (start, end) = editor.range();
            if start != end {
                canvas.set_opacity(SELECTION_OPACITY);
                for part in paragraph.ranges(&field.text, start, end) {
                    canvas.fill(Rect { x: part.x + origin.x, y: part.y + origin.y, ..part }, 0.0, Tint::Down);
                }
                canvas.set_opacity(item.opacity);
            }
        }
        canvas.paragraph(&paragraph, origin, item.font.tint);
        if focused && !field.read_only && self.caret_shown
            && let Some(caret) = self.caret()
        {
            canvas.fill(caret, 0.0, Tint::Ink);
        }
        canvas.unclip();
    }

    fn paint_bars(&self, canvas: &Canvas, index: usize) {
        let id = self.items[index].id;
        let held = matches!(self.grip, Some(Grip::Bar { id: held, .. }) if held == id);
        if !held && !self.hovered.contains(&id) {
            return;
        }
        for (track, thumb) in self.bars(index).into_iter().flatten() {
            let wide = held || self.pointer.is_some_and(|point| track.contains(point));
            let edge = if wide { 2.0 } else { 3.5 };
            canvas.set_opacity(if wide { 0.9 } else { 0.5 });
            canvas.fill(thumb.expanded(-edge), (BAR_WIDTH - 2.0 * edge) / 2.0, Tint::Edge);
            canvas.set_opacity(1.0);
        }
    }

    fn paint_tooltip(&self, canvas: &Canvas, text: &Rc<str>, point: Point) {
        let font = Font { size: 12.5, ..Font::default() };
        let natural = self.graphics.paragraph(text, &font, false, TextAlign::Start, None).size.width.ceil();
        let width = natural.min(TOOLTIP_WIDTH).min(self.size.width - 40.0);
        let paragraph = self.graphics.paragraph(text, &font, true, TextAlign::Start, Some(width));
        let size = Size { width: width + 18.0, height: paragraph.size.height + 10.0 };
        let below = point.y + 20.0;
        let y = if below + size.height > self.size.height - 4.0 { point.y - size.height - 8.0 } else { below };
        let rect = Rect::new((point.x + 4.0).min(self.size.width - size.width - 4.0).max(4.0), y.max(4.0), size.width, size.height);
        canvas.fill(rect, 7.0, Tint::Ink);
        canvas.paragraph(&paragraph, Point { x: rect.x + 9.0, y: rect.y + 5.0 }, Tint::Background);
    }
}
