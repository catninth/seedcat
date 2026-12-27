use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_F, D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, ID2D1SimplifiedGeometrySink,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, ID2D1Factory, ID2D1GeometrySink,
    ID2D1PathGeometry,
};
use windows::core::{Interface, Result};
use windows_numerics::Vector2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Command(char),
    Number(f32),
}

fn tokens(path: &str) -> Vec<Token> {
    let bytes = path.as_bytes();
    let mut tokens = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let start = position;
        position += 1;
        match bytes[start] {
            letter if letter.is_ascii_alphabetic() => tokens.push(Token::Command(letter.into())),
            first @ (b'-' | b'.' | b'0'..=b'9') => {
                let mut fraction = first == b'.';
                while let Some(byte) = bytes.get(position)
                    && (byte.is_ascii_digit() || *byte == b'.' && !fraction)
                {
                    fraction |= *byte == b'.';
                    position += 1;
                }
                tokens.push(Token::Number(path[start..position].parse().unwrap_or_default()));
            }
            _ => {}
        }
    }
    tokens
}

struct Pen {
    sink: ID2D1GeometrySink,
    now: Vector2,
    start: Vector2,
    open: bool,
}

impl Pen {
    unsafe fn finish(&mut self, closed: bool) {
        if std::mem::take(&mut self.open) {
            unsafe { self.sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN }) };
        }
    }

    unsafe fn draw(&mut self, command: char, values: &[f32], filled: bool) {
        let base = if command.is_ascii_lowercase() { self.now } else { Vector2::default() };
        let point = |index: usize| Vector2 { X: base.X + values[index], Y: base.Y + values[index + 1] };
        unsafe {
            match command.to_ascii_uppercase() {
                'M' => {
                    self.finish(false);
                    self.now = point(0);
                    self.start = self.now;
                    self.sink.BeginFigure(self.now, if filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                    self.open = true;
                    return;
                }
                'L' => self.now = point(0),
                'H' => self.now.X = base.X + values[0],
                'V' => self.now.Y = base.Y + values[0],
                'C' => {
                    self.now = point(4);
                    return self.sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: point(0), point2: point(2), point3: self.now });
                }
                'Q' => {
                    self.now = point(2);
                    return self.sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: point(0), point2: self.now });
                }
                _ => {
                    self.now = point(5);
                    return self.sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: self.now,
                        size: D2D_SIZE_F { width: values[0], height: values[1] },
                        rotationAngle: values[2],
                        sweepDirection: if values[4] == 0.0 { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_CLOCKWISE },
                        arcSize: if values[3] == 0.0 { D2D1_ARC_SIZE_SMALL } else { D2D1_ARC_SIZE_LARGE },
                    });
                }
            }
            self.sink.AddLine(self.now);
        }
    }
}

fn value_count(command: char) -> usize {
    match command.to_ascii_uppercase() {
        'H' | 'V' => 1,
        'Q' => 4,
        'C' => 6,
        'A' => 7,
        _ => 2,
    }
}

pub fn geometry(factory: &ID2D1Factory, path: &str, filled: bool) -> Result<ID2D1PathGeometry> {
    unsafe {
        let geometry = factory.CreatePathGeometry()?;
        let mut pen = Pen { sink: geometry.Open()?, now: Vector2::default(), start: Vector2::default(), open: false };
        let mut command = 'M';
        let mut values = Vec::new();
        for token in tokens(path) {
            match token {
                Token::Command('Z' | 'z') => {
                    pen.finish(true);
                    pen.now = pen.start;
                }
                Token::Command(letter) => command = letter,
                Token::Number(value) => {
                    values.push(value);
                    if values.len() == value_count(command) {
                        pen.draw(command, &values, filled);
                        values.clear();
                        command = match command {
                            'M' => 'L',
                            'm' => 'l',
                            other => other,
                        };
                    }
                }
            }
        }
        pen.finish(false);
        pen.sink.cast::<ID2D1SimplifiedGeometrySink>()?.Close()?;
        Ok(geometry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_may_touch_each_other() {
        let expected = [Token::Command('a'), Token::Number(0.6), Token::Number(0.6), Token::Number(-1.0), Token::Number(-0.5), Token::Command('z')];
        assert_eq!(tokens("a.6.6-1-.5z"), expected);
    }
}
