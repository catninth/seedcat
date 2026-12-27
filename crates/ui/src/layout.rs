use std::collections::HashMap;
use std::rc::Rc;

use crate::geometry::{Edges, Point, Rect, Size};
use crate::node::{Access, Align, Axis, Basis, Behaviour, Content, Font, Handlers, Id, Justify, Lines, Node, Paint, Place, Style, TextAlign};
use crate::painter::Graphics;

const WINDOW_MARGIN: f32 = 8.0;
const DISABLED_OPACITY: f32 = 0.42;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    pub x: f32,
    pub y: f32,
    pub viewport: Size,
    pub content: Size,
}

impl Scroll {
    pub fn limited(self) -> Self {
        Self { x: self.x.clamp(0.0, (self.content.width - self.viewport.width).max(0.0)), y: self.y.clamp(0.0, (self.content.height - self.viewport.height).max(0.0)), ..self }
    }
}

pub struct Item<S> {
    pub id: Id,
    pub parent: Option<usize>,
    pub end: usize,
    pub rect: Rect,
    pub inner: Rect,
    pub clip: Rect,
    pub font: Font,
    pub paint: Paint,
    pub content: Content,
    pub access: Access,
    pub behaviour: Behaviour,
    pub tooltip: Option<Rc<str>>,
    pub handlers: Handlers<S>,
    pub scroll: Option<Rect>,
    pub opacity: f32,
}

fn insets(style: &Style, paint: &Paint) -> Edges {
    let border = paint.border.width;
    let line = |shown: bool| if shown { 1.0 } else { 0.0 };
    let Lines { left, top, right, bottom } = paint.lines;
    Edges {
        left: style.padding.left + border + line(left),
        top: style.padding.top + border + line(top),
        right: style.padding.right + border + line(right),
        bottom: style.padding.bottom + border + line(bottom),
    }
}

#[derive(Clone, Copy)]
struct Share {
    size: f32,
    min: f32,
    max: f32,
    grow: f32,
    shrink: f32,
}

fn distribute(shares: &mut [Share], space: f32) {
    let mut free = space - shares.iter().map(|share| share.size).sum::<f32>();
    for _ in 0..shares.len() {
        let growing = free > 0.0;
        let weight = |share: &Share| if growing { if share.size < share.max { share.grow } else { 0.0 } } else if share.size > share.min { share.shrink } else { 0.0 };
        let total: f32 = shares.iter().map(weight).sum();
        if free.abs() < 0.01 || total <= 0.0 {
            return;
        }
        let part = free / if growing { total.max(1.0) } else { total };
        for share in shares.iter_mut() {
            let next = (share.size + part * weight(share)).clamp(share.min, share.max);
            free -= next - share.size;
            share.size = next;
        }
        if growing && total < 1.0 {
            return;
        }
    }
}

struct Line {
    first: usize,
    sizes: Vec<f32>,
}

struct Measure<'a> {
    graphics: &'a Graphics,
}

