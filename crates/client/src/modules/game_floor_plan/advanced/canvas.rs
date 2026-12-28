use render::{Clip, Quad, TexRect};

use super::digits::Digits;
use super::editor::{Editor, Spot};
use crate::modules::game_floor_plan::colors::HeightColors;
use crate::modules::game_floor_plan::plan::{FloorPlan, MAX_SIDE_LENGTH};
use crate::modules::game_floor_plan::sprites::{TILE_BASE, TILE_ENTRY};

const ZOOMS: [i32; 3] = [1, 2, 4];
const HALF_WIDTH: i32 = 8;
const HALF_HEIGHT: i32 = 4;
const LARGE: i32 = 2;
const NO_FLOOR: u32 = 0x1E2A36;
const CHOSEN: u32 = 0xFFFFFF;
const REFUSED: u32 = 0xFF2020;
const CHOSEN_ALPHA: u8 = 150;
const SHADOW_ALPHA: u8 = 225;
const LIFTED_ALPHA: u8 = 70;
const SOLID: u8 = 255;
const BRIGHT: u32 = 140_000;
const DARK_INK: u32 = 0x101820;

pub type Point = (i32, i32);

#[derive(Debug, Clone, Copy)]
pub struct Tiles {
    base: [TexRect; 2],
    entry: [TexRect; 2],
}

impl Tiles {
    pub fn load(mut tex: impl FnMut(&str) -> Option<TexRect>) -> Option<Self> {
        let [small, large, entry, large_entry] = [TILE_BASE[0], TILE_BASE[1], TILE_ENTRY[0], TILE_ENTRY[1]].map(&mut tex);
        Some(Self { base: [small?, large?], entry: [entry?, large_entry?] })
    }
}

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub editor: &'a Editor,
    pub pointer: Option<Spot>,
    pub digits: Option<&'a Digits>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Canvas {
    level: usize,
    shift: Point,
    size: Point,
}

impl Canvas {
    pub fn zoom(&self) -> i32 {
        ZOOMS[self.level]
    }

    pub fn can_zoom(&self, steps: i32) -> bool {
        self.level.checked_add_signed(steps as isize).is_some_and(|level| level < ZOOMS.len())
    }

    pub fn resize(&mut self, size: Point) {
        let by = ((size.0 - self.size.0) / 2, (size.1 - self.size.1) / 2);
        if by != (0, 0) {
            self.pan(by);
            self.size = (self.size.0 + 2 * by.0, self.size.1 + 2 * by.1);
        }
    }

    pub fn show_all(&mut self, plan: &FloorPlan, size: Point) {
        self.size = size;
        let middle = |level: usize| {
            let (mut least, mut most) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
            for (x, y) in (0..plan.height()).flat_map(|y| (0..plan.width()).map(move |x| (x, y))) {
                if plan.height_at(x, y) >= 0 {
                    let (left, top) = place((x, y), ZOOMS[level]);
                    least = (least.0.min(left), least.1.min(top));
                    most = (most.0.max(left + 2 * HALF_WIDTH * ZOOMS[level]), most.1.max(top + 2 * HALF_HEIGHT * ZOOMS[level]));
                }
            }
            (least.0 <= most.0).then_some((least, most))
        };
        let fits = |level: &usize| middle(*level).is_some_and(|(least, most)| most.0 - least.0 <= size.0 && most.1 - least.1 <= size.1);
        self.level = (0..LARGE as usize).rev().find(fits).unwrap_or_default();
        let (least, most) = middle(self.level).unwrap_or_default();
        self.shift = ((size.0 - least.0 - most.0) / 2, (size.1 - least.1 - most.1) / 2);
    }

    pub fn pan(&mut self, by: Point) {
        self.shift = (self.shift.0 + by.0, self.shift.1 + by.1);
    }

    pub fn zoom_at(&mut self, steps: i32, (x, y): Point) {
        let before = self.zoom();
        self.level = self.level.saturating_add_signed(steps as isize).min(ZOOMS.len() - 1);
        let after = self.zoom();
        let scaled = |pointer: i32, shift: i32| pointer - (pointer - shift) * after / before;
        self.shift = (scaled(x, self.shift.0), scaled(y, self.shift.1));
    }

