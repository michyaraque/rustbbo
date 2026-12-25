use crate::atlas::TexRect;
use crate::instance::Instance;
use crate::quad::{Blend, Clip, Quad};

const LOOK_AHEAD: usize = 64;
const MOST_AREAS: usize = 8;
const EDGE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Area {
    pub(crate) x0: u32,
    pub(crate) y0: u32,
    pub(crate) x1: u32,
    pub(crate) y1: u32,
}

impl Area {
    pub(crate) fn whole((x1, y1): (u32, u32)) -> Self {
        Self { x0: 0, y0: 0, x1, y1 }
    }

    pub(crate) fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    pub(crate) fn meets(self, other: Self) -> bool {
        !self.is_empty() && !other.is_empty() && self.x0 < other.x1 && other.x0 < self.x1 && self.y0 < other.y1 && other.y0 < self.y1
    }

    fn pixels(self) -> u64 {
        u64::from(self.x1.saturating_sub(self.x0)) * u64::from(self.y1.saturating_sub(self.y0))
    }

    fn joined(self, other: Self) -> Self {
        Self { x0: self.x0.min(other.x0), y0: self.y0.min(other.y0), x1: self.x1.max(other.x1), y1: self.y1.max(other.y1) }
    }

    fn of(q: &Quad, zoom: f32, (width, height): (u32, u32)) -> Self {
        let span = |i: usize| {
            let (origin, a, b) = (q.origin[i], q.axis_x[i], q.axis_y[i]);
            (origin + a.min(0.0) + b.min(0.0), origin + a.max(0.0) + b.max(0.0))
        };
        let ((mut x0, mut x1), (mut y0, mut y1)) = (span(0), span(1));
        if let Clip::Rect { x, y, w, h } = q.clip {
            (x0, y0, x1, y1) = (x0.max(x), y0.max(y), x1.min(x + w), y1.min(y + h));
        }
        let low = |v: f32, size: u32| ((v * zoom - EDGE).floor().max(0.0) as u32).min(size);
        let high = |v: f32, size: u32| ((v * zoom + EDGE).ceil().max(0.0) as u32).min(size);
        Self { x0: low(x0, width), y0: low(y0, height), x1: high(x1, width), y1: high(y1, height) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    pub(crate) area: Area,
    tex: TexRect,
    blend: Blend,
}

impl Placed {
    pub(crate) fn of(q: &Quad, zoom: u32, size: (u32, u32)) -> Self {
        Self { area: Area::of(q, zoom.max(1) as f32, size), tex: q.tex, blend: q.blend }
    }

    fn shows_any(&self, written: &[TexRect]) -> bool {
        written.iter().any(|w| w.overlaps(&self.tex))
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Damage {
    areas: Vec<Area>,
}

impl Damage {
    pub(crate) fn areas(&self) -> &[Area] {
        &self.areas
    }

    pub(crate) fn clear(&mut self) {
        self.areas.clear();
    }

    pub(crate) fn cover(&mut self, size: (u32, u32)) {
        self.areas.clear();
        self.areas.push(Area::whole(size));
    }

    pub(crate) fn limit(&mut self, size: (u32, u32)) {
        if self.areas.iter().map(|area| area.pixels()).sum::<u64>() >= Area::whole(size).pixels() {
            self.cover(size);
        }
    }

    pub(crate) fn add(&mut self, mut area: Area) {
        if area.is_empty() {
            return;
        }
        while let Some(at) = self.areas.iter().position(|a| a.joined(area).pixels() <= a.pixels() + area.pixels()) {
            area = area.joined(self.areas.swap_remove(at));
        }
        self.areas.push(area);
        if self.areas.len() > MOST_AREAS {
            self.join_the_cheapest();
        }
    }

    fn join_the_cheapest(&mut self) {
        let pairs = (0..self.areas.len()).flat_map(|b| (0..b).map(move |a| (a, b)));
        let waste = |&(a, b): &(usize, usize)| {
            let (a, b) = (self.areas[a], self.areas[b]);
            a.joined(b).pixels().saturating_sub(a.pixels() + b.pixels())
        };
        if let Some((a, b)) = pairs.min_by_key(waste) {
            let taken = self.areas.swap_remove(b);
            let joined = self.areas.swap_remove(a).joined(taken);
            self.add(joined);
        }
    }

    pub(crate) fn compare(&mut self, old: Drawn, new: Drawn, written: &[TexRect]) {
        let same = |i: usize, j: usize| old.placed[i].blend == new.placed[j].blend && old.instances[i].is_same(&new.instances[j]);
        let (mut i, mut j) = (0, 0);
        let (ends_i, ends_j) = (old.placed.len(), new.placed.len());
        while i < ends_i && j < ends_j {
            if same(i, j) {
                if new.placed[j].shows_any(written) {
                    self.add(new.placed[j].area);
                }
                (i, j) = (i + 1, j + 1);
                continue;
            }
            let removed = (1..LOOK_AHEAD.min(ends_i - i)).find(|k| same(i + k, j));
            let added = (1..LOOK_AHEAD.min(ends_j - j)).find(|k| same(i, j + k));
            match (removed, added) {
                (Some(removed), added) if added.is_none_or(|added| removed <= added) => {
                    old.placed[i..i + removed].iter().for_each(|p| self.add(p.area));
                    i += removed;
                }
                (_, Some(added)) => {
                    new.placed[j..j + added].iter().for_each(|p| self.add(p.area));
                    j += added;
                }
                _ => {
                    self.add(old.placed[i].area);
                    self.add(new.placed[j].area);
                    (i, j) = (i + 1, j + 1);
                }
            }
        }
        old.placed[i..].iter().chain(&new.placed[j..]).for_each(|p| self.add(p.area));
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Drawn<'a> {
    pub(crate) instances: &'a [Instance],
    pub(crate) placed: &'a [Placed],
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (1000, 1000);

    fn area(x0: u32, y0: u32, x1: u32, y1: u32) -> Area {
        Area { x0, y0, x1, y1 }
    }

    fn sprite(slot: u16, x: f32) -> Quad {
        Quad::sprite(TexRect { page: 0, x: slot * 10, y: 0, w: 10, h: 10 }, x, 100.0, false)
    }

    fn damage(old: &[Quad], new: &[Quad], written: &[TexRect]) -> Vec<Area> {
        let stage = |quads: &[Quad]| -> (Vec<Instance>, Vec<Placed>) {
            quads.iter().map(|q| (Instance::of(q, 2048, 0, 0), Placed::of(q, 1, SIZE))).unzip()
        };
        let ((old_instances, old_placed), (new_instances, new_placed)) = (stage(old), stage(new));
        let mut damage = Damage::default();
        damage.compare(
            Drawn { instances: &old_instances, placed: &old_placed },
            Drawn { instances: &new_instances, placed: &new_placed },
            written,
        );
        damage.areas
    }

    #[test]
    fn only_what_moved_is_drawn_again_even_when_the_order_shifts() {
        let old: Vec<Quad> = (0..20).map(|i| sprite(i, f32::from(i) * 40.0)).collect();
        assert!(damage(&old, &old, &[]).is_empty());
        let mut new = old.clone();
        new.insert(3, sprite(50, 900.0));
        assert_eq!(damage(&old, &new, &[]), [area(899, 99, 911, 111)]);
        assert_eq!(damage(&new, &old, &[]), [area(899, 99, 911, 111)]);
        let mut moved = old.clone();
        let walker = moved.remove(2);
        moved.insert(10, walker.translated(500.0, 0.0));
        let mut areas = damage(&old, &moved, &[]);
        areas.sort_by_key(|a| a.x0);
        assert_eq!(areas, [area(79, 99, 91, 111), area(579, 99, 591, 111)]);
    }

    #[test]
    fn a_changed_order_damages_what_changed_places() {
        let (a, b) = (sprite(0, 10.0), sprite(1, 15.0));
        assert!(!damage(&[a, b], &[b, a], &[]).is_empty());
        assert!(!damage(&[a], &[a.blend(Blend::Multiply)], &[]).is_empty());
    }

    #[test]
    fn new_pixels_behind_the_same_place_of_the_atlas_are_drawn() {
        let quads = [sprite(0, 10.0), sprite(1, 300.0)];
        let written = TexRect { page: 0, x: 12, y: 2, w: 4, h: 4 };
        assert_eq!(damage(&quads, &quads, &[written]), [area(299, 99, 311, 111)]);
        assert!(damage(&quads, &quads, &[TexRect { page: 1, ..written }]).is_empty());
    }

    #[test]
    fn many_areas_are_joined_without_losing_any() {
        let mut damage = Damage::default();
        let areas: Vec<Area> = (0..30).map(|i| area(i * 30, (i * 7 % 5) * 100, i * 30 + 10, (i * 7 % 5) * 100 + 10)).collect();
        areas.iter().for_each(|&a| damage.add(a));
        assert!(damage.areas.len() <= MOST_AREAS);
        for a in areas {
            assert!(damage.areas.iter().any(|d| d.joined(a) == *d), "{a:?}");
        }
    }

    #[test]
    fn areas_that_cost_more_than_the_window_become_the_window() {
        let mut damage = Damage::default();
        damage.add(area(0, 0, 1000, 400));
        damage.limit(SIZE);
        assert_eq!(damage.areas, [area(0, 0, 1000, 400)]);
        damage.areas.extend([area(0, 300, 900, 1000), area(0, 0, 1, 1)]);
        damage.limit(SIZE);
        assert_eq!(damage.areas, [Area::whole(SIZE)]);
    }

    #[test]
    fn a_clip_and_the_edges_of_the_window_limit_the_area() {
        let clipped = sprite(0, 10.0).clip(Clip::Rect { x: 12.0, y: 0.0, w: 3.0, h: 500.0 });
        assert_eq!(Area::of(&clipped, 2.0, SIZE), area(23, 199, 31, 221));
        assert!(Area::of(&sprite(0, -50.0), 1.0, SIZE).is_empty());
        assert_eq!(Area::of(&sprite(0, 995.0), 1.0, SIZE), area(994, 99, 1000, 111));
    }
}