impl Measure<'_> {
    fn flow<S>(node: &Node<S>) -> impl Iterator<Item = &Node<S>> {
        node.children.iter().filter(|child| child.style.place == Place::Flow)
    }

    fn natural_width<S>(&self, node: &Node<S>, inherited: Font) -> f32 {
        let style = &node.style;
        if let Some(width) = style.width {
            return width.clamp(style.min.width, style.max.width.max(style.min.width));
        }
        if let Some(width) = node.natural.get() {
            return width;
        }
        let font = node.font.apply(inherited);
        let text = |text: &Rc<str>| self.graphics.paragraph(text, &font, false, TextAlign::Start, None).size.width.ceil();
        let content = match &node.content {
            Content::Text(content) => text(&content.text),
            Content::Field(field) => text(&field.text) + 2.0,
            _ => 0.0,
        };
        let widths = Self::flow(node).map(|child| match child.style.basis {
            Basis::Length(length) => length.max(self.natural_width(child, font).min(length)),
            _ => self.natural_width(child, font),
        });
        let children = match style.axis {
            Axis::Row => widths.sum::<f32>() + style.gap * Self::flow(node).count().saturating_sub(1) as f32,
            Axis::Column => widths.fold(0.0, f32::max),
            Axis::Grid(column) => (column + style.gap) * Self::flow(node).count() as f32 - style.gap,
        };
        let width = (content.max(children) + insets(style, &node.paint).horizontal()).clamp(style.min.width, style.max.width.max(style.min.width));
        node.natural.set(Some(width));
        width
    }

    fn lines<S>(&self, node: &Node<S>, font: Font, inner: f32) -> Vec<Line> {
        let gap = node.style.gap;
        let shares: Vec<_> = Self::flow(node)
            .map(|child| {
                let style = &child.style;
                let size = match style.basis {
                    Basis::Content => self.natural_width(child, font),
                    Basis::Zero => 0.0,
                    Basis::Length(length) => length,
                };
                let shrink = if style.shrink || style.basis != Basis::Content { size.max(1.0) } else { 0.0 };
                Share { size: size.clamp(style.min.width, style.max.width.max(style.min.width)), min: style.min.width, max: style.max.width.max(style.min.width), grow: style.grow, shrink }
            })
            .collect();
        let mut lines = Vec::new();
        let mut first = 0;
        while first < shares.len() {
            let mut used = shares[first].size;
            let mut end = first + 1;
            while end < shares.len() && (!node.style.wrap || used + gap + shares[end].size <= inner + 0.01) {
                used += gap + shares[end].size;
                end += 1;
            }
            let mut line = shares[first..end].to_vec();
            distribute(&mut line, inner - gap * (end - first - 1) as f32);
            lines.push(Line { first, sizes: line.into_iter().map(|share| share.size).collect() });
            first = end;
        }
        lines
    }

    fn cross_width<S>(&self, child: &Node<S>, align: Align, font: Font, inner: f32) -> f32 {
        let stretched = child.style.width.is_none() && child.style.align_self.unwrap_or(align) == Align::Stretch;
        if stretched { inner.clamp(child.style.min.width, child.style.max.width.max(child.style.min.width)) } else { self.natural_width(child, font).min(inner.max(child.style.min.width)) }
    }

    fn columns<S>(node: &Node<S>, column: f32, inner: f32) -> (usize, f32) {
        let gap = node.style.gap;
        let count = (((inner + gap) / (column.min(inner) + gap)).floor() as usize).clamp(1, Self::flow(node).count().max(1));
        (count, (inner - gap * (count - 1) as f32) / count as f32)
    }

    fn height<S>(&self, node: &Node<S>, inherited: Font, width: f32) -> f32 {
        let style = &node.style;
        if let Some(height) = style.height {
            return height.clamp(style.min.height, style.max.height.max(style.min.height));
        }
        let key = width.to_bits();
        let known = node.heights.get();
        if let Some((_, height)) = known.into_iter().flatten().find(|(known, _)| *known == key) {
            return height;
        }
        let font = node.font.apply(inherited);
        let edges = insets(style, &node.paint);
        let mut inner = (width - edges.horizontal()).max(0.0);
        if style.scroll_x {
            inner = inner.max(self.natural_width(node, inherited) - edges.horizontal());
        }
        let text = |text: &Rc<str>, wrap: bool| if wrap { self.graphics.paragraph(text, &font, true, TextAlign::Start, Some(inner)).size.height } else { font.size * font.line_height };
        let content = match &node.content {
            Content::Text(content) => text(&content.text, content.wrap),
            Content::Field(field) => text(&field.text, field.wrap),
            _ => 0.0,
        };
        let between = |count: usize| style.line_gap * count.saturating_sub(1) as f32;
        let children: Vec<_> = Self::flow(node).collect();
        let flow = match style.axis {
            Axis::Row => {
                let lines = self.lines(node, font, inner);
                let height = |line: &Line| line.sizes.iter().zip(&children[line.first..]).map(|(width, child)| self.height(child, font, *width)).fold(0.0, f32::max);
                lines.iter().map(height).sum::<f32>() + between(lines.len())
            }
            Axis::Column => {
                let height = |child: &&Node<S>| match child.style.basis {
                    Basis::Length(length) => length,
                    _ => self.height(child, font, self.cross_width(child, style.align, font, inner)),
                };
                children.iter().map(height).sum::<f32>() + between(children.len())
            }
            Axis::Grid(column) => {
                let (count, width) = Self::columns(node, column, inner);
                let rows = children.chunks(count).map(|row| row.iter().map(|child| self.height(child, font, width)).fold(0.0, f32::max));
                rows.sum::<f32>() + between(children.len().div_ceil(count))
            }
        };
        let height = (content.max(flow) + edges.vertical()).clamp(style.min.height, style.max.height.max(style.min.height));
        node.heights.set([Some((key, height)), known[0]]);
        height
    }
}