    pub fn zoom_middle(&mut self, steps: i32) {
        self.zoom_at(steps, (self.size.0 / 2, self.size.1 / 2));
    }

    pub fn spot(&self, (x, y): Point) -> Spot {
        let across = f64::from(x - self.shift.0) / f64::from(HALF_WIDTH * self.zoom()) - 1.0;
        let down = f64::from(y - self.shift.1) / f64::from(HALF_HEIGHT * self.zoom());
        (((down + across) / 2.0).floor() as i32, ((down - across) / 2.0).floor() as i32)
    }

    pub fn is_floor(spot: Spot) -> bool {
        (0..MAX_SIDE_LENGTH).contains(&spot.0) && (0..MAX_SIDE_LENGTH).contains(&spot.1)
    }

    fn sprite(&self, images: [TexRect; 2], spot: Spot) -> Option<Quad> {
        let zoom = self.zoom();
        let (x, y) = place(spot, zoom);
        let (x, y) = (x + self.shift.0, y + self.shift.1);
        let (image, times) = if zoom < LARGE { (images[0], 1) } else { (images[1], zoom / LARGE) };
        let (width, height) = (i32::from(image.w) * times, i32::from(image.h) * times);
        let is_seen = x < self.size.0 && y < self.size.1 && x + width > 0 && y + height > 0;
        is_seen.then(|| Quad::sprite(image, x as f32, y as f32, false).scaled(width as f32, height as f32))
    }

    fn number(&self, height: i32, spot: Spot, color: u32, digits: &Digits, clip: Clip, out: &mut Vec<Quad>) {
        let zoom = self.zoom();
        let (x, y) = place(spot, zoom);
        let middle = (x + self.shift.0 + HALF_WIDTH * zoom, y + self.shift.1 + HALF_HEIGHT * zoom);
        let is_seen = middle.0 > -HALF_WIDTH * zoom
            && middle.1 > -HALF_HEIGHT * zoom
            && middle.0 < self.size.0 + HALF_WIDTH * zoom
            && middle.1 < self.size.1 + HALF_HEIGHT * zoom;
        if is_seen {
            digits.write(height, middle, zoom, color, clip, out);
        }
    }

    pub fn paint(&self, scene: &Scene, tiles: &Tiles, colors: &HeightColors, out: &mut Vec<Quad>) {
        let Scene { editor, pointer, digits } = *scene;
        out.clear();
        let clip = Clip::Rect { x: 0.0, y: 0.0, w: self.size.0 as f32, h: self.size.1 as f32 };
        let mut put = |spot: Spot, images: [TexRect; 2], color: u32, alpha: u8| {
            out.extend(self.sprite(images, spot).map(|quad| quad.tint(color, alpha).clip(clip)));
        };
        let (plan, area) = (editor.plan(), editor.area());
        let mut numbers = Vec::new();
        let hovered = pointer.filter(|spot| !editor.is_placing() && !editor.is_drawing() && Self::is_floor(*spot));
        for spot in (0..MAX_SIDE_LENGTH).flat_map(|y| (0..MAX_SIDE_LENGTH).map(move |x| (x, y))) {
            let height = plan.height_at(spot.0, spot.1);
            let alpha = if editor.is_lifted(spot) { LIFTED_ALPHA } else { SOLID };
            if height < 0 {
                put(spot, tiles.base, NO_FLOOR, SOLID);
            } else if plan.is_entry(spot.0, spot.1) {
                put(spot, tiles.entry, CHOSEN, alpha);
            } else {
                put(spot, tiles.base, colors.tile_tint(height, plan.is_reserved(spot.0, spot.1)), alpha);
            }
            let is_in_area = area.is_some_and(|area| area.has(spot));
            let is_chosen = editor.selection().has(spot) || is_in_area;
            if is_in_area && editor.is_deselecting() {
                put(spot, tiles.base, REFUSED, CHOSEN_ALPHA);
            } else if is_chosen {
                put(spot, tiles.base, CHOSEN, CHOSEN_ALPHA);
            }
            if height >= 0 {
                let tint = colors.tile_tint(height, plan.is_reserved(spot.0, spot.1));
                let is_light = is_chosen || hovered == Some(spot) || is_bright(tint) && !plan.is_entry(spot.0, spot.1);
                numbers.push((spot, height, is_light));
            }
        }
        let shadow = pointer.map(|pointer| editor.shadow(pointer)).unwrap_or_default();
        numbers.retain(|(spot, ..)| !shadow.iter().any(|(covered, _)| covered == spot));
        for (spot, height) in shadow {
            if plan.is_reserved(spot.0, spot.1) || !Self::is_floor(spot) {
                put(spot, tiles.base, REFUSED, CHOSEN_ALPHA);
            } else {
                put(spot, tiles.base, colors.tile_tint(height, false), SHADOW_ALPHA);
                numbers.push((spot, height, is_bright(colors.tile_tint(height, false))));
            }
        }
        if let Some(hovered) = hovered {
            put(hovered, tiles.base, CHOSEN, CHOSEN_ALPHA);
        }
        let Some(digits) = digits else { return };
        for (spot, height, is_light) in numbers {
            self.number(height, spot, if is_light { DARK_INK } else { CHOSEN }, digits, clip, out);
        }
    }
}

