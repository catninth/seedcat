use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_CUSTOM, D2D1_DASH_STYLE_SOLID, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1CreateFactory, ID2D1Factory, ID2D1PathGeometry, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, DWRITE_LINE_SPACING_METHOD_UNIFORM,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_EMERGENCY_BREAK, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteTextFormat1, IDWriteTextLayout,
};
use windows::Win32::Graphics::Imaging::IWICBitmapSource;
use windows::core::{BOOL, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::fonts::Fonts;
use crate::geometry::{Point, Rect, Size};
use crate::node::{Font, TextAlign};
use crate::path::geometry;
use crate::system_icon::SystemIcon;
use crate::theme::{Color, Theme, Tint};

const UNLIMITED: f32 = 100_000.0;
const KEPT_LAYOUTS: usize = 3000;
const SHADOW_SPREAD: i32 = 24;
const SHADOW_DROP: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FormatKey {
    size: u32,
    weight: u16,
    display: bool,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: Rc<str>,
    format: FormatKey,
    line_height: u32,
    tabular: bool,
    wrap: bool,
    align: TextAlign,
    width: u32,
}

#[derive(Clone)]
pub struct Paragraph {
    pub layout: IDWriteTextLayout,
    pub size: Size,
}

fn wide_index(text: &str, index: usize) -> u32 {
    text[..index].encode_utf16().count() as u32
}

fn byte_index(text: &str, wide: u32) -> usize {
    let mut left = wide as usize;
    let end = text.char_indices().find(|(_, letter)| {
        let found = left == 0;
        left = left.saturating_sub(letter.len_utf16());
        found
    });
    end.map_or(text.len(), |(index, _)| index)
}

impl Paragraph {
    pub fn position(&self, text: &str, index: usize) -> Point {
        let (mut x, mut y) = (0.0, 0.0);
        let _ = unsafe { self.layout.HitTestTextPosition(wide_index(text, index), false, &mut x, &mut y, &mut DWRITE_HIT_TEST_METRICS::default()) };
        Point { x, y }
    }

    pub fn index_at(&self, text: &str, point: Point) -> usize {
        let (mut trailing, mut inside, mut metrics) = (BOOL::default(), BOOL::default(), DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.layout.HitTestPoint(point.x, point.y, &mut trailing, &mut inside, &mut metrics) };
        byte_index(text, metrics.textPosition + if trailing.as_bool() { metrics.length } else { 0 })
    }

    pub fn ranges(&self, text: &str, start: usize, end: usize) -> Vec<Rect> {
        let mut metrics = [DWRITE_HIT_TEST_METRICS::default(); 64];
        let mut count = 0;
        let (first, last) = (wide_index(text, start), wide_index(text, end));
        let _ = unsafe { self.layout.HitTestTextRange(first, last - first, 0.0, 0.0, Some(&mut metrics), &mut count) };
        metrics[..(count as usize).min(64)].iter().map(|part| Rect::new(part.left, part.top, part.width, part.height)).collect()
    }
}

pub struct Graphics {
    pub factory: ID2D1Factory,
    fonts: Fonts,
    round: ID2D1StrokeStyle,
    dashed: ID2D1StrokeStyle,
    formats: RefCell<HashMap<FormatKey, (IDWriteTextFormat1, f32, f32)>>,
    layouts: RefCell<HashMap<LayoutKey, Paragraph>>,
    paths: RefCell<HashMap<(&'static str, bool), ID2D1PathGeometry>>,
    system_icons: RefCell<HashMap<(SystemIcon, bool), Option<IWICBitmapSource>>>,
}

impl Graphics {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let round = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            };
            let dashed = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_FLAT, endCap: D2D1_CAP_STYLE_FLAT, dashCap: D2D1_CAP_STYLE_FLAT, dashStyle: D2D1_DASH_STYLE_CUSTOM, ..round };
            Ok(Self {
                round: factory.CreateStrokeStyle(&round, None)?,
                dashed: factory.CreateStrokeStyle(&dashed, Some(&[3.0, 3.0]))?,
                factory,
                fonts: Fonts::load()?,
                formats: RefCell::default(),
                layouts: RefCell::default(),
                paths: RefCell::default(),
                system_icons: RefCell::default(),
            })
        }
    }

    unsafe fn format(&self, key: FormatKey) -> Result<(IDWriteTextFormat1, f32, f32)> {
        if let Some(format) = self.formats.borrow().get(&key) {
            return Ok(format.clone());
        }
        let face = if key.display { &self.fonts.display } else { &self.fonts.text };
        unsafe {
            let format: IDWriteTextFormat1 = self
                .fonts
                .factory
                .cast::<windows::Win32::Graphics::DirectWrite::IDWriteFactory>()?
                .CreateTextFormat(
                    &face.family,
                    &face.collection,
                    DWRITE_FONT_WEIGHT(key.weight.into()),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    f32::from_bits(key.size),
                    w!("hu-HU"),
                )?
                .cast()?;
            format.SetFontFallback(&face.fallback)?;
            let sample = self.fonts.factory.CreateTextLayout(&[u16::from(b'x')], &format, UNLIMITED, UNLIMITED)?;
            let mut lines = [DWRITE_LINE_METRICS::default()];
            sample.GetLineMetrics(Some(&mut lines), &mut 0)?;
            let entry = (format, lines[0].height, lines[0].baseline);
            self.formats.borrow_mut().insert(key, entry.clone());
            Ok(entry)
        }
    }

    pub fn paragraph(&self, text: &Rc<str>, font: &Font, wrap: bool, align: TextAlign, width: Option<f32>) -> Paragraph {
        let format = FormatKey { size: font.size.to_bits(), weight: font.weight, display: font.display };
        let key = LayoutKey { text: text.clone(), format, line_height: font.line_height.to_bits(), tabular: font.tabular, wrap, align, width: width.unwrap_or(UNLIMITED).to_bits() };
        if let Some(paragraph) = self.layouts.borrow().get(&key) {
            return paragraph.clone();
        }
        let paragraph = unsafe { self.lay_out(&key, font, width) }.expect("DirectWrite lays out text");
        let mut layouts = self.layouts.borrow_mut();
        if layouts.len() >= KEPT_LAYOUTS {
            layouts.clear();
        }
        layouts.insert(key, paragraph.clone());
        paragraph
    }

    unsafe fn lay_out(&self, key: &LayoutKey, font: &Font, width: Option<f32>) -> Result<Paragraph> {
        unsafe {
            let (format, height, baseline) = self.format(key.format)?;
            let text: Vec<u16> = key.text.encode_utf16().collect();
            let layout = self.fonts.factory.CreateTextLayout(&text, &format, width.unwrap_or(UNLIMITED).max(0.0), UNLIMITED)?;
            let everything = DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 };
            let line_height = font.size * font.line_height;
            layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line_height, baseline + (line_height - height) / 2.0)?;
            layout.SetWordWrapping(if key.wrap { DWRITE_WORD_WRAPPING_EMERGENCY_BREAK } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if width.is_some() {
                layout.SetTextAlignment(match key.align {
                    TextAlign::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                    TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                    TextAlign::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
                })?;
            }
            if !key.wrap && width.is_some() {
                let sign = self.fonts.factory.CreateEllipsisTrimmingSign(&format)?;
                layout.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &sign)?;
            }
            if key.tabular {
                let typography = self.fonts.factory.CreateTypography()?;
                typography.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
                layout.SetTypography(&typography, everything)?;
            }
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            Ok(Paragraph { layout, size: Size { width: metrics.widthIncludingTrailingWhitespace, height: metrics.lineCount.max(1) as f32 * line_height } })
        }
    }

    fn path(&self, path: &'static str, filled: bool) -> Result<ID2D1PathGeometry> {
        if let Some(geometry) = self.paths.borrow().get(&(path, filled)) {
            return Ok(geometry.clone());
        }
        let geometry = geometry(&self.factory, path, filled)?;
        self.paths.borrow_mut().insert((path, filled), geometry.clone());
        Ok(geometry)
    }

    fn system_icon(&self, icon: &SystemIcon, large: bool) -> Option<IWICBitmapSource> {
        self.system_icons.borrow_mut().entry((icon.clone(), large)).or_insert_with(|| icon.load(large).ok()).clone()
    }
}

