use ui::{Point, Tint, drawing};

use crate::components::View;

const HEAD: &str = "M12 6 L25 16 Q32 14.5 39 16 L52 6 Q55.5 4.5 56 9 L58 36 Q58 59 32 59 Q6 59 6 36 L8 9 Q8.5 4.5 12 6Z";
const PEEKING_HEAD: &str = "M12 4 L25 14 Q32 12.5 39 14 L52 4 Q55.5 2.5 56 7 L58 34 L58 40 L6 40 L6 34 L8 7 Q8.5 2.5 12 4Z";
const PEEKING_PAWS: &str = "M16 34h2a6 6 0 0 1 0 12h-2a6 6 0 0 1 0-12zM46 34h2a6 6 0 0 1 0 12h-2a6 6 0 0 1 0-12z";
const SLEEPING_BODY: &str = "M52 112 Q46 58 104 54 Q176 50 194 86 Q204 112 176 114 Z";
const SLEEPING_TAIL: &str = "M180 104 Q232 112 224 78 Q221 66 211 71";
const SLEEPING_HEAD: &str = "M34 52 L47 63 Q58 60 69 63 L82 52 Q86 50 87 55 L89 84 Q89 112 58 112 Q27 112 27 84 L29 55 Q30 50 34 52Z";

pub fn cat_head(size: f32, eyes: Tint, outlined: bool) -> View {
    drawing(size, size, move |canvas, area| {
        canvas.within(Point { x: area.x, y: area.y }, size / 64.0, 0.0, 0.0, |canvas| {
            canvas.fill_path(HEAD, Tint::Cat);
            if outlined {
                canvas.stroke_path(HEAD, 2.5, Tint::Edge);
            }
            canvas.ellipse(Point { x: 21.0, y: 34.0 }, 7.0, 7.5, eyes);
            canvas.ellipse(Point { x: 43.0, y: 34.0 }, 7.0, 7.5, eyes);
        });
    })
}

pub fn peeking_cat(awake: bool) -> View {
    drawing(64.0, 47.0, move |canvas, area| {
        canvas.within(Point { x: area.x, y: area.y }, 1.0, 0.0, 0.0, |canvas| {
            canvas.fill_path(PEEKING_HEAD, Tint::Cat);
            if awake {
                canvas.ellipse(Point { x: 21.0, y: 28.0 }, 6.0, 6.5, Tint::Accent);
                canvas.ellipse(Point { x: 43.0, y: 28.0 }, 6.0, 6.5, Tint::Accent);
                canvas.stroke_path("M21 24.5v8M43 24.5v8", 3.0, Tint::OnAccent);
            } else {
                canvas.stroke_path("M15 28q6 5 12 0M37 28q6 5 12 0", 2.5, Tint::Accent);
            }
            canvas.fill_path(PEEKING_PAWS, Tint::Cat);
        });
    })
}

pub fn sleeping_cat() -> View {
    drawing(250.0, 128.0, |canvas, area| {
        canvas.within(Point { x: area.x, y: area.y }, 1.0, 0.0, 0.0, |canvas| {
            canvas.ellipse(Point { x: 125.0, y: 116.0 }, 112.0, 9.0, Tint::Line);
            canvas.fill_path(SLEEPING_BODY, Tint::Cat);
            canvas.stroke_path(SLEEPING_TAIL, 13.0, Tint::Cat);
            canvas.fill_path(SLEEPING_HEAD, Tint::Cat);
            canvas.stroke_path(SLEEPING_HEAD, 3.0, Tint::Surface);
            canvas.stroke_path("M38 85q7 6 14 0M64 85q7 6 14 0", 3.0, Tint::Accent);
            canvas.stroke_path("M55 95l3 3 3-3", 2.5, Tint::Accent);
        });
    })
}