fn is_bright(color: u32) -> bool {
    let [_, red, green, blue] = color.to_be_bytes().map(u32::from);
    299 * red + 587 * green + 114 * blue > BRIGHT
}

fn place((x, y): Spot, zoom: i32) -> Point {
    (HALF_WIDTH * zoom * (x - y), HALF_HEIGHT * zoom * (x + y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Point = (600, 400);

    fn plan(text: &str) -> FloorPlan {
        let mut plan = FloorPlan::default();
        plan.load(text);
        plan
    }

    fn middle(canvas: &Canvas, spot: Spot) -> Point {
        let (x, y) = place(spot, canvas.zoom());
        (x + canvas.shift.0 + HALF_WIDTH * canvas.zoom(), y + canvas.shift.1 + HALF_HEIGHT * canvas.zoom())
    }

    #[test]
    fn the_middle_of_a_tile_is_that_tile_at_any_zoom() {
        let mut canvas = Canvas::default();
        canvas.show_all(&plan("xxx\rx00\r"), SIZE);
        for steps in [0, 1, -1, -1] {
            canvas.zoom_middle(steps);
            for spot in [(0, 0), (1, 1), (5, 2), (0, 63), (63, 0), (63, 63)] {
                let (x, y) = middle(&canvas, spot);
                assert_eq!(canvas.spot((x, y)), spot, "{canvas:?}");
                assert_eq!(canvas.spot((x - HALF_WIDTH * canvas.zoom() + 1, y)), spot);
                assert_eq!(canvas.spot((x, y - HALF_HEIGHT * canvas.zoom() - 1)), (spot.0 - 1, spot.1 - 1));
            }
        }
    }

    #[test]
    fn a_room_is_in_the_middle_and_as_large_as_it_fits() {
        let mut canvas = Canvas::default();
        canvas.show_all(&plan("xxx\rx00\rx00\r"), SIZE);
        assert_eq!((canvas.zoom(), canvas.spot((300, 201))), (2, (2, 2)));
        let row = format!("x{}\r", "0".repeat(50));
        canvas.show_all(&plan(&row.repeat(50)), SIZE);
        assert_eq!(canvas.zoom(), 1);
        canvas.show_all(&plan("xx\rxx\r"), SIZE);
        assert_eq!(canvas.zoom(), 1);
    }

    #[test]
    fn the_wheel_keeps_the_tile_under_the_pointer() {
        let mut canvas = Canvas::default();
        canvas.show_all(&plan("xxx\rx00\rx00\r"), SIZE);
        let at = middle(&canvas, (7, 3));
        canvas.zoom_at(1, at);
        assert_eq!((canvas.zoom(), canvas.spot(at)), (4, (7, 3)));
        canvas.zoom_at(-5, at);
        assert_eq!((canvas.zoom(), canvas.spot(at), canvas.can_zoom(-1), canvas.can_zoom(1)), (1, (7, 3), false, true));
        canvas.pan((16, 0));
        assert_eq!(canvas.spot((at.0 + 16, at.1)), (7, 3));
    }
}
