use render::TexRect;

const OPAQUE: u8 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Furni(i32),
    WallItem(i32),
    Unit(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Substance {
    #[default]
    Solid,
    Glow,
}

#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub target: Target,
    pub x: f32,
    pub y: f32,
    pub size: [f32; 2],
    pub tex: TexRect,
    pub mirrored: bool,
    pub tag: room::furni::SpriteTag,
    pub substance: Substance,
}

impl Hit {
    pub fn surrounds(&self, px: f32, py: f32) -> bool {
        (self.x..self.x + self.size[0]).contains(&px) && (self.y..self.y + self.size[1]).contains(&py)
    }
}

#[derive(Clone, Copy, Default)]
struct Marked {
    solid: u64,
    bright: u64,
}

pub struct HitMasks {
    page_size: u32,
    pages: Vec<Option<Vec<Marked>>>,
}

impl Marked {
    fn replace(&mut self, touched: u64, found: Self) {
        self.solid = self.solid & !touched | found.solid;
        self.bright = self.bright & !touched | found.bright;
    }

    fn of(self, substance: Substance) -> u64 {
        match substance {
            Substance::Solid => self.solid,
            Substance::Glow => self.bright,
        }
    }
}

impl HitMasks {
    pub fn new(page_size: u32) -> Self {
        Self { page_size, pages: Vec::new() }
    }

    fn words(&self) -> usize {
        (self.page_size as usize * self.page_size as usize).div_ceil(64)
    }

    pub fn mark(&mut self, rect: TexRect, premultiplied: &[u8]) {
        let page = rect.page as usize;
        if self.pages.len() <= page {
            self.pages.resize(page + 1, None);
        }
        let words = self.words();
        let bits = self.pages[page].get_or_insert_with(|| vec![Marked::default(); words]);
        let size = self.page_size as usize;
        if rect.w == 0 {
            return;
        }
        for (y, row) in premultiplied.chunks_exact(rect.w as usize * 4).take(rect.h as usize).enumerate() {
            let start = (rect.y as usize + y) * size + rect.x as usize;
            let (mut word, mut touched, mut found) = (start / 64, 0u64, Marked::default());
            for (i, pixel) in (start..).zip(row.as_chunks::<4>().0) {
                if i / 64 != word {
                    bits[word].replace(touched, found);
                    (word, touched, found) = (i / 64, 0, Marked::default());
                }
                touched |= 1 << (i % 64);
                let is_solid = pixel[3] >= OPAQUE;
                let is_bright = is_solid && pixel[..3].iter().any(|&channel| channel >= OPAQUE);
                found.solid |= u64::from(is_solid) << (i % 64);
                found.bright |= u64::from(is_bright) << (i % 64);
            }
            bits[word].replace(touched, found);
        }
    }

    pub fn catches(&self, substance: Substance, page: u16, x: u32, y: u32) -> bool {
        let Some(Some(bits)) = self.pages.get(page as usize) else { return false };
        let i = y as usize * self.page_size as usize + x as usize;
        bits.get(i / 64).is_some_and(|marked| marked.of(substance) & (1 << (i % 64)) != 0)
    }

    pub fn resident_bytes(&self) -> usize {
        self.pages.iter().flatten().count() * self.words() * size_of::<Marked>()
    }

    pub fn near(&self, hit: &Hit, px: f32, py: f32, radius: i32) -> bool {
        let reach = |v: f32, start: f32, size: u16| {
            let at = (v - start).floor() as i32;
            (at - radius).max(0)..=(at + radius).min(i32::from(size) - 1)
        };
        let xs = reach(px, hit.x, hit.tex.w);
        self.test(hit, px, py)
            || reach(py, hit.y, hit.tex.h)
                .any(|y| xs.clone().any(|x| self.test(hit, hit.x + x as f32, hit.y + y as f32)))
    }

    pub fn test(&self, hit: &Hit, px: f32, py: f32) -> bool {
        let texel = |at: f32, size: f32, texels: u16| (at * f32::from(texels) / size.max(1.0)).floor();
        let (lx, ly) = (texel(px - hit.x, hit.size[0], hit.tex.w), texel(py - hit.y, hit.size[1], hit.tex.h));
        if lx < 0.0 || ly < 0.0 || lx >= hit.tex.w as f32 || ly >= hit.tex.h as f32 {
            return false;
        }
        let u = if hit.mirrored { hit.tex.w as u32 - 1 - lx as u32 } else { lx as u32 };
        self.catches(hit.substance, hit.tex.page, hit.tex.x as u32 + u, hit.tex.y as u32 + ly as u32)
    }
}

#[derive(Debug, Default)]
pub struct Hits {
    clickable: Vec<(f64, Hit)>,
    only_dragged: Vec<(f64, Hit)>,
}

fn nearest<'a>(entries: impl Iterator<Item = &'a (f64, Hit)>, wanted: impl Fn(&Hit) -> bool) -> Option<&'a Hit> {
    let mut nearest: Option<&(f64, Hit)> = None;
    for entry in entries {
        if nearest.is_none_or(|(sort, _)| entry.0.total_cmp(sort).is_lt()) && wanted(&entry.1) {
            nearest = Some(entry);
        }
    }
    nearest.map(|(_, hit)| hit)
}

impl Hits {
    pub fn clear(&mut self) {
        self.clickable.clear();
        self.only_dragged.clear();
    }

    pub fn push(&mut self, sort: f64, hit: Hit) {
        self.clickable.push((sort, hit));
    }

    pub fn push_only_dragged(&mut self, sort: f64, hit: Hit) {
        self.only_dragged.push((sort, hit));
    }

    pub fn first(&self, wanted: impl Fn(&Hit) -> bool) -> Option<&Hit> {
        nearest(self.clickable.iter(), wanted)
    }

