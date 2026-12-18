use ahash::AHashMap;
use assets::fetch::{Fetcher, Http};
use assets::image::{Rgba, decode_png, premultiply};
use bytes::Bytes;

pub const SIZE: u32 = 39;
const CELL: f64 = 13.0;
const FETCH_WORKERS: usize = 2;
const PART_BUDGET: usize = 2 * 1024 * 1024;

enum Part {
    Ready(Rgba),
    Failed,
}

pub enum Lookup {
    Ready,
    Pending,
    Failed,
}

fn decode(bytes: Bytes) -> Result<Rgba, String> {
    decode_png(&bytes).map_err(|e| e.to_string())
}

pub fn part_url(base: &str, file: &str) -> Option<String> {
    let name = file.strip_suffix(".gif").or_else(|| file.strip_suffix(".png")).unwrap_or(file);
    let base = if base.starts_with("//") { format!("https:{base}") } else { base.to_string() };
    (!name.is_empty() && !base.is_empty()).then(|| format!("{base}badgepart_{name}.png"))
}

#[derive(Default)]
pub struct PartStore {
    fetcher: Option<Fetcher<Rgba>>,
    parts: AHashMap<String, Part>,
}

impl PartStore {
    pub fn get(&mut self, http: &Http, url: &str) -> Lookup {
        if !self.parts.contains_key(url) {
            self.fetcher.get_or_insert_with(|| Fetcher::new(http.clone(), FETCH_WORKERS)).request(url, url, decode);
            return Lookup::Pending;
        }
        match self.parts.get(url) {
            Some(Part::Ready(_)) => Lookup::Ready,
            Some(Part::Failed) => Lookup::Failed,
            None => Lookup::Pending,
        }
    }

    pub fn peek(&self, url: &str) -> Option<&Rgba> {
        match self.parts.get(url) {
            Some(Part::Ready(image)) => Some(image),
            _ => None,
        }
    }

    pub fn poll(&mut self) -> bool {
        let Some(fetcher) = self.fetcher.as_mut() else { return false };
        let mut arrived = false;
        while let Some(done) = fetcher.poll() {
            let part = match done.result {
                Ok(image) => Part::Ready(image),
                Err(e) => {
                    log::warn!("badge part {}: {e}", done.key);
                    Part::Failed
                }
            };
            self.parts.insert(done.key, part);
            arrived = true;
        }
        arrived
    }

    pub fn trim(&mut self) {
        let bytes: usize = self.parts.values().map(|p| if let Part::Ready(i) = p { i.pixels.len() } else { 0 }).sum();
        if bytes > PART_BUDGET {
            self.parts.retain(|_, p| matches!(p, Part::Failed));
        }
    }
}

pub fn place(size: (u32, u32), grid: (i32, i32)) -> (i32, i32) {
    let axis = |cell: i32, size: u32| {
        let value = (CELL * cell as f64 + CELL / 2.0 - size as f64 / 2.0).max(0.0);
        let value = if value + size as f64 > SIZE as f64 { SIZE as f64 - size as f64 } else { value };
        value.floor() as i32
    };
    (axis(grid.0, size.0), axis(grid.1, size.1))
}

fn over(canvas: &mut [f64], image: &Rgba, at: (i32, i32), tint: Option<[f64; 3]>) {
    for y in 0..image.height as i32 {
        for x in 0..image.width as i32 {
            let (cx, cy) = (at.0 + x, at.1 + y);
            if cx < 0 || cy < 0 || cx >= SIZE as i32 || cy >= SIZE as i32 {
                continue;
            }
            let src = &image.pixels[((y as u32 * image.width + x as u32) * 4) as usize..][..4];
            let dst = &mut canvas[((cy as u32 * SIZE + cx as u32) * 4) as usize..][..4];
            let colour = |i: usize| match tint {
                Some(t) => (src[i] as f64 * t[i]).round().clamp(0.0, 255.0) / 255.0,
                None => src[i] as f64 / 255.0,
            };
            let sa = src[3] as f64 / 255.0;
            if tint.is_some() {
                dst[..3].iter_mut().enumerate().for_each(|(i, d)| *d = colour(i));
                dst[3] = sa;
                continue;
            }
            if sa <= 0.0 {
                continue;
            }
            let da = dst[3];
            let out = sa + da * (1.0 - sa);
            for (i, d) in dst[..3].iter_mut().enumerate() {
                *d = (colour(i) * sa + *d * da * (1.0 - sa)) / out;
            }
            dst[3] = out;
        }
    }
}

