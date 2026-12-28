use std::borrow::Cow;
use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use crate::context::Context;
use crate::geometry::{Edges, Point, Rect, Size};
use crate::input::Key;
use crate::painter::Canvas;
use crate::theme::Tint;

pub type Id = u64;

pub fn id(name: &str) -> Id {
    let mut hasher = DefaultHasher::new();
    name.hash(&mut hasher);
    hasher.finish() | 1 << 63
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Axis {
    Row,
    #[default]
    Column,
    Grid(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    Between,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Place {
    #[default]
    Flow,
    Inset {
        left: Option<f32>,
        top: Option<f32>,
        right: Option<f32>,
        bottom: Option<f32>,
    },
    Near(Point),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Basis {
    #[default]
    Content,
    Zero,
    Length(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub axis: Axis,
    pub wrap: bool,
    pub gap: f32,
    pub line_gap: f32,
    pub padding: Edges,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub min: Size,
    pub max: Size,
    pub grow: f32,
    pub shrink: bool,
    pub basis: Basis,
    pub align: Align,
    pub align_self: Option<Align>,
    pub justify: Justify,
    pub place: Place,
    pub scroll_x: bool,
    pub scroll_y: bool,
    pub sticky: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            axis: Axis::Column,
            wrap: false,
            gap: 0.0,
            line_gap: 0.0,
            padding: Edges::default(),
            width: None,
            height: None,
            min: Size::default(),
            max: Size { width: f32::INFINITY, height: f32::INFINITY },
            grow: 0.0,
            shrink: false,
            basis: Basis::Content,
            align: Align::Stretch,
            align_self: None,
            justify: Justify::Start,
            place: Place::Flow,
            scroll_x: false,
            scroll_y: false,
            sticky: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Border {
    pub width: f32,
    pub tint: Option<Tint>,
    pub dashed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lines {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FocusRing {
    #[default]
    Outer,
    Inner,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Paint {
    pub background: Option<Tint>,
    pub hover: Option<Tint>,
    pub border: Border,
    pub lines: Lines,
    pub corners: [f32; 4],
    pub shadow: bool,
    pub marker: bool,
    pub faded: bool,
    pub focus_ring: FocusRing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub size: f32,
    pub weight: u16,
    pub line_height: f32,
    pub display: bool,
    pub tabular: bool,
    pub tint: Tint,
}

impl Default for Font {
    fn default() -> Self {
        Self { size: 13.5, weight: 400, line_height: 1.35, display: false, tabular: false, tint: Tint::Ink }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FontChange {
    pub size: Option<f32>,
    pub weight: Option<u16>,
    pub line_height: Option<f32>,
    pub display: Option<bool>,
    pub tabular: Option<bool>,
    pub tint: Option<Tint>,
}

impl FontChange {
    pub fn apply(self, font: Font) -> Font {
        Font {
            size: self.size.unwrap_or(font.size),
            weight: self.weight.unwrap_or(font.weight),
            line_height: self.line_height.unwrap_or(font.line_height),
            display: self.display.unwrap_or(font.display),
            tabular: self.tabular.unwrap_or(font.tabular),
            tint: self.tint.unwrap_or(font.tint),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Clone)]
pub struct Text {
    pub text: Rc<str>,
    pub wrap: bool,
    pub align: TextAlign,
}

#[derive(Clone)]
pub struct Field {
    pub text: Rc<str>,
    pub placeholder: &'static str,
    pub read_only: bool,
    pub wrap: bool,
    pub align: TextAlign,
}

pub type Drawing = Rc<dyn Fn(&Canvas, Rect)>;

#[derive(Clone, Default)]
pub enum Content {
    #[default]
    None,
    Text(Text),
    Icon {
        path: &'static str,
        turned: bool,
    },
    Drawing(Drawing),
    Field(Field),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    None,
    Button,
    Checkbox,
    Switch,
    Tab,
    TabPanel,
    Group,
    Toolbar,
    Navigation,
    Main,
    Region,
    Dialog,
    Menu,
    Grid,
    Row,
    Cell,
    ColumnHeader,
    Heading,
    Image,
    Slider,
    Status,
    Alert,
    Field,
    Combo,
    List,
    ListItem,
    Progress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Off,
    Mixed,
    On,
}

#[derive(Clone, Default)]
pub struct Access {
    pub role: Role,
    pub label: Option<Rc<str>>,
    pub description: Option<Rc<str>>,
    pub value: Option<Rc<str>>,
    pub toggled: Option<Toggle>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub invalid: bool,
    pub row: Option<usize>,
    pub rows: Option<usize>,
    pub ascending: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub button: MouseButton,
    pub shift: bool,
    pub control: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub start: Point,
    pub now: Point,
    pub area: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Text,
    ResizeHorizontal,
    ResizeVertical,
}

pub type Handler<S> = Rc<dyn Fn(&mut S, &mut Context)>;
pub type Handler1<S, T> = Rc<dyn Fn(&mut S, &mut Context, T)>;
pub type KeyHandler<S> = Rc<dyn Fn(&mut S, &mut Context, &Key) -> bool>;

pub struct Handlers<S> {
    pub click: Option<Handler<S>>,
    pub double_click: Option<Handler<S>>,
    pub press: Option<Handler1<S, Press>>,
    pub context: Option<Handler1<S, Point>>,
    pub drag: Option<Handler1<S, Drag>>,
    pub hover: Option<Handler1<S, Drag>>,
    pub key: Option<KeyHandler<S>>,
    pub change: Option<Handler1<S, String>>,
    pub submit: Option<Handler<S>>,
    pub blur: Option<Handler<S>>,
}

impl<S> Default for Handlers<S> {
    fn default() -> Self {
        Self { click: None, double_click: None, press: None, context: None, drag: None, hover: None, key: None, change: None, submit: None, blur: None }
    }
}

impl<S> Clone for Handlers<S> {
    fn clone(&self) -> Self {
        Self {
            click: self.click.clone(),
            double_click: self.double_click.clone(),
            press: self.press.clone(),
            context: self.context.clone(),
            drag: self.drag.clone(),
            hover: self.hover.clone(),
            key: self.key.clone(),
            change: self.change.clone(),
            submit: self.submit.clone(),
            blur: self.blur.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modal {
    pub step: u64,
    pub arrows: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Behaviour {
    pub focusable: bool,
    pub skipped_by_tab: bool,
    pub autofocus: bool,
    pub disabled: bool,
    pub cursor: Option<Cursor>,
    pub modal: Option<Modal>,
}

pub struct Node<S> {
    pub key: Option<u64>,
    pub id: Option<Id>,
    pub style: Style,
    pub paint: Paint,
    pub font: FontChange,
    pub content: Content,
    pub children: Vec<Node<S>>,
    pub access: Access,
    pub behaviour: Behaviour,
    pub tooltip: Option<Rc<str>>,
    pub handlers: Option<Box<Handlers<S>>>,
    pub natural: Cell<Option<f32>>,
    pub heights: Cell<[Option<(u32, f32)>; 2]>,
}

impl<S> Default for Node<S> {
    fn default() -> Self {
        Self {
            key: None,
            id: None,
            style: Style::default(),
            paint: Paint::default(),
            font: FontChange::default(),
            content: Content::None,
            children: Vec::new(),
            access: Access::default(),
            behaviour: Behaviour::default(),
            tooltip: None,
            handlers: None,
            natural: Cell::default(),
            heights: Cell::default(),
        }
    }
}

pub fn row<S>() -> Node<S> {
    Node { style: Style { axis: Axis::Row, align: Align::Center, ..Style::default() }, ..Node::default() }
}

pub fn column<S>() -> Node<S> {
    Node::default()
}

pub fn grid<S>(column_width: f32) -> Node<S> {
    Node { style: Style { axis: Axis::Grid(column_width), ..Style::default() }, ..Node::default() }
}

pub fn text<S>(text: impl Into<Cow<'static, str>>) -> Node<S> {
    let text = Text { text: text.into().into(), wrap: false, align: TextAlign::Start };
    Node { content: Content::Text(text), style: Style { shrink: true, ..Style::default() }, ..Node::default() }
}

pub fn paragraph<S>(content: impl Into<Cow<'static, str>>) -> Node<S> {
    text(content).wrapped()
}

pub fn icon<S>(path: &'static str, size: f32) -> Node<S> {
    Node { content: Content::Icon { path, turned: false }, ..Node::default() }.width(size).height(size)
}

pub fn input<S>(text: impl Into<Rc<str>>) -> Node<S> {
    let field = Field { text: text.into(), placeholder: "", read_only: false, wrap: false, align: TextAlign::Start };
    Node { content: Content::Field(field), ..Node::default() }.role(Role::Field).focusable().cursor(Cursor::Text)
}

pub fn selectable<S>(text: impl Into<Rc<str>>, align: TextAlign) -> Node<S> {
    let field = Field { text: text.into(), placeholder: "", read_only: true, wrap: true, align };
    Node { content: Content::Field(field), ..Node::default() }.skipped_by_tab().focusable().cursor(Cursor::Text).shrink()
}

pub fn drawing<S>(width: f32, height: f32, draw: impl Fn(&Canvas, Rect) + 'static) -> Node<S> {
    Node { content: Content::Drawing(Rc::new(draw)), ..Node::default() }.width(width).height(height)
}

pub fn spacer<S>() -> Node<S> {
    column().grow()
}

impl<S> Node<S> {
    pub fn id(mut self, name: &str) -> Self {
        self.id = Some(id(name));
        self
    }

    pub fn key(mut self, key: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        self.key = Some(hasher.finish());
        self
    }

    pub fn child(mut self, child: Node<S>) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = Node<S>>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn when(self, condition: bool, change: impl FnOnce(Self) -> Self) -> Self {
        if condition { change(self) } else { self }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        (self.style.gap, self.style.line_gap) = (gap, gap);
        self
    }

    pub fn line_gap(mut self, gap: f32) -> Self {
        self.style.line_gap = gap;
        self
    }

    pub fn wrap(mut self) -> Self {
        self.style.wrap = true;
        self
    }

    pub fn padding(self, vertical: f32, horizontal: f32) -> Self {
        self.edges(horizontal, vertical, horizontal, vertical)
    }

    pub fn edges(mut self, left: f32, top: f32, right: f32, bottom: f32) -> Self {
        self.style.padding = Edges { left, top, right, bottom };
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.style.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.style.height = Some(height);
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.style.min.width = width;
        self
    }

    pub fn min_height(mut self, height: f32) -> Self {
        self.style.min.height = height;
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.style.max.width = width;
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.style.max.height = height;
        self
    }

    pub fn grow(self) -> Self {
        self.grow_by(1.0)
    }

    pub fn grow_by(mut self, share: f32) -> Self {
        self.style.grow = share;
        if self.style.basis == Basis::Content {
            self.style.basis = Basis::Zero;
        }
        self
    }

    pub fn basis(mut self, basis: f32) -> Self {
        self.style.basis = Basis::Length(basis);
        self
    }

    pub fn shrink(mut self) -> Self {
        self.style.shrink = true;
        self
    }

    pub fn rigid(mut self) -> Self {
        self.style.shrink = false;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.style.align = align;
        self
    }

    pub fn align_self(mut self, align: Align) -> Self {
        self.style.align_self = Some(align);
        self
    }

    pub fn justify(mut self, justify: Justify) -> Self {
        self.style.justify = justify;
        self
    }

    pub fn centered(self) -> Self {
        self.align(Align::Center).justify(Justify::Center)
    }

    pub fn inset(mut self, left: Option<f32>, top: Option<f32>, right: Option<f32>, bottom: Option<f32>) -> Self {
        self.style.place = Place::Inset { left, top, right, bottom };
        self
    }

    pub fn cover(self) -> Self {
        self.inset(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
    }

    pub fn near(mut self, point: Point) -> Self {
        self.style.place = Place::Near(point);
        self
    }

    pub fn scroll(mut self) -> Self {
        self.style.scroll_y = true;
        self.style.shrink = true;
        self
    }

    pub fn scroll_both(mut self) -> Self {
        self.style.scroll_x = true;
        self.scroll()
    }

    pub fn scroll_sideways(mut self) -> Self {
        self.style.scroll_x = true;
        self
    }

    pub fn sticky(mut self) -> Self {
        self.style.sticky = true;
        self
    }

    pub fn background(mut self, tint: Tint) -> Self {
        self.paint.background = Some(tint);
        self
    }

    pub fn hover(mut self, tint: Tint) -> Self {
        self.paint.hover = Some(tint);
        self
    }

    pub fn border(mut self, width: f32, tint: Tint) -> Self {
        self.paint.border = Border { width, tint: Some(tint), dashed: false };
        self
    }

    pub fn dashed(mut self) -> Self {
        self.paint.border.dashed = true;
        self
    }

    pub fn line_left(mut self) -> Self {
        self.paint.lines.left = true;
        self
    }

    pub fn line_top(mut self) -> Self {
        self.paint.lines.top = true;
        self
    }

    pub fn line_right(mut self) -> Self {
        self.paint.lines.right = true;
        self
    }

    pub fn line_bottom(mut self) -> Self {
        self.paint.lines.bottom = true;
        self
    }

    pub fn radius(self, radius: f32) -> Self {
        self.corners([radius; 4])
    }

    pub fn corners(mut self, corners: [f32; 4]) -> Self {
        self.paint.corners = corners;
        self
    }

    pub fn shadow(mut self) -> Self {
        self.paint.shadow = true;
        self
    }

    pub fn marker(mut self, shown: bool) -> Self {
        self.paint.marker = shown;
        self
    }

    pub fn inner_ring(mut self) -> Self {
        self.paint.focus_ring = FocusRing::Inner;
        self
    }

    pub fn without_ring(mut self) -> Self {
        self.paint.focus_ring = FocusRing::Hidden;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.font.size = Some(size);
        self
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.font.weight = Some(weight);
        self
    }

    pub fn strong(self) -> Self {
        self.weight(700)
    }

    pub fn line_height(mut self, height: f32) -> Self {
        self.font.line_height = Some(height);
        self
    }

    pub fn display(mut self) -> Self {
        self.font.display = Some(true);
        self
    }

    pub fn tabular(mut self) -> Self {
        self.font.tabular = Some(true);
        self
    }

    pub fn tint(mut self, tint: Tint) -> Self {
        self.font.tint = Some(tint);
        self
    }

    pub fn muted(self) -> Self {
        self.tint(Tint::Muted)
    }

    pub fn wrapped(mut self) -> Self {
        if let Content::Text(text) = &mut self.content {
            text.wrap = true;
        }
        self
    }

    pub fn text_align(mut self, align: TextAlign) -> Self {
        if let Content::Text(text) = &mut self.content {
            text.align = align;
        }
        self
    }

    pub fn placeholder(mut self, text: &'static str) -> Self {
        if let Content::Field(field) = &mut self.content {
            field.placeholder = text;
        }
        self
    }

    pub fn turned(mut self, turn: bool) -> Self {
        if let Content::Icon { turned, .. } = &mut self.content {
            *turned = turn;
        }
        self
    }

    pub fn role(mut self, role: Role) -> Self {
        self.access.role = role;
        self
    }

    pub fn label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.access.label = Some(label.into().into());
        self
    }

    pub fn description(mut self, description: impl Into<Cow<'static, str>>) -> Self {
        self.access.description = Some(description.into().into());
        self
    }

    pub fn value(mut self, value: impl Into<Cow<'static, str>>) -> Self {
        self.access.value = Some(value.into().into());
        self
    }

    pub fn toggled(mut self, toggle: Toggle) -> Self {
        self.access.toggled = Some(toggle);
        self
    }

    pub fn pressed(self, pressed: bool) -> Self {
        self.toggled(if pressed { Toggle::On } else { Toggle::Off })
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.access.selected = Some(selected);
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.access.invalid = invalid;
        self
    }

    pub fn rows(mut self, count: usize) -> Self {
        self.access.rows = Some(count);
        self
    }

    pub fn row_index(mut self, index: usize) -> Self {
        self.access.row = Some(index);
        self
    }

    pub fn ascending(mut self, ascending: bool) -> Self {
        self.access.ascending = Some(ascending);
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.access.expanded = Some(expanded);
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<Cow<'static, str>>) -> Self {
        self.tooltip = Some(tooltip.into().into());
        self
    }

    pub fn focusable(mut self) -> Self {
        self.behaviour.focusable = true;
        self
    }

    pub fn skipped_by_tab(mut self) -> Self {
        self.behaviour.skipped_by_tab = true;
        self
    }

    pub fn autofocus(mut self) -> Self {
        self.behaviour.autofocus = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.behaviour.disabled = disabled;
        self.paint.faded = disabled;
        self
    }

    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.behaviour.cursor = Some(cursor);
        self
    }

    pub fn modal(mut self, step: impl Hash, arrows: bool) -> Self {
        let mut hasher = DefaultHasher::new();
        step.hash(&mut hasher);
        self.behaviour.modal = Some(Modal { step: hasher.finish(), arrows });
        self
    }

    fn handlers(&mut self) -> &mut Handlers<S> {
        self.handlers.get_or_insert_default()
    }

    pub fn on_click(mut self, action: impl Fn(&mut S, &mut Context) + 'static) -> Self {
        self.handlers().click = Some(Rc::new(action));
        self
    }

    pub fn on_double_click(mut self, action: impl Fn(&mut S, &mut Context) + 'static) -> Self {
        self.handlers().double_click = Some(Rc::new(action));
        self
    }

    pub fn on_press(mut self, action: impl Fn(&mut S, &mut Context, Press) + 'static) -> Self {
        self.handlers().press = Some(Rc::new(action));
        self
    }

    pub fn on_context(mut self, action: impl Fn(&mut S, &mut Context, Point) + 'static) -> Self {
        self.handlers().context = Some(Rc::new(action));
        self
    }

    pub fn on_drag(mut self, action: impl Fn(&mut S, &mut Context, Drag) + 'static) -> Self {
        self.handlers().drag = Some(Rc::new(action));
        self
    }

    pub fn on_hover(mut self, action: impl Fn(&mut S, &mut Context, Drag) + 'static) -> Self {
        self.handlers().hover = Some(Rc::new(action));
        self
    }

    pub fn on_key(mut self, action: impl Fn(&mut S, &mut Context, &Key) -> bool + 'static) -> Self {
        self.handlers().key = Some(Rc::new(action));
        self
    }

    pub fn on_change(mut self, action: impl Fn(&mut S, &mut Context, String) + 'static) -> Self {
        self.handlers().change = Some(Rc::new(action));
        self
    }

    pub fn on_submit(mut self, action: impl Fn(&mut S, &mut Context) + 'static) -> Self {
        self.handlers().submit = Some(Rc::new(action));
        self
    }

    pub fn on_blur(mut self, action: impl Fn(&mut S, &mut Context) + 'static) -> Self {
        self.handlers().blur = Some(Rc::new(action));
        self
    }
}