    pub fn first_to_drag(&self, wanted: impl Fn(&Hit) -> bool) -> Option<&Hit> {
        nearest(self.clickable.iter().chain(&self.only_dragged), wanted)
    }

    pub fn from_nearest(&self, wanted: impl Fn(&Hit) -> bool) -> Vec<&Hit> {
        let mut found: Vec<&(f64, Hit)> = self.clickable.iter().filter(|(_, hit)| wanted(hit)).collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, hit)| hit).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_are_found_from_the_nearest_and_ties_keep_their_push_order() {
        let mut hits = Hits::default();
        for (sort, id) in [(3.0, 1), (1.0, 2), (1.0, 3), (2.0, 4)] {
            let tex = TexRect::default();
            let hit = Hit { target: Target::Furni(id), x: 0.0, y: 0.0, size: [0.0; 2], tex, mirrored: false, tag: room::furni::SpriteTag::Plain, substance: Substance::Solid };
            hits.push(sort, hit);
        }
        let ids = |found: Vec<&Hit>| found.into_iter().map(|hit| hit.target).collect::<Vec<_>>();
        assert_eq!(ids(hits.from_nearest(|_| true)), [2, 3, 4, 1].map(Target::Furni));
        assert_eq!(hits.first(|_| true).map(|hit| hit.target), Some(Target::Furni(2)));
        assert_eq!(hits.first(|hit| hit.target != Target::Furni(2)).map(|hit| hit.target), Some(Target::Furni(3)));
        assert!(hits.first(|_| false).is_none());
        hits.push_only_dragged(0.5, Hit { target: Target::Unit(9), ..*hits.first(|_| true).unwrap() });
        assert_eq!(hits.first(|_| true).map(|hit| hit.target), Some(Target::Furni(2)));
        assert_eq!(hits.first_to_drag(|_| true).map(|hit| hit.target), Some(Target::Unit(9)));
        hits.clear();
        assert!(hits.first_to_drag(|_| true).is_none());
    }

    #[test]
    fn wide_images_are_marked_across_words_without_touching_their_neighbours() {
        let mut masks = HitMasks::new(256);
        let pixels = |w: u32, opaque: &dyn Fn(u32) -> bool| (0..w).flat_map(|x| [0, 0, 0, if opaque(x) { 255 } else { 0 }]).collect::<Vec<u8>>();
        let row = |x: u32, w: u32| TexRect { page: 0, x: x as _, y: 1, w: w as _, h: 1 };
        masks.mark(row(0, 256), &pixels(256, &|_| true));
        masks.mark(row(60, 140), &pixels(140, &|x| x % 3 == 0));
        for x in 0..256 {
            let expected = !(60..200).contains(&x) || (x - 60) % 3 == 0;
            assert_eq!(masks.catches(Substance::Solid, 0, x, 1), expected, "{x}");
        }
        assert!(!masks.catches(Substance::Solid, 0, 0, 0) && !masks.catches(Substance::Solid, 0, 0, 2));
    }

    #[test]
    fn a_pixel_within_the_radius_counts_as_near() {
        let mut masks = HitMasks::new(16);
        let rect = TexRect { page: 0, x: 2, y: 3, w: 3, h: 1 };
        masks.mark(rect, &[0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]);
        let hit = Hit { target: Target::Furni(1), x: 10.0, y: 10.0, size: [f32::from(rect.w), f32::from(rect.h)], tex: rect, mirrored: false, tag: room::furni::SpriteTag::Plain, substance: Substance::Solid };
        assert!(masks.near(&hit, 10.5, 10.5, 0) && !masks.near(&hit, 12.5, 10.5, 1));
        assert!(masks.near(&hit, 12.5, 10.5, 2) && masks.near(&hit, 7.5, 12.5, 3));
        assert!(!masks.near(&hit, 7.5, 12.5, 1));
    }

    #[test]
    fn a_glow_is_only_there_where_it_gives_half_of_its_light() {
        let mut masks = HitMasks::new(16);
        let rect = TexRect { page: 0, x: 2, y: 3, w: 4, h: 1 };
        masks.mark(rect, &[0, 0, 0, 255, 127, 90, 0, 255, 0, 128, 0, 255, 90, 90, 90, 100]);
        let caught = |substance| [2, 3, 4, 5].map(|x| masks.catches(substance, 0, x, 3));
        assert_eq!(caught(Substance::Solid), [true, true, true, false]);
        assert_eq!(caught(Substance::Glow), [false, false, true, false]);
        masks.mark(rect, &[0, 0, 0, 255].repeat(4));
        assert!(!masks.catches(Substance::Glow, 0, 4, 3), "another picture took its place");
    }

    #[test]
    fn marks_and_tests_mirrored_pixels() {
        let mut masks = HitMasks::new(16);
        let rect = TexRect { page: 0, x: 2, y: 3, w: 2, h: 1 };
        masks.mark(rect, &[0, 0, 0, 255, 0, 0, 0, 0]);
        let hit = Hit { target: Target::Furni(1), x: 10.0, y: 10.0, size: [f32::from(rect.w), f32::from(rect.h)], tex: rect, mirrored: false, tag: room::furni::SpriteTag::Plain, substance: Substance::Solid };
        assert!(masks.test(&hit, 10.5, 10.5));
        assert!(!masks.test(&hit, 11.5, 10.5));
        let flipped = Hit { mirrored: true, ..hit };
        assert!(!masks.test(&flipped, 10.5, 10.5));
        assert!(masks.test(&flipped, 11.5, 10.5));
        assert!(!masks.test(&hit, 9.5, 10.5));
        assert_eq!(masks.resident_bytes(), 64);
    }
}
