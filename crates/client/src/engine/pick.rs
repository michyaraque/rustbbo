use render::TexRect;

const OPAQUE: u8 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Furni(i32),
    WallItem(i32),
    Unit(i32),
}

#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub target: Target,
    pub x: f32,
    pub y: f32,
    pub tex: TexRect,
    pub mirrored: bool,
    pub tag: room::furni::SpriteTag,
}

pub struct HitMasks {
    page_size: u32,
    pages: Vec<Option<Vec<u64>>>,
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
        let bits = self.pages[page].get_or_insert_with(|| vec![0; words]);
        let size = self.page_size as usize;
        for y in 0..rect.h as usize {
            for x in 0..rect.w as usize {
                let alpha = premultiplied[(y * rect.w as usize + x) * 4 + 3];
                let i = (rect.y as usize + y) * size + rect.x as usize + x;
                if alpha >= OPAQUE {
                    bits[i / 64] |= 1 << (i % 64);
                } else {
                    bits[i / 64] &= !(1 << (i % 64));
                }
            }
        }
    }

    pub fn opaque(&self, page: u16, x: u32, y: u32) -> bool {
        let Some(Some(bits)) = self.pages.get(page as usize) else { return false };
        let i = y as usize * self.page_size as usize + x as usize;
        bits.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    pub fn resident_bytes(&self) -> usize {
        self.pages.iter().flatten().count() * self.words() * 8
    }

    pub fn test(&self, hit: &Hit, px: f32, py: f32) -> bool {
        let (lx, ly) = ((px - hit.x).floor(), (py - hit.y).floor());
        if lx < 0.0 || ly < 0.0 || lx >= hit.tex.w as f32 || ly >= hit.tex.h as f32 {
            return false;
        }
        let u = if hit.mirrored { hit.tex.w as u32 - 1 - lx as u32 } else { lx as u32 };
        self.opaque(hit.tex.page, hit.tex.x as u32 + u, hit.tex.y as u32 + ly as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_tests_mirrored_pixels() {
        let mut masks = HitMasks::new(16);
        let rect = TexRect { page: 0, x: 2, y: 3, w: 2, h: 1 };
        masks.mark(rect, &[0, 0, 0, 255, 0, 0, 0, 0]);
        let hit = Hit { target: Target::Furni(1), x: 10.0, y: 10.0, tex: rect, mirrored: false, tag: room::furni::SpriteTag::Plain };
        assert!(masks.test(&hit, 10.5, 10.5));
        assert!(!masks.test(&hit, 11.5, 10.5));
        let flipped = Hit { mirrored: true, ..hit };
        assert!(!masks.test(&flipped, 10.5, 10.5));
        assert!(masks.test(&flipped, 11.5, 10.5));
        assert!(!masks.test(&hit, 9.5, 10.5));
        assert_eq!(masks.resident_bytes(), 32);
    }
}