pub struct Layout<'a, S> {
    measure: Measure<'a>,
    window: Size,
    scrolls: &'a mut HashMap<Id, Scroll>,
    items: Vec<Item<S>>,
}

struct Outer {
    parent: Option<usize>,
    id: Id,
    clip: Rect,
    font: Font,
    opacity: f32,
}

fn mixed(parent: Id, key: u64) -> Id {
    (parent.rotate_left(5) ^ key).wrapping_mul(0x9e37_79b9_7f4a_7c15) & !(1 << 63) | 1
}

fn aligned(align: Align, space: f32) -> f32 {
    match align {
        Align::Start | Align::Stretch => 0.0,
        Align::Center => space / 2.0,
        Align::End => space,
    }
}

fn justified(justify: Justify, space: f32, count: usize) -> (f32, f32) {
    let space = space.max(0.0);
    match justify {
        Justify::Start => (0.0, 0.0),
        Justify::Center => (space / 2.0, 0.0),
        Justify::End => (space, 0.0),
        Justify::Between => (0.0, if count > 1 { space / (count - 1) as f32 } else { 0.0 }),
    }
}

impl<'a, S> Layout<'a, S> {
    pub fn run(graphics: &'a Graphics, root: Node<S>, window: Size, scrolls: &'a mut HashMap<Id, Scroll>) -> Vec<Item<S>> {
        let area = Rect::new(0.0, 0.0, window.width, window.height);
        let mut layout = Self { measure: Measure { graphics }, window, scrolls, items: Vec::new() };
        layout.place(root, 0, area, &Outer { parent: None, id: 0, clip: area, font: Font::default(), opacity: 1.0 });
        layout.items
    }