fn finish(canvas: &[f64]) -> Rgba {
    let mut pixels: Vec<u8> = canvas.iter().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8).collect();
    premultiply(&mut pixels);
    Rgba { width: SIZE, height: SIZE, pixels }
}

pub fn composite(image: &Rgba, mask: Option<&Rgba>, tint: u32, grid: (i32, i32)) -> Rgba {
    let mut canvas = vec![0.0f64; (SIZE * SIZE * 4) as usize];
    let at = place((image.width, image.height), grid);
    let multiplier = [(tint >> 16) & 255, (tint >> 8) & 255, tint & 255].map(|c| c as f64 / 255.0);
    over(&mut canvas, image, at, Some(multiplier));
    if let Some(mask) = mask {
        over(&mut canvas, mask, at, None);
    }
    finish(&canvas)
}

pub fn stack(layers: &[&Rgba]) -> Rgba {
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    for layer in layers.iter().filter(|l| l.width == SIZE && l.height == SIZE) {
        for (dst, src) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(layer.pixels.as_chunks::<4>().0) {
            let inverse = 255 - src[3] as u16;
            for i in 0..4 {
                dst[i] = (src[i] as u16 + (dst[i] as u16 * inverse + 127) / 255).min(255) as u8;
            }
        }
    }
    Rgba { width: SIZE, height: SIZE, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, px: [u8; 4]) -> Rgba {
        Rgba { width: w, height: h, pixels: px.repeat((w * h) as usize) }
    }

    #[test]
    fn part_urls_follow_the_badge_part_library() {
        let base = "//images.example/c_images/Badgeparts/";
        assert_eq!(
            part_url(base, "base_basic_1.gif").as_deref(),
            Some("https://images.example/c_images/Badgeparts/badgepart_base_basic_1.png")
        );
        assert_eq!(part_url("https://x/", "symbol_a.png").as_deref(), Some("https://x/badgepart_symbol_a.png"));
        assert_eq!((part_url("https://x/", ""), part_url("", "a.gif")), (None, None));
    }

    #[test]
    fn parts_are_centred_in_their_cell_and_kept_inside() {
        assert_eq!(place((39, 39), (1, 1)), (0, 0));
        assert_eq!(place((10, 8), (1, 1)), (14, 15));
        assert_eq!(place((10, 8), (2, 2)), (27, 28));
        assert_eq!(place((10, 8), (-1, -1)), (0, 0));
        assert_eq!(place((20, 20), (2, 0)), (19, 0));
    }

    #[test]
    fn tint_multiplies_the_part_and_the_mask_paints_over() {
        let grey = solid(39, 39, [128, 128, 128, 255]);
        let mask = solid(1, 1, [0, 0, 255, 255]);
        let out = composite(&grey, Some(&mask), 0xFF8000, (1, 1));
        assert_eq!(&out.pixels[..4], &[0, 0, 255, 255]);
        assert_eq!(&out.pixels[4..8], &[128, 64, 0, 255]);
        let half = composite(&solid(39, 39, [200, 200, 200, 128]), None, 0xFFFFFF, (1, 1));
        let stacked = stack(&[&half, &out]);
        assert_eq!(&stacked.pixels[4..8], &[128, 64, 0, 255]);
        assert_eq!(stack(&[&half]).pixels[..4], half.pixels[..4]);
    }
}
