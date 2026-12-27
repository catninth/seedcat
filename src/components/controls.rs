use logic::file_nodes::Checked;
use ui::{Align, Context, Cursor, Justify, Point, Rect, Role, TextAlign, Tint, Toggle, column, drawing, icon, input, paragraph, row, text};

use crate::app::App;
use crate::components::{View, icons};
use crate::pickers::PathKind;

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Plain,
    Primary,
    Danger,
    Ghost,
}

pub fn button(look: Look, content: impl IntoIterator<Item = View>) -> View {
    let button = row().justify(Justify::Center).gap(8.0).height(36.0).padding(0.0, 15.0).radius(9.0).weight(600).children(content);
    let button = button.role(Role::Button).focusable().cursor(Cursor::Hand);
    match look {
        Look::Plain => button.padding(0.0, 14.0).border(1.0, Tint::Line).background(Tint::Surface).hover(Tint::Sunken),
        Look::Primary => button.background(Tint::Accent).hover(Tint::AccentHover).tint(Tint::OnAccent),
        Look::Danger => button.background(Tint::Error).hover(Tint::ErrorHover).tint(Tint::Surface),
        Look::Ghost => button.hover(Tint::Sunken),
    }
}

pub fn text_button(look: Look, label: &'static str) -> View {
    button(look, [text(label)])
}

pub fn picture_button(look: Look, picture: &'static str, label: &'static str) -> View {
    button(look, [icon(picture, 18.0), text(label)])
}

pub fn tiny(button: View) -> View {
    button.height(30.0).padding(0.0, 10.0)
}

pub fn icon_button(picture: &'static str, size: f32, label: &'static str) -> View {
    button(Look::Ghost, [icon(picture, size)]).padding(0.0, 0.0).width(36.0).label(label)
}

pub fn small_icon_button(picture: &'static str, label: &'static str) -> View {
    icon_button(picture, 16.0, label).height(32.0)
}

pub fn labelled_icon(picture: &'static str, size: f32, label: &'static str) -> View {
    icon(picture, size).role(Role::Image).label(label).tooltip(label)
}

pub fn checkbox(checked: Checked, label: impl Into<String>, action: impl Fn(&mut App, &mut Context) + 'static) -> View {
    let mark = drawing(18.0, 18.0, move |canvas, area| {
        let filled = checked != Checked::No;
        canvas.fill(area, 5.0, if filled { Tint::Accent } else { Tint::Surface });
        canvas.outline(area, 5.0, 1.5, if filled { Tint::Accent } else { Tint::Edge }, false);
        let at = |x: f32, y: f32| Point { x: area.x + x, y: area.y + y };
        match checked {
            Checked::No => {}
            Checked::Partly => canvas.fill(Rect::new(area.x + 4.5, area.y + 8.0, 9.0, 2.0), 0.0, Tint::OnAccent),
            Checked::Yes => canvas.polyline(&[at(5.0, 9.4), at(7.9, 12.2), at(13.0, 5.8)], 2.0, Tint::OnAccent),
        }
    });
    let toggle = match checked {
        Checked::No => Toggle::Off,
        Checked::Partly => Toggle::Mixed,
        Checked::Yes => Toggle::On,
    };
    mark.radius(5.0).role(Role::Checkbox).label(label.into()).toggled(toggle).focusable().cursor(Cursor::Hand).on_click(action)
}

pub fn unfocused(mut control: View) -> View {
    control.behaviour.focusable = false;
    control
}

pub fn switch_row(label: &'static str, hint: &'static str, checked: bool, action: impl Fn(&mut App, &mut Context, bool) + 'static) -> View {
    let switch = drawing(42.0, 24.0, move |canvas, area| {
        canvas.fill(area, 12.0, if checked { Tint::Accent } else { Tint::Edge });
        let center = Point { x: area.x + if checked { 30.0 } else { 12.0 }, y: area.y + 12.0 };
        canvas.ellipse(center, 9.0, 9.0, if checked { Tint::OnAccent } else { Tint::White });
    });
    let switch = switch.radius(12.0).role(Role::Switch).label(label).pressed(checked).focusable().cursor(Cursor::Hand).on_click(move |app, context| action(app, context, !checked));
    let words = column().grow().child(paragraph(label).weight(600));
    if hint.is_empty() {
        return row().gap(16.0).child(words).child(switch);
    }
    row().gap(16.0).child(words.child(paragraph(hint).muted())).child(switch.description(hint))
}

type Action = Box<dyn Fn(&mut App, &mut Context)>;

pub struct Segment {
    label: String,
    chosen: bool,
    disabled: bool,
    choose: Action,
}

impl Segment {
    pub fn new(label: impl Into<String>, chosen: bool, choose: impl Fn(&mut App, &mut Context) + 'static) -> Self {
        Self { label: label.into(), chosen, disabled: false, choose: Box::new(choose) }
    }

    pub fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }
}