    fn flow_rects(&self, node: &Node<S>, font: Font, inner: Rect) -> Vec<Rect> {
        let style = &node.style;
        let children: Vec<_> = Measure::flow(node).collect();
        let measure = &self.measure;
        let mut rects = Vec::with_capacity(children.len());
        match style.axis {
            Axis::Row => {
                let lines = measure.lines(node, font, inner.width);
                let mut y = inner.y;
                let single = lines.len() == 1 && !style.wrap;
                for line in &lines {
                    let heights: Vec<_> = line.sizes.iter().zip(&children[line.first..]).map(|(width, child)| measure.height(child, font, *width)).collect();
                    let tallest = if single { inner.height } else { heights.iter().copied().fold(0.0, f32::max) };
                    let used = line.sizes.iter().sum::<f32>() + style.gap * (line.sizes.len() - 1) as f32;
                    let (start, between) = justified(style.justify, inner.width - used, line.sizes.len());
                    let mut x = inner.x + start;
                    for ((width, height), child) in line.sizes.iter().zip(heights).zip(&children[line.first..]) {
                        let align = child.style.align_self.unwrap_or(style.align);
                        let height = if align == Align::Stretch && child.style.height.is_none() { tallest.clamp(child.style.min.height, child.style.max.height) } else { height };
                        rects.push(Rect::new(x, y + aligned(align, tallest - height), *width, height));
                        x += width + style.gap + between;
                    }
                    y += tallest + style.line_gap;
                }
            }
            Axis::Column => {
                let widths: Vec<_> = children.iter().map(|child| measure.cross_width(child, style.align, font, inner.width)).collect();
                let mut shares: Vec<_> = children
                    .iter()
                    .zip(&widths)
                    .map(|(child, width)| {
                        let size = match child.style.basis {
                            Basis::Content => measure.height(child, font, *width),
                            Basis::Zero => 0.0,
                            Basis::Length(length) => length,
                        };
                        let (min, max) = (child.style.min.height, child.style.max.height.max(child.style.min.height));
                        let shrink = if child.style.shrink || child.style.basis != Basis::Content { size.max(1.0) } else { 0.0 };
                        Share { size: size.clamp(min, max), min, max, grow: child.style.grow, shrink }
                    })
                    .collect();
                let gaps = style.line_gap * children.len().saturating_sub(1) as f32;
                distribute(&mut shares, inner.height - gaps);
                let used = shares.iter().map(|share| share.size).sum::<f32>() + gaps;
                let (start, between) = justified(style.justify, inner.height - used, children.len());
                let mut y = inner.y + start;
                for ((child, width), share) in children.iter().zip(widths).zip(shares) {
                    let align = child.style.align_self.unwrap_or(style.align);
                    rects.push(Rect::new(inner.x + aligned(align, inner.width - width), y, width, share.size));
                    y += share.size + style.line_gap + between;
                }
            }
            Axis::Grid(column) => {
                let (count, width) = Measure::columns(node, column, inner.width);
                let mut y = inner.y;
                for row in children.chunks(count) {
                    let height = row.iter().map(|child| measure.height(child, font, width)).fold(0.0, f32::max);
                    let place = |(index, child): (usize, &&Node<S>)| {
                        let stretched = child.style.align_self.unwrap_or(style.align) == Align::Stretch;
                        Rect::new(inner.x + index as f32 * (width + style.gap), y, width, if stretched { height } else { measure.height(child, font, width) })
                    };
                    rects.extend(row.iter().enumerate().map(place));
                    y += height + style.line_gap;
                }
            }
        }
        rects
    }

    fn placed_rect(&self, child: &Node<S>, font: Font, area: Rect) -> Rect {
        let style = &child.style;
        let measure = &self.measure;
        if let Place::Near(point) = style.place {
            let room = Size { width: self.window.width - 2.0 * WINDOW_MARGIN, height: self.window.height - 2.0 * WINDOW_MARGIN };
            let width = measure.natural_width(child, font).min(room.width);
            let height = measure.height(child, font, width).min(room.height);
            let start = |wanted: f32, size: f32, window: f32| wanted.min(window - size - WINDOW_MARGIN).max(WINDOW_MARGIN);
            return Rect::new(start(point.x, width, self.window.width), start(point.y, height, self.window.height), width, height);
        }
        let Place::Inset { left, top, right, bottom } = style.place else { return area };
        let room = (area.width - left.unwrap_or(0.0) - right.unwrap_or(0.0)).max(0.0);
        let width = if left.is_some() && right.is_some() && style.width.is_none() { room } else { measure.natural_width(child, font).min(room) };
        let height = match (top, bottom) {
            (Some(top), Some(bottom)) if style.height.is_none() => (area.height - top - bottom).max(0.0),
            _ => measure.height(child, font, width),
        };
        let start = |from: f32, space: f32, near: Option<f32>, far: Option<f32>, size: f32| match (near, far) {
            (Some(near), _) => from + near,
            (None, Some(far)) => from + space - far - size,
            (None, None) => from,
        };
        Rect::new(start(area.x, area.width, left, right, width), start(area.y, area.height, top, bottom, height), width, height)
    }

