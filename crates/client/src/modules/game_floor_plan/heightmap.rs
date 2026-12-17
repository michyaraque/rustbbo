use super::colors::LEVELS;
use super::line;
use super::plan::{FloorPlan, Growth};
use super::tools::DrawMode;

const NOWHERE: (i32, i32) = (-1000, -1000);
const TILE_PAD_X: i32 = 18;
const TILE_PAD_Y: i32 = 27;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Down { shift: bool },
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileImage {
    Entry,
    Height { level: i32, occupied: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewTile {
    pub x: i32,
    pub y: i32,
    pub image: TileImage,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    pub width: i32,
    pub height: i32,
    pub tiles: Vec<ViewTile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outcome {
    pub changed: bool,
    pub limit_reached: bool,
}

#[derive(Debug, Clone)]
pub struct HeightMapEditor {
    pub mode: DrawMode,
    drawing: bool,
    drawing_height: i32,
    zoom: i32,
    last: (i32, i32),
    selection_start: (i32, i32),
    rect_select: bool,
    line: Vec<(i32, i32)>,
}

impl Default for HeightMapEditor {
    fn default() -> Self {
        Self {
            mode: DrawMode::default(),
            drawing: false,
            drawing_height: 0,
            zoom: 1,
            last: NOWHERE,
            selection_start: NOWHERE,
            rect_select: false,
            line: Vec::new(),
        }
    }
}

impl HeightMapEditor {
    pub fn set_drawing_height(&mut self, height: i32) {
        self.drawing_height = height.clamp(0, LEVELS);
    }

    pub fn zoom(&self) -> i32 {
        self.zoom
    }

    pub fn toggle_zoom(&mut self) {
        self.zoom = if self.zoom == 1 { 2 } else { 1 };
    }

    pub fn is_drawing(&self) -> bool {
        self.drawing
    }

    pub fn reset_stroke(&mut self) {
        self.last = NOWHERE;
    }

    pub fn to_screen(&self, x: i32, y: i32) -> (i32, i32) {
        (self.zoom * 8 * (x - y), self.zoom * 4 * (x + y))
    }

    pub fn to_tile(&self, plan: &FloorPlan, px: f64, py: f64) -> (i32, i32) {
        let zoom = self.zoom as f64;
        let r = px / 16.0 / zoom;
        let a = py / 8.0 / zoom;
        let half = plan.height() as f64 / 2.0;
        ((a + (r - half)).trunc() as i32, (a - (r - half)).trunc() as i32)
    }

    fn apply(&self, plan: &mut FloorPlan, (x, y): (i32, i32), outcome: &mut Outcome) {
        if let Err(Growth::LimitReached) = self.mode.apply(plan, x, y, self.drawing_height) {
            outcome.limit_reached = true;
        }
    }

    pub fn pointer(&mut self, plan: &mut FloorPlan, event: Pointer, tile: (i32, i32)) -> Outcome {
        let mut outcome = Outcome::default();
        if event == Pointer::Move && !self.drawing {
            return outcome;
        }
        match event {
            Pointer::Up => {
                self.drawing = false;
                if self.rect_select {
                    self.rect_select = false;
                    plan.submit_temporary();
                }
            }
            Pointer::Down { shift } => {
                self.drawing = true;
                self.last = NOWHERE;
                if shift {
                    self.rect_select = true;
                    self.selection_start = tile;
                    plan.begin_temporary();
                }
                self.apply(plan, tile, &mut outcome);
                outcome.changed = true;
                self.last = tile;
            }
            Pointer::Move if self.rect_select => {
                if self.select_rect(plan, tile, &mut outcome) {
                    self.last = tile;
                }
            }
            Pointer::Move => {
                if self.last != tile {
                    self.apply(plan, tile, &mut outcome);
                }
                if self.interpolate(plan, tile, &mut outcome) {
                    outcome.changed = true;
                }
                self.last = tile;
            }
        }
        if outcome.limit_reached {
            self.drawing = false;
        }
        outcome
    }

    fn select_rect(&mut self, plan: &mut FloorPlan, tile: (i32, i32), outcome: &mut Outcome) -> bool {
        let start = self.selection_start;
        let (left, mut right) = (start.0.min(tile.0), start.0.max(tile.0));
        let (top, mut bottom) = (start.1.min(tile.1), start.1.max(tile.1));
        let mut columns = plan.expand_columns(right);
        let mut rows = plan.expand_rows(bottom);
        if !columns && !rows {
            return false;
        }
        while bottom >= top && !rows {
            bottom -= 1;
            rows = plan.expand_rows(bottom);
        }
        while right >= left && !columns {
            right -= 1;
            columns = plan.expand_columns(right);
        }
        if !columns || !rows {
            return false;
        }
        plan.restore_temporary();
        plan.expand_rows(bottom);
        plan.expand_columns(right);
        for x in left..=right {
            for y in top..=bottom {
                self.apply(plan, (x, y), outcome);
            }
        }
        outcome.changed = true;
        true
    }

    fn interpolate(&mut self, plan: &mut FloorPlan, tile: (i32, i32), outcome: &mut Outcome) -> bool {
        if self.last == NOWHERE {
            self.last = tile;
        }
        let last = self.last;
        let mut points = std::mem::take(&mut self.line);
        line::points(last, tile, &mut points);
        for &p in &points {
            if p != last && p != tile {
                self.apply(plan, p, outcome);
            }
        }
        self.line = points;
        tile != last
    }

    pub fn view(&self, plan: &FloorPlan, out: &mut View) {
        out.tiles.clear();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for y in 0..plan.height().max(0) {
            for x in 0..plan.width().max(0) {
                let (sx, sy) = self.to_screen(x, y);
                (min_x, min_y, max_x, max_y) = (min_x.min(sx), min_y.min(sy), max_x.max(sx), max_y.max(sy));
                let image = if plan.is_entry(x, y) {
                    TileImage::Entry
                } else {
                    let level = plan.height_at(x, y).min(LEVELS - 1);
                    if level < 0 {
                        continue;
                    }
                    TileImage::Height { level, occupied: plan.is_reserved(x, y) }
                };
                out.tiles.push(ViewTile { x: sx, y: sy, image });
            }
        }
        if min_x > max_x {
            (out.width, out.height) = (0, 0);
            return;
        }
        for t in &mut out.tiles {
            (t.x, t.y) = (t.x - min_x, t.y - min_y);
        }
        (out.width, out.height) = (max_x - min_x + TILE_PAD_X, max_y - min_y + TILE_PAD_Y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(text: &str) -> FloorPlan {
        let mut p = FloorPlan::default();
        p.load(text);
        p.occupied(&[]);
        p
    }

    #[test]
    fn screen_and_tile_spaces_invert_each_other() {
        let p = plan("xxxx\rx000\rx000\rx000\r");
        let mut editor = HeightMapEditor::default();
        let mut view = View::default();
        editor.view(&p, &mut view);
        assert_eq!((view.width, view.height), (48 + 18, 24 + 27));
        let origin = (8 * 3, 0);
        for (x, y) in [(1, 1), (3, 2), (2, 3)] {
            let (sx, sy) = editor.to_screen(x, y);
            let (px, py) = ((sx + origin.0 + 9) as f64, (sy + origin.1 + 4) as f64);
            assert_eq!(editor.to_tile(&p, px, py), (x, y));
        }
        editor.toggle_zoom();
        assert_eq!(editor.to_screen(2, 1), (16, 24));
    }

    #[test]
    fn strokes_fill_the_tiles_between_pointer_samples() {
        let mut p = plan("xxxxx\rx0000\r");
        let mut editor = HeightMapEditor { mode: DrawMode::AddTile, ..HeightMapEditor::default() };
        editor.set_drawing_height(3);
        editor.pointer(&mut p, Pointer::Down { shift: false }, (1, 3));
        editor.pointer(&mut p, Pointer::Move, (4, 3));
        assert_eq!(p.data(), "xxxxx\rx0000\rxxxxx\rx3333\r");
        editor.pointer(&mut p, Pointer::Up, (4, 3));
        editor.pointer(&mut p, Pointer::Move, (1, 1));
        assert_eq!(p.height_at(1, 1), 0);
    }

    #[test]
    fn shift_drags_fill_a_rectangle_that_follows_the_pointer() {
        let mut p = plan("xxxx\rx000\rx000\r");
        let mut editor = HeightMapEditor { mode: DrawMode::IncreaseHeight, ..HeightMapEditor::default() };
        editor.pointer(&mut p, Pointer::Down { shift: true }, (1, 1));
        editor.pointer(&mut p, Pointer::Move, (3, 2));
        assert_eq!(p.data(), "xxxx\rx111\rx111\r");
        editor.pointer(&mut p, Pointer::Move, (2, 1));
        assert_eq!(p.data(), "xxxx\rx110\rx000\r");
        editor.pointer(&mut p, Pointer::Up, (2, 1));
        editor.pointer(&mut p, Pointer::Down { shift: false }, (3, 2));
        assert_eq!(p.data(), "xxxx\rx110\rx001\r");
    }

    #[test]
    fn the_view_marks_entry_and_occupied_tiles() {
        let mut p = plan("xx\rx3\r");
        p.occupied(&[(1, 1)]);
        let editor = HeightMapEditor::default();
        let mut view = View::default();
        editor.view(&p, &mut view);
        assert_eq!(view.tiles, vec![ViewTile { x: 8, y: 8, image: TileImage::Height { level: 3, occupied: true } }]);
        p.set_entry(0, 1);
        editor.view(&p, &mut view);
        assert_eq!(view.tiles[0], ViewTile { x: 0, y: 4, image: TileImage::Entry });
    }
}
