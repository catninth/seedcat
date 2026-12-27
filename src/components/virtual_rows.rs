use ui::{Scroll, column};

use crate::components::View;

const OVERSCAN: usize = 6;

pub struct VirtualRows {
    pub first: usize,
    pub last: usize,
    count: usize,
    height: f32,
}

impl VirtualRows {
    pub fn new(scroll: Scroll, count: usize, height: f32) -> Self {
        let start = (scroll.y / height) as usize;
        let shown = (scroll.viewport.height / height).ceil() as usize + 1;
        let last = (start + shown + OVERSCAN).min(count);
        Self { first: start.min(count.saturating_sub(shown)).saturating_sub(OVERSCAN), last, count, height }
    }

    pub fn fill(&self, list: View, build: impl Fn(usize) -> View) -> View {
        let gap = |rows: usize| column().height(rows as f32 * self.height);
        list.child(gap(self.first).key("before")).children((self.first..self.last).map(build)).child(gap(self.count - self.last).key("after"))
    }
}

#[cfg(test)]
mod tests {
    use ui::Size;

    use super::*;

    fn range(y: f32, count: usize) -> (usize, usize) {
        let rows = VirtualRows::new(Scroll { y, viewport: Size { width: 100.0, height: 100.0 }, ..Scroll::default() }, count, 10.0);
        (rows.first, rows.last)
    }

    #[test]
    fn only_the_rows_near_the_visible_part_are_built() {
        assert_eq!(range(0.0, 1000), (0, 17));
        assert_eq!(range(5000.0, 1000), (494, 517));
        assert_eq!(range(9900.0, 1000), (983, 1000));
    }

    #[test]
    fn a_shorter_list_is_shown_from_its_end() {
        assert_eq!(range(5000.0, 3), (0, 3));
        assert_eq!(range(5000.0, 0), (0, 0));
    }
}