    fn place(&mut self, mut node: Node<S>, index: u64, rect: Rect, outer: &Outer) {
        let id = node.id.unwrap_or_else(|| mixed(outer.id, node.key.map_or(index, |key| key | 1 << 32)));
        let font = node.font.apply(outer.font);
        let edges = insets(&node.style, &node.paint);
        let border = Edges { left: edges.left - node.style.padding.left, top: edges.top - node.style.padding.top, right: edges.right - node.style.padding.right, bottom: edges.bottom - node.style.padding.bottom };
        let area = rect.inset(border);
        let mut inner = rect.inset(edges);
        let scrolls = node.style.scroll_x || node.style.scroll_y;
        let mut clip = outer.clip;
        if scrolls {
            clip = clip.intersection(area);
            if node.style.scroll_x {
                inner.width = inner.width.max(self.measure.natural_width(&node, outer.font) - edges.horizontal());
            }
            if node.style.scroll_y {
                let limits = (node.style.height.take(), std::mem::replace(&mut node.style.max.height, f32::INFINITY));
                node.heights.take();
                let natural = self.measure.height(&node, outer.font, inner.width + edges.horizontal()) - edges.vertical();
                (node.style.height, node.style.max.height) = limits;
                inner.height = inner.height.max(natural);
            }
            let known = self.scrolls.get(&id).copied().unwrap_or_default();
            let content = Size { width: inner.width + node.style.padding.horizontal(), height: inner.height + node.style.padding.vertical() };
            let scroll = Scroll { viewport: area.size(), content, ..known }.limited();
            self.scrolls.insert(id, scroll);
            inner.x -= scroll.x;
            inner.y -= scroll.y;
        }
        let opacity = if node.paint.faded { outer.opacity * DISABLED_OPACITY } else { outer.opacity };
        let mut flow = self.flow_rects(&node, font, inner).into_iter();
        let position = self.items.len();
        let mut viewport = area;
        let mut later = Vec::new();
        let inside = Outer { parent: Some(position), id, clip, font, opacity };
        self.items.push(Item {
            id,
            parent: outer.parent,
            end: 0,
            rect,
            inner: rect.inset(edges),
            clip: outer.clip,
            font,
            paint: node.paint,
            content: node.content,
            access: node.access,
            behaviour: node.behaviour,
            tooltip: node.tooltip,
            handlers: node.handlers.map(|handlers| *handlers).unwrap_or_default(),
            scroll: None,
            opacity,
        });
        for (index, child) in node.children.into_iter().enumerate() {
            if child.style.place != Place::Flow {
                later.push((index, child, None));
                continue;
            }
            let Some(mut rect) = flow.next() else { continue };
            if child.style.sticky {
                rect.y = rect.y.max(area.y);
                viewport.y += rect.height;
                viewport.height -= rect.height;
                later.push((index, child, Some(rect)));
            } else {
                self.place(child, index as u64, rect, &inside);
            }
        }
        for (index, child, rect) in later {
            let rect = rect.unwrap_or_else(|| self.placed_rect(&child, font, area));
            let window = Rect::new(0.0, 0.0, self.window.width, self.window.height);
            let free = matches!(child.style.place, Place::Near(_));
            self.place(child, index as u64, rect, &Outer { clip: if free { window } else { clip }, ..inside });
        }
        let end = self.items.len();
        let item = &mut self.items[position];
        item.end = end;
        item.scroll = scrolls.then_some(viewport);
    }
}

