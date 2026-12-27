use logic::format::{duration, rate};
use logic::rate_chart::{Rate, chart_maximum, chart_points, rate_at};
use logic::rate_history::{HISTORY_SECONDS, RateSample};
use ui::{Align, Canvas, Context, Cursor, Drag, Justify, KeyCode, Point, Rect, Role, Tint, column, drawing, icon, row, text};

use crate::app::{App, now};
use crate::components::{View, icons};

const AXIS_WIDTH: f32 = 72.0;
const STEP: u32 = 5;

pub fn rate_line(canvas: &Canvas, area: Rect, samples: &[RateSample], shown: Rate, time: i64, maximum: u64) {
    let place = |(x, y): (f32, f32)| Point { x: area.x + x * area.width, y: area.bottom() - 1.0 - y * (area.height - 2.0) };
    let points: Vec<_> = chart_points(samples, shown, time, maximum).into_iter().map(place).collect();
    canvas.polyline(&points, 2.0, if shown == Rate::Down { Tint::Down } else { Tint::Up });
}

fn follow(app: &mut App, _: &mut Context, drag: Drag) {
    if drag.area.width > 0.0 && drag.now.x > f32::MIN {
        let share = ((drag.now.x - drag.area.x) / drag.area.width).clamp(0.0, 1.0);
        app.details.seconds_ago = HISTORY_SECONDS - (share * HISTORY_SECONDS as f32).round() as u32;
    }
}

fn stretched(height: f32, draw: impl Fn(&Canvas, Rect) + 'static) -> View {
    let mut drawing = drawing(0.0, height, draw);
    drawing.style.width = None;
    drawing
}

pub fn view(app: &App, series: &str) -> View {
    let time = now();
    let samples = app.history.read(series);
    let maximum = chart_maximum(&samples);
    let ago = app.details.seconds_ago;
    let (down, up) = rate_at(&samples, time - i64::from(ago) * 1000);
    let when = if ago > 0 { format!("{} ezelőtt", duration(ago.into())) } else { "Most".to_owned() };
    let words = format!("{when}, letöltés {}, feltöltés {}", rate(down), rate(up));
    let part = |picture, words: String, tint| row().gap(5.0).tint(tint).child(icon(picture, 15.0)).child(text(words));
    let readout = row()
        .wrap()
        .rigid()
        .gap(20.0)
        .line_gap(4.0)
        .weight(600)
        .tabular()
        .child(text(when).weight(700))
        .child(part(icons::DOWNLOAD, format!("Letöltés {}", rate(down)), Tint::Down))
        .child(part(icons::UPLOAD, format!("Feltöltés {}", rate(up)), Tint::Up));

    let position = 1.0 - ago as f32 / HISTORY_SECONDS as f32;
    let mut plot = stretched(0.0, move |canvas, area| {
        for y in [area.y + 0.5, area.y + area.height / 2.0, area.bottom() - 0.5] {
            canvas.line(Point { x: area.x, y }, Point { x: area.right(), y }, 1.0, Tint::Line);
        }
        rate_line(canvas, area, &samples, Rate::Down, time, maximum);
        rate_line(canvas, area, &samples, Rate::Up, time, maximum);
        let x = area.x + position * area.width;
        canvas.line(Point { x, y: area.y }, Point { x, y: area.bottom() }, 1.0, Tint::Ink);
    });
    plot.style.height = None;
    let plot = plot.grow().role(Role::Image).label("Letöltés és feltöltés az utolsó 5 percben").on_hover(follow);
    let small = |words: String| text(words).size(12.0).muted();
    let scale = column().width(AXIS_WIDTH).child(small(rate(maximum)).grow()).child(small(rate(maximum / 2)).grow());

    let slider = stretched(16.0, move |canvas, area| {
        let middle = area.y + area.height / 2.0;
        canvas.fill(Rect::new(area.x, middle - 2.0, area.width, 4.0), 2.0, Tint::Line);
        canvas.fill(Rect::new(area.x, middle - 2.0, area.width * position, 4.0), 2.0, Tint::Edge);
        canvas.ellipse(Point { x: area.x + 7.0 + position * (area.width - 14.0), y: middle }, 7.0, 7.0, Tint::Edge);
    });
    let slider = slider.role(Role::Slider).label("Időpont").value(words).focusable().cursor(Cursor::Hand).on_drag(follow).on_key(|app, _, key| {
        let ago = &mut app.details.seconds_ago;
        *ago = match key.code {
            KeyCode::Left | KeyCode::Down => (*ago + STEP).min(HISTORY_SECONDS),
            KeyCode::Right | KeyCode::Up => ago.saturating_sub(STEP),
            KeyCode::Home => HISTORY_SECONDS,
            KeyCode::End => 0,
            _ => return false,
        };
        true
    });
    let beside = |content: View| row().rigid().align(Align::Stretch).edges(AXIS_WIDTH, 0.0, 0.0, 0.0).child(content.grow());
    column()
        .grow()
        .edges(18.0, 10.0, 18.0, 8.0)
        .child(readout)
        .child(row().grow().align(Align::Stretch).min_height(40.0).edges(0.0, 8.0, 0.0, 0.0).child(scale).child(plot))
        .child(row().height(5.0))
        .child(beside(slider))
        .child(beside(row().justify(Justify::Between).child(small("5 perce".to_owned())).child(small("most".to_owned()))))
}
