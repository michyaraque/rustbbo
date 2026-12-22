use ui::skin::Rect;

use super::config::GRID_SLOTS;

const GRID_X: i32 = 170;
const LIST_X: i32 = 86;
const LIST_Y: i32 = 4;
const FIRST_SLOT_X: i32 = -1;
const CENTER_Y: i32 = 1;
const INITIAL_LIST_HEIGHT: i32 = 767;
const INITIAL_LIST_WIDTH: i32 = 925;
const INITIAL_CENTER_HEIGHT: i32 = 681;
const INITIAL_TOP_SLOT_HEIGHT: i32 = 75;
const MINIMUM_HEIGHT: i32 = 360;
const TOP_LIST_MIN_SPACING: i32 = 10;
const COLUMN_MIN_SPACING: i32 = 10;
const COLUMN_MAX_SPACING: i32 = 50;
const CENTER_MIN_SPACING: i32 = 10;
const CENTER_MAX_SPACING: i32 = 60;
const EMPTY_SLOT_WIDTHS: [i32; GRID_SLOTS] = [800, 500, 250, 500, 250];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GridInput {
    pub slots: [Option<Size>; GRID_SLOTS],
    pub separators: [i32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GridPlacement {
    pub root: Rect,
    pub list: Rect,
    pub center_container: Rect,
    pub center: Rect,
    pub left: Rect,
    pub right_container: Rect,
    pub right: Rect,
    pub slot_roots: [Rect; 2],
    pub separators: [Rect; 2],
    pub slots: [Rect; GRID_SLOTS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridLayout {
    left: i32,
    right: i32,
    ignore_bottom_right: bool,
    layout: (i32, i32),
    content: Option<i32>,
    gap: i32,
    width_excess: i32,
    list_width: i32,
}

impl GridLayout {
    pub fn new(left: i32, right: i32, ignore_bottom_right: bool, layout: (i32, i32)) -> Self {
        Self { left, right, ignore_bottom_right, layout, content: None, gap: 0, width_excess: 0, list_width: INITIAL_LIST_WIDTH }
    }

    fn initial_content(&self, input: &GridInput) -> i32 {
        let raw = |i: usize| input.slots[i].map_or(1, |s| s.h);
        let top = input.slots[0].map_or(INITIAL_TOP_SLOT_HEIGHT, |s| s.h);
        let left = raw(1) + COLUMN_MAX_SPACING + input.separators[0] + raw(3);
        let right = raw(2) + COLUMN_MAX_SPACING + input.separators[1] + raw(4);
        top + TOP_LIST_MIN_SPACING + CENTER_Y + INITIAL_CENTER_HEIGHT.max(left).max(right)
    }

    pub fn resize_to(&mut self, screen: (i32, i32), input: &GridInput) -> GridPlacement {
        let height = (INITIAL_LIST_HEIGHT - (self.layout.1 - screen.1)).clamp(MINIMUM_HEIGHT, INITIAL_LIST_HEIGHT);
        self.list_width = (INITIAL_LIST_WIDTH - (self.layout.0 - screen.0)).min(INITIAL_LIST_WIDTH);
        self.width_excess = INITIAL_LIST_WIDTH - self.list_width;
        let content = self.content.unwrap_or_else(|| self.initial_content(input));
        self.gap = content - height;
        self.apply(input)
    }

    fn column_spacing(&self) -> i32 {
        let range = COLUMN_MAX_SPACING - COLUMN_MIN_SPACING;
        let excess = self.gap + COLUMN_MIN_SPACING + TOP_LIST_MIN_SPACING;
        if excess <= 0 {
            COLUMN_MAX_SPACING
        } else if excess < range {
            COLUMN_MAX_SPACING - excess
        } else {
            COLUMN_MIN_SPACING
        }
    }

    fn center_spacing(&self) -> i32 {
        if self.width_excess > CENTER_MAX_SPACING - CENTER_MIN_SPACING {
            CENTER_MIN_SPACING
        } else {
            CENTER_MAX_SPACING.min(CENTER_MAX_SPACING - self.width_excess)
        }
    }

    fn heights(&self, input: &GridInput) -> [i32; GRID_SLOTS] {
        let occupied = |i: usize| input.slots[i].is_some();
        let mut h: [i32; GRID_SLOTS] = std::array::from_fn(|i| input.slots[i].map_or(if i == 0 { 0 } else { 1 }, |s| s.h));
        if (occupied(1) || occupied(2)) && !self.ignore_bottom_right {
            let m = h[1].max(h[2]);
            (h[1], h[2]) = (m, m);
        }
        if occupied(3) || occupied(4) {
            let m = h[3].max(h[4]);
            (h[3], h[4]) = (m, m);
        }
        h
    }

    fn widths(&self, input: &GridInput) -> [i32; GRID_SLOTS] {
        std::array::from_fn(|i| match input.slots[i] {
            None => EMPTY_SLOT_WIDTHS[i],
            Some(s) if i == 0 => s.w,
            Some(_) if i % 2 == 1 => self.left,
            Some(_) => self.right,
        })
    }

    pub fn apply(&mut self, input: &GridInput) -> GridPlacement {
        let (h, w) = (self.heights(input), self.widths(input));
        let spacing = self.column_spacing();
        let [sep_left, sep_right] = input.separators;
        let roots = [sep_left + h[3], sep_right + h[4]];
        let left_height = h[1] + spacing + roots[0];
        let right_height = h[2] + spacing + roots[1];
        let center_height = left_height.max(right_height);
        let center_spacing = self.center_spacing();
        let center_width = self.left + center_spacing + self.right;
        let content = h[0] + TOP_LIST_MIN_SPACING + center_height;
        self.content = Some(content);
        let list = Rect::new(LIST_X, LIST_Y, self.list_width, content - self.gap);
        GridPlacement {
            root: Rect::new(GRID_X, 0, LIST_X + list.w, LIST_Y + list.h),
            list,
            center_container: Rect::new(0, h[0] + TOP_LIST_MIN_SPACING, center_width, center_height),
            center: Rect::new(0, CENTER_Y, center_width, center_height),
            left: Rect::new(0, 0, self.left, left_height),
            right_container: Rect::new(self.left + center_spacing, 0, self.right, right_height),
            right: Rect::new(0, 0, self.right, right_height),
            slot_roots: [Rect::new(0, h[1] + spacing, self.left, roots[0]), Rect::new(0, h[2] + spacing, self.right, roots[1])],
            separators: [Rect::new(0, 0, self.left, sep_left), Rect::new(0, 0, self.right, sep_right)],
            slots: [
                Rect::new(FIRST_SLOT_X, 0, w[0], h[0]),
                Rect::new(0, 0, w[1], h[1]),
                Rect::new(0, 0, w[2], h[2]),
                Rect::new(0, sep_left, w[3], h[3]),
                Rect::new(0, sep_right, w[4], h[4]),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: (i32, i32) = (1172, 822);

    fn input(slots: [Option<(i32, i32)>; GRID_SLOTS]) -> GridInput {
        GridInput { slots: slots.map(|s| s.map(|(w, h)| Size { w, h })), separators: [0, 0] }
    }

    #[test]
    fn first_activation_on_a_tall_screen_keeps_thirty_pixels_between_rows() {
        let mut grid = GridLayout::new(500, 250, false, LAYOUT);
        let slots = input([None, Some((480, 250)), Some((250, 180)), Some((480, 200)), Some((250, 90))]);
        let p = grid.resize_to((1920, 1080), &slots);
        assert_eq!(p.slots[1].h, 250);
        assert_eq!(p.slots[2].h, 250);
        assert_eq!(p.slot_roots[0].y, 280);
        assert_eq!(p.slots[3].h, 200);
        assert_eq!(p.right_container.x, 560);
        assert_eq!(p.center_container.y, 10);
        assert_eq!(p.slots[0], Rect::new(-1, 0, 800, 0));
        assert_eq!((p.slots[1].w, p.slots[2].w), (500, 250));
    }

    #[test]
    fn later_activations_use_the_compact_content_and_open_the_rows() {
        let mut grid = GridLayout::new(500, 250, false, LAYOUT);
        let slots = input([None, Some((480, 250)), None, Some((480, 200)), None]);
        grid.resize_to((1920, 1080), &slots);
        let p = grid.resize_to((1920, 1080), &slots);
        assert_eq!(p.slot_roots[0].y, 300);
        assert_eq!(p.slots[2].h, 250);
    }

    #[test]
    fn short_screens_tighten_the_rows_and_narrow_screens_the_columns() {
        let mut grid = GridLayout::new(500, 250, false, LAYOUT);
        let slots = input([Some((602, 75)), Some((480, 250)), None, None, None]);
        let p = grid.resize_to((1024, 700), &slots);
        assert_eq!(p.slot_roots[0].y, 250 + 10);
        assert_eq!(p.right_container.x, 510);
        assert_eq!(p.list.w, 777);
        assert_eq!(p.slots[0], Rect::new(-1, 0, 602, 75));
        assert_eq!(p.center_container.y, 85);
    }

    #[test]
    fn ignoring_the_bottom_right_slot_keeps_top_heights_apart() {
        let mut grid = GridLayout::new(500, 250, true, LAYOUT);
        let p = grid.resize_to((1920, 1080), &input([None, Some((480, 250)), Some((250, 100)), None, None]));
        assert_eq!((p.slots[1].h, p.slots[2].h), (250, 100));
    }
}