pub fn topmost<S>(items: &[Item<S>], point: Point) -> Option<usize> {
    let solid = |item: &Item<S>| {
        let handlers = &item.handlers;
        item.paint.background.is_some()
            || item.scroll.is_some()
            || item.tooltip.is_some()
            || !matches!(item.content, Content::None)
            || handlers.click.is_some()
            || handlers.press.is_some()
            || handlers.drag.is_some()
            || handlers.hover.is_some()
            || handlers.context.is_some()
    };
    items.iter().rposition(|item| item.rect.contains(point) && item.clip.contains(point) && solid(item))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{column, grid, input, paragraph, row, text};

    fn lay_out(node: Node<()>, width: f32, height: f32) -> Vec<Rect> {
        let graphics = Graphics::new().unwrap();
        Layout::run(&graphics, node, Size { width, height }, &mut HashMap::new()).into_iter().map(|item| item.rect).collect()
    }

    fn block(width: f32, height: f32) -> Node<()> {
        column().width(width).height(height)
    }

    #[test]
    fn growing_children_share_the_space_left_by_the_others() {
        let rects = lay_out(row().gap(10.0).child(block(50.0, 20.0)).child(column().grow()).child(column().grow_by(3.0)), 270.0, 40.0);
        assert_eq!(rects[1], Rect::new(0.0, 10.0, 50.0, 20.0));
        assert_eq!((rects[2].x, rects[2].width), (60.0, 50.0));
        assert_eq!((rects[3].x, rects[3].width), (120.0, 150.0));
    }

    #[test]
    fn a_wrapping_row_starts_a_new_line_when_it_is_full() {
        let rects = lay_out(row().wrap().gap(10.0).children((0..3).map(|_| block(60.0, 20.0))), 150.0, 100.0);
        assert_eq!((rects[2].x, rects[2].y), (70.0, 0.0));
        assert_eq!((rects[3].x, rects[3].y), (0.0, 30.0));
    }

    #[test]
    fn a_grid_uses_as_many_columns_as_fit() {
        let cells = || grid::<()>(100.0).gap(10.0).children((0..3).map(|_| column().height(20.0)));
        let wide = lay_out(cells(), 330.0, 100.0);
        assert_eq!((wide[2].x, wide[2].width), (113.333_336, 103.333_336));
        let narrow = lay_out(cells(), 80.0, 100.0);
        assert_eq!((narrow[2].y, narrow[2].width), (30.0, 80.0));
    }

    #[test]
    fn long_text_shrinks_beside_a_fixed_neighbour_and_wraps_when_asked() {
        let long = "hosszú szöveg ".repeat(20);
        let rects = lay_out(row().child(text(long.clone())).child(block(50.0, 10.0)), 200.0, 40.0);
        assert_eq!((rects[1].width, rects[2].x), (150.0, 150.0));
        let rects = lay_out(column().child(paragraph(long)).child(block(50.0, 10.0)), 200.0, 400.0);
        assert!(rects[1].height > 100.0);
        assert_eq!(rects[2].y, rects[1].height);
    }

    #[test]
    fn a_scrolling_area_takes_the_remaining_height_and_keeps_its_header() {
        let list = column().grow().scroll().id("list").child(column().height(30.0).sticky()).children((0..50).map(|_| column().height(20.0)));
        let graphics = Graphics::new().unwrap();
        let mut scrolls = HashMap::from([(crate::node::id("list"), Scroll { y: 100.0, ..Scroll::default() })]);
        let items = Layout::run(&graphics, column::<()>().child(block(50.0, 40.0)).child(list), Size { width: 200.0, height: 240.0 }, &mut scrolls);
        assert_eq!(items[2].rect, Rect::new(0.0, 40.0, 200.0, 200.0));
        assert_eq!(scrolls[&crate::node::id("list")].content.height, 1030.0);
        assert_eq!(items.last().unwrap().rect, Rect::new(0.0, 40.0, 200.0, 30.0));
    }

    #[test]
    fn a_menu_stays_inside_the_window() {
        let menu = block(100.0, 60.0).near(Point { x: 190.0, y: 190.0 });
        assert_eq!(lay_out(column().child(menu), 200.0, 200.0)[1], Rect::new(92.0, 132.0, 100.0, 60.0));
    }

    #[test]
    fn a_field_is_as_tall_as_its_line_and_padding() {
        let rects = lay_out(column().child(input("minta").padding(9.0, 12.0).border(1.0, crate::theme::Tint::Edge)), 200.0, 200.0);
        assert_eq!((rects[1].width, rects[1].height), (200.0, 20.0 + 13.5 * 1.35));
    }
}
