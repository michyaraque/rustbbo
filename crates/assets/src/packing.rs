use ahash::AHashMap;

use crate::image::Rgba;
use crate::library::Library;

const HALF_SIZE: &str = "32";
const SIZE_FROM_THE_END: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Rect {
    x: u16,
    y: u16,
    w: u16,
    h: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packing {
    pub width: u32,
    pub height: u32,
    moves: Vec<(Rect, (u16, u16))>,
}

impl Packing {
    fn plan(mut rects: Vec<Rect>, max: u32) -> Option<Self> {
        rects.sort_unstable_by_key(|r| (std::cmp::Reverse(r.h), std::cmp::Reverse(r.w), r.y, r.x));
        rects.dedup();
        let (mut x, mut y, mut row, mut width) = (0u32, 0u32, 0u32, 0u32);
        let mut moves = Vec::with_capacity(rects.len());
        for r in rects {
            let (w, h) = (r.w as u32, r.h as u32);
            if w > max {
                return None;
            }
            if x + w > max {
                (x, y, row) = (0, y + row, 0);
            }
            if y + h > max {
                return None;
            }
            moves.push((r, (x as u16, y as u16)));
            (x, row, width) = (x + w, row.max(h), width.max(x + w));
        }
        Some(Self { width: width.max(1), height: (y + row).max(1), moves })
    }

    pub fn apply(&self, src: &Rgba) -> Rgba {
        let mut pixels = vec![0u8; (self.width * self.height * 4) as usize];
        for &(r, (dx, dy)) in &self.moves {
            let w = (r.w as u32).min(src.width.saturating_sub(r.x as u32)) as usize * 4;
            for row in 0..r.h as u32 {
                let sy = r.y as u32 + row;
                if sy >= src.height {
                    break;
                }
                let from = ((sy * src.width + r.x as u32) * 4) as usize;
                let to = (((dy as u32 + row) * self.width + dx as u32) * 4) as usize;
                pixels[to..to + w].copy_from_slice(&src.pixels[from..from + w]);
            }
        }
        Rgba { width: self.width, height: self.height, pixels }
    }

    fn remap(&self, library: &mut Library) {
        let targets: AHashMap<Rect, (u16, u16)> = self.moves.iter().copied().collect();
        for frame in library.assets.values_mut() {
            if let Some(&(x, y)) = targets.get(&Rect { x: frame.x, y: frame.y, w: frame.w, h: frame.h }) {
                (frame.x, frame.y) = (x, y);
            }
        }
    }
}

fn rects(library: &Library) -> Vec<Rect> {
    library.assets.values().map(|f| Rect { x: f.x, y: f.y, w: f.w, h: f.h }).filter(|r| r.w > 0 && r.h > 0).collect()
}

fn is_half_size(name: &str) -> bool {
    name.rsplit('_').nth(SIZE_FROM_THE_END) == Some(HALF_SIZE)
}

pub fn fit_sheet(library: &mut Library, sheet: Rgba, max: u32) -> (Rgba, Option<Packing>) {
    if sheet.width <= max && sheet.height <= max {
        return (sheet, None);
    }
    let packing = Packing::plan(rects(library), max).or_else(|| {
        library.assets.retain(|name, _| !is_half_size(name));
        Packing::plan(rects(library), max)
    });
    let Some(packing) = packing else { return (sheet, None) };
    packing.remap(library);
    (packing.apply(&sheet), Some(packing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::AssetFrame;

    fn frame(x: u16, y: u16, w: u16, h: u16) -> AssetFrame {
        AssetFrame { x, y, w, h, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false }
    }

    #[test]
    fn tall_sheets_are_repacked_into_the_page_size() {
        let json = br#"{"name":"tall","assets":{}}"#;
        let mut library = Library::from_parts("tall", json, None).unwrap();
        library.assets.insert("a".into(), frame(0, 0, 2, 3));
        library.assets.insert("b".into(), frame(0, 3, 2, 3));
        library.assets.insert("c".into(), frame(0, 3, 2, 3));
        let mut pixels = vec![0u8; 2 * 6 * 4];
        for (i, px) in pixels.chunks_mut(4).enumerate() {
            px.copy_from_slice(&[i as u8, 0, 0, 255]);
        }
        let (sheet, packing) = fit_sheet(&mut library, Rgba { width: 2, height: 6, pixels }, 4);
        assert!(packing.is_some());
        assert!(sheet.width <= 4 && sheet.height <= 4);
        let b = library.assets["b"];
        assert_eq!(library.assets["c"], b);
        let at = |x: u16, y: u16| sheet.pixels[((y as u32 * sheet.width + x as u32) * 4) as usize];
        assert_eq!(at(b.x, b.y), 6);
        let a = library.assets["a"];
        assert_eq!(at(a.x + 1, a.y + 2), 5);
    }

    #[test]
    fn a_row_of_frames_never_takes_more_than_the_page_leaves() {
        let mut library = Library::from_parts("strip", br#"{"name":"strip","assets":{}}"#, None).unwrap();
        for at in 0..48u16 {
            library.assets.insert(format!("frame_{at}").into(), frame(0, at * 51, 64, 51));
        }
        let strip = Rgba { width: 64, height: 48 * 51, pixels: vec![0; 64 * 48 * 51 * 4] };
        let (sheet, _) = fit_sheet(&mut library, strip, 2046);
        assert_eq!((sheet.width, sheet.height), (31 * 64, 2 * 51));
    }

    #[test]
    fn a_background_that_leaves_no_room_for_its_half_size_goes_without_it() {
        let mut library = Library::from_parts("sky", br#"{"name":"sky","assets":{}}"#, None).unwrap();
        let frames = [("sky_64_b_0_0", frame(0, 0, 16, 14)), ("sky_32_b_0_0", frame(0, 14, 8, 7)), ("sky_icon_a", frame(8, 14, 3, 3))];
        library.assets.extend(frames.map(|(name, frame)| (name.into(), frame)));
        let (sheet, packing) = fit_sheet(&mut library, Rgba { width: 16, height: 21, pixels: vec![9; 16 * 21 * 4] }, 20);
        assert!(packing.is_some());
        assert_eq!((sheet.width, sheet.height), (19, 14));
        assert_eq!(library.assets.len(), 2);
        assert!(!library.assets.contains_key("sky_32_b_0_0"));
    }

    #[test]
    fn small_sheets_stay_untouched() {
        let mut library = Library::from_parts("small", br#"{"name":"small","assets":{}}"#, None).unwrap();
        let (sheet, packing) = fit_sheet(&mut library, Rgba { width: 2, height: 2, pixels: vec![0; 16] }, 4);
        assert_eq!((sheet.width, packing), (2, None));
    }
}