pub fn segmented(label: &'static str, compact: bool, segments: impl IntoIterator<Item = Segment>) -> View {
    let segment = |Segment { label, chosen, disabled, choose }: Segment| {
        let segment = row().height(30.0).padding(0.0, if compact { 8.0 } else { 12.0 }).radius(7.0).weight(600).child(text(label));
        let segment = segment.role(Role::Button).pressed(chosen).focusable().cursor(Cursor::Hand).disabled(disabled).on_click(choose);
        segment.when(chosen, |segment| segment.background(Tint::Surface).border(0.5, Tint::Line)).when(compact, |segment| segment.size(12.5))
    };
    let frame = row().gap(2.0).padding(3.0, 3.0).radius(10.0).background(Tint::Sunken).align_self(Align::Start);
    frame.role(Role::Group).label(label).children(segments.into_iter().map(segment))
}

pub fn entry(label: &'static str, value: impl Into<String>, action: impl Fn(&mut App, &mut Context, String) + 'static) -> View {
    let value: String = value.into();
    input(value).height(38.0).padding(0.0, 12.0).border(1.0, Tint::Edge).radius(9.0).background(Tint::Surface).shrink().grow().label(label).on_change(action)
}

pub fn field_label(label: &'static str) -> View {
    paragraph(label).weight(600)
}

pub fn field_error(message: impl Into<String>) -> View {
    paragraph(message.into()).weight(600).tint(Tint::Error).role(Role::Alert)
}

pub fn labelled(label: &'static str, content: View) -> View {
    column().line_gap(6.0).child(field_label(label)).child(content)
}

pub fn framed(table: View) -> View {
    row().align(Align::Stretch).child(table).child(row().cover().border(1.0, Tint::Line).radius(10.0))
}

pub fn text_field(field: View, label: &'static str, error: Option<&str>, beside: Option<View>) -> View {
    let marked = match error {
        Some(error) => field.invalid(true).border(2.0, Tint::Error).padding(0.0, 11.0).description(error.to_owned()),
        None => field,
    };
    let line = row().gap(8.0).child(marked.id(label)).children(beside);
    let name = field_label(label).on_click(move |_: &mut App, context| context.focus(label));
    let whole = column().gap(6.0).child(name).child(line);
    match error {
        Some(error) => whole.child(field_error(error.to_owned())),
        None => whole,
    }
}

pub fn path_field(kind: PathKind, field: View, label: &'static str, error: Option<&str>, change: impl Fn(&mut App, &mut Context, String) + Clone + Send + 'static) -> View {
    let browse = picture_button(Look::Plain, icons::FOLDER, "Tallózás").height(38.0).on_click(move |app, _| {
        let change = change.clone();
        app.pick(kind, move |app, context, path| change(app, context, path.to_string_lossy().into_owned()));
    });
    text_field(field, label, error, Some(browse))
}

pub fn progress(fraction: f64, tint: Tint) -> View {
    let fraction = fraction.clamp(0.0, 1.0) as f32;
    let bar = drawing(0.0, 5.0, move |canvas, area| {
        canvas.fill(area, 2.5, Tint::Line);
        if fraction > 0.0 {
            canvas.clip(Rect { width: area.width * fraction, ..area });
            canvas.fill(area, 2.5, tint);
            canvas.unclip();
        }
    });
    let mut bar = bar.grow();
    bar.style.width = None;
    bar.role(Role::Progress).value(logic::format::percent(fraction.into()))
}

pub fn nav_item(chosen: bool, content: impl IntoIterator<Item = View>) -> View {
    let item = row().gap(10.0).height(32.0).padding(0.0, 10.0).radius(8.0).weight(if chosen { 700 } else { 500 }).children(content);
    let item = item.role(Role::Button).focusable().cursor(Cursor::Hand);
    if chosen { item.background(Tint::Selected) } else { item.hover(Tint::Sunken) }
}

pub fn choice(chosen: bool, content: View) -> View {
    let (edge, fill) = if chosen { (Tint::Accent, Tint::Selected) } else { (Tint::Line, Tint::Surface) };
    content.border(1.5, edge).background(fill).role(Role::Button).pressed(chosen).focusable().cursor(Cursor::Hand)
}

pub fn choice_card(chosen: bool, picture: &'static str, title: &'static str, detail: &'static str) -> View {
    let card = column().line_gap(4.0).padding(16.0, 16.0).radius(12.0).child(icon(picture, 24.0).align_self(Align::Start));
    choice(chosen, card.child(paragraph(title).size(16.0).strong()).child(paragraph(detail)))
}

pub fn callout(picture: &'static str, content: View) -> View {
    row().align(Align::Start).gap(12.0).padding(12.0, 14.0).radius(10.0).background(Tint::Notice).child(icon(picture, 20.0)).child(content.grow())
}

pub fn number_text(content: impl Into<String>) -> View {
    text(content.into()).tabular().text_align(TextAlign::End)
}
