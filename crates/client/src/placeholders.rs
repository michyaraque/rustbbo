use std::hash::{Hash, Hasher};
use std::ops::Range;

use ahash::AHasher;
use render::atlas::TexRect;
use render::{DrawList, Quad};
use ui::placeholder::Placeholders;
use ui::skin::Rect;

#[derive(Debug, Default)]
pub struct Holes {
    pub enabled: bool,
    pending: Vec<(usize, u64)>,
    shown: Vec<(Range<usize>, u64)>,
}

const BAR_GAP: i32 = 6;
const MIN_BAR: i32 = 4;
const SINGLE_SHARE: f32 = 0.7;
const LAST_SHARE: f32 = 0.6;

fn rect_key(rect: Rect, row: i32) -> u64 {
    let mut h = AHasher::default();
    (rect.x, rect.y, rect.w, rect.h, row).hash(&mut h);
    h.finish()
}

pub fn key(name: &str) -> u64 {
    let mut h = AHasher::default();
    name.hash(&mut h);
    h.finish()
}

impl Holes {
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn dig(&mut self, out: &mut DrawList, white: TexRect, dest: Rect, key: u64) {
        if !self.enabled || dest.w <= 0 || dest.h <= 0 {
            return;
        }
        let mut quad = Quad::sprite(white, dest.x as f32, dest.y as f32, false).scaled(dest.w as f32, dest.h as f32);
        quad.color = [0, 0, 0, 0];
        self.pending.push((out.quads.len(), key));
        out.push(quad);
    }

    pub fn shown(&mut self, quads: Range<usize>, key: u64) {
        if self.enabled && !quads.is_empty() {
            self.shown.push((quads, key));
        }
    }

    pub fn lines(&mut self, out: &mut DrawList, white: TexRect, rect: Rect, line: i32) {
        if line <= 0 {
            let key = rect_key(rect, 0);
            self.dig(out, white, rect, key);
            return;
        }
        let rows = (rect.h / line).max(1);
        let bar = (line - BAR_GAP).clamp(MIN_BAR, line);
        for row in 0..rows {
            let share = match (rows, row == rows - 1) {
                (1, _) => SINGLE_SHARE,
                (_, true) => LAST_SHARE,
                _ => 1.0,
            };
            let w = ((rect.w as f32 * share).round() as i32).max(MIN_BAR);
            let y = rect.y + row * line + (line.min(rect.h) - bar) / 2;
            self.dig(out, white, Rect::new(rect.x, y, w, bar), rect_key(rect, row));
        }
    }

    pub fn reveal(&mut self, out: &mut DrawList, placeholders: &mut Placeholders, now: f64) -> bool {
        let mut fading = false;
        for (quads, key) in self.shown.drain(..) {
            let Some(level) = placeholders.arrived(key, now) else { continue };
            fading = true;
            for quad in out.quads.get_mut(quads).into_iter().flatten() {
                quad.color[3] = (f32::from(quad.color[3]) * level).round() as u8;
            }
        }
        for (index, key) in self.pending.drain(..) {
            if let Some(pulse) = placeholders.due(key, now)
                && let Some(quad) = out.quads.get_mut(index)
            {
                let [_, r, g, b] = pulse.color.to_be_bytes();
                quad.color = [r, g, b, pulse.alpha];
            }
        }
        fading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(rect: Rect, line: i32) -> Vec<[f32; 4]> {
        let mut out = DrawList::default();
        let mut holes = Holes { enabled: true, ..Holes::default() };
        holes.lines(&mut out, TexRect::default(), rect, line);
        out.quads.iter().map(|q| [q.origin[0], q.origin[1], q.axis_x[0], q.axis_y[1]]).collect()
    }

    #[test]
    fn text_skeleton_draws_one_bar_per_line_with_a_short_last_one() {
        assert_eq!(bars(Rect::new(10, 20, 100, 15), 15), [[10.0, 23.0, 70.0, 9.0]]);
        assert_eq!(bars(Rect::new(0, 0, 100, 45), 15), [[0.0, 3.0, 100.0, 9.0], [0.0, 18.0, 100.0, 9.0], [0.0, 33.0, 60.0, 9.0]]);
        assert_eq!(bars(Rect::new(5, 5, 40, 30), 0), [[5.0, 5.0, 40.0, 30.0]]);
    }

    #[test]
    fn nothing_is_dug_when_disabled() {
        let mut out = DrawList::default();
        let mut holes = Holes::default();
        holes.lines(&mut out, TexRect::default(), Rect::new(0, 0, 50, 15), 15);
        assert!(out.quads.is_empty() && holes.is_empty());
    }
}
