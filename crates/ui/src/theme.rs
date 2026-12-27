#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Background,
    Surface,
    Sunken,
    Line,
    Edge,
    Ink,
    Muted,
    Accent,
    AccentHover,
    OnAccent,
    Selected,
    Link,
    Down,
    Up,
    Error,
    ErrorHover,
    ErrorBackground,
    Notice,
    Cat,
    Scrim,
    Shadow,
    White,
    Swatch(Palette),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Palette {
    #[default]
    Amber,
    Mint,
    Lavender,
    Sky,
}

impl Palette {
    pub const ALL: [Self; 4] = [Self::Amber, Self::Mint, Self::Lavender, Self::Sky];

    pub fn id(self) -> &'static str {
        match self {
            Self::Amber => "default",
            Self::Mint => "mint",
            Self::Lavender => "lavender",
            Self::Sky => "sky",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Amber => "Borostyán",
            Self::Mint => "Macskamenta",
            Self::Lavender => "Levendula",
            Self::Sky => "Égkék",
        }
    }

    pub fn find(id: &str) -> Self {
        Self::ALL.into_iter().find(|palette| palette.id() == id).unwrap_or_default()
    }

    fn accent(self) -> u32 {
        match self {
            Self::Amber => 0xffc02e,
            Self::Mint => 0x5fd6b4,
            Self::Lavender => 0xb9a5ff,
            Self::Sky => 0x8cc4ff,
        }
    }

    fn selected(self, dark: bool) -> u32 {
        match (self, dark) {
            (Self::Amber, false) => 0xfff2cc,
            (Self::Mint, false) => 0xddf6ee,
            (Self::Lavender, false) => 0xece6ff,
            (Self::Sky, false) => 0xdfefff,
            (Self::Amber, true) => 0x352d1d,
            (Self::Mint, true) => 0x20332f,
            (Self::Lavender, true) => 0x2f2b3e,
            (Self::Sky, true) => 0x25313f,
        }
    }

    fn link(self, dark: bool) -> u32 {
        match (self, dark) {
            (Self::Amber, false) => 0x7a5000,
            (Self::Mint, false) => 0x0b6551,
            (Self::Lavender, false) => 0x5a3fc0,
            (Self::Sky, false) => 0x17559b,
            (Self::Amber, true) => 0xffcb55,
            (Self::Mint, true) => 0x7fe3c6,
            (Self::Lavender, true) => 0xcdbfff,
            (Self::Sky, true) => 0xa9d3ff,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Theme {
    pub dark: bool,
    pub palette: Palette,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl Color {
    fn new(rgb: u32, alpha: f32) -> Self {
        let part = |shift: u32| (rgb >> shift & 0xff) as f32 / 255.0;
        Self { red: part(16), green: part(8), blue: part(0), alpha }
    }

    fn darker(self, factor: f32) -> Self {
        Self { red: self.red * factor, green: self.green * factor, blue: self.blue * factor, ..self }
    }
}

impl Theme {
    pub fn color(self, tint: Tint) -> Color {
        let pick = |light: u32, dark: u32| Color::new(if self.dark { dark } else { light }, 1.0);
        match tint {
            Tint::Background => pick(0xf3f5f8, 0x09090b),
            Tint::Surface => pick(0xffffff, 0x18181b),
            Tint::Sunken => pick(0xebeef3, 0x27272a),
            Tint::Line => pick(0xdfe3ea, 0x34343a),
            Tint::Edge => pick(0x868d9c, 0x7c7c86),
            Tint::Ink => pick(0x17181f, 0xfafafa),
            Tint::Muted => pick(0x565c6b, 0xa1a1aa),
            Tint::Accent => Color::new(self.palette.accent(), 1.0),
            Tint::AccentHover => Color::new(self.palette.accent(), 1.0).darker(0.94),
            Tint::OnAccent => pick(0x17181f, 0x17181f),
            Tint::Selected | Tint::Notice => Color::new(self.palette.selected(self.dark), 1.0),
            Tint::Link => Color::new(self.palette.link(self.dark), 1.0),
            Tint::Down => pick(0x1b5fd0, 0x83b0ff),
            Tint::Up => pick(0x0b7560, 0x5ed3b5),
            Tint::Error => pick(0xbc2430, 0xff8f97),
            Tint::ErrorHover => pick(0xbc2430, 0xff8f97).darker(0.92),
            Tint::ErrorBackground => pick(0xfdebec, 0x3f2226),
            Tint::Cat => pick(0x17181f, 0x2c2c31),
            Tint::Scrim if self.dark => Color::new(0, 0.66),
            Tint::Scrim => Color::new(0x17181f, 0.46),
            Tint::Shadow if self.dark => Color::new(0, 0.6),
            Tint::Shadow => Color::new(0x17181f, 0.22),
            Tint::White => Color::new(0xffffff, 1.0),
            Tint::Swatch(palette) => Color::new(palette.accent(), 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_palette_falls_back_to_the_first() {
        assert_eq!(Palette::find("mint"), Palette::Mint);
        assert_eq!(Palette::find("ismeretlen"), Palette::Amber);
    }

    fn luminance(color: Color) -> f32 {
        let part = |value: f32| if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) };
        0.2126 * part(color.red) + 0.7152 * part(color.green) + 0.0722 * part(color.blue)
    }

    #[test]
    fn every_text_colour_is_readable_on_its_backgrounds() {
        for dark in [false, true] {
            for palette in Palette::ALL {
                let theme = Theme { dark, palette };
                for text in [Tint::Ink, Tint::Muted, Tint::Link, Tint::Down, Tint::Up, Tint::Error] {
                    for background in [Tint::Surface, Tint::Background, Tint::Selected] {
                        let (one, other) = (luminance(theme.color(text)), luminance(theme.color(background)));
                        let contrast = (one.max(other) + 0.05) / (one.min(other) + 0.05);
                        assert!(contrast >= 4.5, "{text:?} on {background:?} {theme:?}: {contrast}");
                    }
                }
            }
        }
    }
}