pub struct Canvas<'a> {
    pub graphics: &'a Graphics,
    pub target: ID2D1RenderTarget,
    pub theme: Theme,
    brush: ID2D1SolidColorBrush,
    pixels: f32,
    opacity: Cell<f32>,
}

fn color(color: Color, opacity: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: color.red, g: color.green, b: color.blue, a: color.alpha * opacity }
}

fn vector(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl<'a> Canvas<'a> {
    pub fn new(graphics: &'a Graphics, target: &ID2D1RenderTarget, theme: Theme) -> Result<Self> {
        unsafe {
            let brush = target.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            let (mut across, mut down) = (0.0, 0.0);
            target.GetDpi(&mut across, &mut down);
            Ok(Self { graphics, target: target.clone(), theme, brush, pixels: across / 96.0, opacity: Cell::new(1.0) })
        }
    }

    pub fn set_opacity(&self, opacity: f32) {
        self.opacity.set(opacity);
    }

    fn brush(&self, tint: Tint) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(self.theme.color(tint), self.opacity.get())) };
        &self.brush
    }

    fn snap(&self, value: f32) -> f32 {
        (value * self.pixels).round() / self.pixels
    }

    fn edges(&self, rect: Rect) -> D2D_RECT_F {
        D2D_RECT_F { left: self.snap(rect.x), top: self.snap(rect.y), right: self.snap(rect.right()), bottom: self.snap(rect.bottom()) }
    }

    pub fn clear(&self, tint: Tint) {
        unsafe { self.target.Clear(Some(&color(self.theme.color(tint), 1.0))) };
    }

    pub fn fill(&self, rect: Rect, radius: f32, tint: Tint) {
        let edges = self.edges(rect);
        unsafe {
            if radius > 0.0 {
                self.target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: edges, radiusX: radius, radiusY: radius }, self.brush(tint));
            } else {
                self.target.FillRectangle(&edges, self.brush(tint));
            }
        }
    }

    pub fn fill_corners(&self, rect: Rect, corners: [f32; 4], tint: Tint) {
        let largest = corners.into_iter().fold(0.0, f32::max);
        if corners.iter().all(|corner| *corner == largest) {
            return self.fill(rect, largest, tint);
        }
        let half = Size { width: rect.width / 2.0, height: rect.height / 2.0 };
        let places = [(rect.x, rect.y), (rect.x + half.width, rect.y), (rect.x + half.width, rect.y + half.height), (rect.x, rect.y + half.height)];
        for (corner, (x, y)) in corners.into_iter().zip(places) {
            self.clip(Rect::new(x, y, half.width, half.height));
            self.fill(rect, corner, tint);
            self.unclip();
        }
    }

    pub fn outline(&self, rect: Rect, radius: f32, width: f32, tint: Tint, dashed: bool) {
        let edges = self.edges(rect);
        let half = width / 2.0;
        let edges = D2D_RECT_F { left: edges.left + half, top: edges.top + half, right: edges.right - half, bottom: edges.bottom - half };
        let radius = (radius - half).max(0.0);
        let style = dashed.then_some(&self.graphics.dashed);
        unsafe { self.target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: edges, radiusX: radius, radiusY: radius }, self.brush(tint), width, style) };
    }

    pub fn shadow(&self, rect: Rect, radius: f32) {
        let before = self.opacity.get();
        self.opacity.set(before * 0.06);
        for step in (-SHADOW_SPREAD..=SHADOW_SPREAD).step_by(2) {
            let area = Rect { y: rect.y + SHADOW_DROP, ..rect }.expanded(step as f32);
            self.fill(area, (radius + step as f32).max(radius / 2.0), Tint::Shadow);
        }
        self.opacity.set(before);
    }

    pub fn line(&self, from: Point, to: Point, width: f32, tint: Tint) {
        unsafe { self.target.DrawLine(vector(from.x, from.y), vector(to.x, to.y), self.brush(tint), width, &self.graphics.round) };
    }

    pub fn ellipse(&self, center: Point, across: f32, down: f32, tint: Tint) {
        unsafe { self.target.FillEllipse(&D2D1_ELLIPSE { point: vector(center.x, center.y), radiusX: across, radiusY: down }, self.brush(tint)) };
    }

    pub fn within(&self, origin: Point, scale: f32, turn: f32, center: f32, draw: impl FnOnce(&Self)) {
        unsafe {
            let mut before = Matrix3x2::default();
            self.target.GetTransform(&mut before);
            let turned = Matrix3x2::rotation_around(turn, vector(center, center));
            self.target.SetTransform(&(turned * Matrix3x2::scale(scale, scale) * Matrix3x2::translation(origin.x, origin.y) * before));
            draw(self);
            self.target.SetTransform(&before);
        }
    }

    pub fn fill_path(&self, path: &'static str, tint: Tint) {
        if let Ok(geometry) = self.graphics.path(path, true) {
            unsafe { self.target.FillGeometry(&geometry, self.brush(tint), None) };
        }
    }

    pub fn stroke_path(&self, path: &'static str, width: f32, tint: Tint) {
        if let Ok(geometry) = self.graphics.path(path, false) {
            unsafe { self.target.DrawGeometry(&geometry, self.brush(tint), width, &self.graphics.round) };
        }
    }

    pub fn polyline(&self, points: &[Point], width: f32, tint: Tint) {
        let mut path = String::new();
        for point in points {
            path.push_str(&format!("{}{:.2} {:.2}", if path.is_empty() { 'M' } else { 'L' }, point.x, point.y));
        }
        if let Ok(geometry) = geometry(&self.graphics.factory, &path, false) {
            unsafe { self.target.DrawGeometry(&geometry, self.brush(tint), width, &self.graphics.round) };
        }
    }

    pub fn icon(&self, path: &'static str, rect: Rect, turned: bool, tint: Tint) {
        self.within(Point { x: rect.x, y: rect.y }, rect.width / 24.0, if turned { 90.0 } else { 0.0 }, 12.0, |canvas| canvas.stroke_path(path, 2.0, tint));
    }

    pub fn system_icon(&self, icon: &SystemIcon, rect: Rect) -> bool {
        let Some(source) = self.graphics.system_icon(icon, self.pixels > 1.0) else { return false };
        let Ok(bitmap) = (unsafe { self.target.CreateBitmapFromWicBitmap(&source, None) }) else { return false };
        unsafe { self.target.DrawBitmap(&bitmap, Some(&self.edges(rect)), self.opacity.get(), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        true
    }

    pub fn text(&self, text: &Rc<str>, font: &Font, rect: Rect, wrap: bool, align: TextAlign) {
        let natural = self.graphics.paragraph(text, font, false, TextAlign::Start, None);
        let (paragraph, x) = if wrap {
            (self.graphics.paragraph(text, font, true, align, Some(rect.width)), rect.x)
        } else if natural.size.width > rect.width + 0.5 {
            (self.graphics.paragraph(text, font, false, align, Some(rect.width)), rect.x)
        } else {
            let space = (rect.width - natural.size.width).max(0.0);
            let offset = match align {
                TextAlign::Start => 0.0,
                TextAlign::Center => space / 2.0,
                TextAlign::End => space,
            };
            (natural, rect.x + offset)
        };
        self.paragraph(&paragraph, Point { x, y: rect.y }, font.tint);
    }

    pub fn paragraph(&self, paragraph: &Paragraph, origin: Point, tint: Tint) {
        unsafe { self.target.DrawTextLayout(vector(self.snap(origin.x), self.snap(origin.y)), &paragraph.layout, self.brush(tint), D2D1_DRAW_TEXT_OPTIONS_NONE) };
    }

    pub fn clip(&self, rect: Rect) {
        unsafe { self.target.PushAxisAlignedClip(&self.edges(rect), D2D1_ANTIALIAS_MODE_ALIASED) };
    }

    pub fn unclip(&self) {
        unsafe { self.target.PopAxisAlignedClip() };
    }
}
