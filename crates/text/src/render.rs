use crate::adf::{flatten, grayscale_distances};
use crate::bundle::Font;
use crate::csm::{ColorType, Cutoffs, text_field_cutoffs};
use crate::layout::{Layout, LineMetrics, layout_native, layout_normal};
use crate::normal::{self, density, low_coverage, sample_masks};
use crate::num::{fr, round_ties_even};
use crate::setup::{Grid, retained_setup};
use crate::{Align, Antialias, Error, Options, Quality};

const MAX_TEXT_WIDTH: f64 = 16384.0;
const MAX_BITMAP_BYTES: f64 = 2.0 * 1024.0 * 1024.0;

#[derive(Debug, Clone)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub layout: Layout,
    pub metrics: LineMetrics,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub fn baseline(&self) -> f64 {
        self.metrics.baseline
    }

    pub fn alpha(&self) -> impl Iterator<Item = u8> + '_ {
        self.pixels.iter().skip(3).step_by(4).copied()
    }
}

pub(crate) fn check(font: &Font, units: &[u16], options: &Options) -> Result<(), Error> {
    if !(1..=256).contains(&options.size) {
        return Err(Error::Unsupported("font size"));
    }
    if options.letter_spacing != 0.0 && (options.antialias == Antialias::Normal || !font.zoned()) {
        return Err(Error::Unsupported("letter spacing"));
    }
    if options.antialias == Antialias::Normal && !font.key.to_ascii_lowercase().contains("volter") {
        return Err(Error::Unsupported("normal antialias needs a pixel font"));
    }
    match units.iter().find(|&&u| !font.supports(u as u32)) {
        Some(&u) => Err(Error::MissingGlyph(u as u32)),
        None => Ok(()),
    }
}

pub(crate) fn layout(font: &Font, units: &[u16], options: &Options) -> Result<Layout, Error> {
    match options.antialias {
        Antialias::Normal => layout_normal(font, units, options.size, options.kerning),
        Antialias::Advanced { .. } => layout_native(font, units, options.size, options.kerning, options.letter_spacing, options.align),
    }
}

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Canvas {
    fn blend_coverage(&mut self, index: usize, rgb: [u8; 3], coverage: i32) {
        if coverage == 0 {
            return;
        }
        let blend = |dst: u8, fg: i32, alpha: i32| {
            let dst = dst as i32;
            let delta = fg - (dst * alpha).div_euclid(256);
            (dst + (delta * coverage).div_euclid(256)).clamp(0, 255) as u8
        };
        let pixel = &mut self.pixels[index..index + 4];
        for (dst, fg) in pixel.iter_mut().zip([rgb[0], rgb[1], rgb[2], 255]) {
            *dst = blend(*dst, fg as i32, 255);
        }
    }

    fn underline(&mut self, x: i64, y: i64, length: f64, rgb: [u8; 3]) {
        if y < 0 || y >= self.height as i64 || length <= 0.0 {
            return;
        }
        let whole = length.floor() as i64;
        for i in 0..whole {
            let px = x + i;
            if px >= 0 && px < self.width as i64 {
                let index = (y as usize * self.width + px as usize) * 4;
                self.pixels[index..index + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        let rest = length - whole as f64;
        let px = x + whole;
        if rest <= 0.0 || px < 0 || px >= self.width as i64 {
            return;
        }
        let coverage = crate::num::js_round(rest * 256.0).min(255.0) as i32;
        self.blend_coverage((y as usize * self.width + px as usize) * 4, rgb, coverage);
    }

    fn glyph(&mut self, coverage: &[u8], size: (usize, usize), origin: (i64, i64), rgb: [u8; 3]) {
        let (gw, gh) = (size.0 as i64, size.1 as i64);
        let (a, s) = origin;
        let (w, h) = (self.width as i64, self.height as i64);
        let (first_x, last_x) = ((-a).max(0), gw.min(w - a));
        let (first_y, last_y) = ((-s).max(0), gh.min(h - s));
        let premultiplied = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32, 255];
        for m in first_y..last_y {
            let row = (gh - 1 - m) * gw;
            let target = ((s + m) * w + a) * 4;
            for e in first_x..last_x {
                let r = coverage[(row + e) as usize] as i32;
                if r == 0 {
                    continue;
                }
                let at = (target + e * 4) as usize;
                for (c, &fg) in premultiplied.iter().enumerate() {
                    let k = self.pixels[at + c] as i32;
                    self.pixels[at + c] = (k + (((fg - ((k * 255) >> 8)) * r) >> 8)).clamp(0, 255) as u8;
                }
            }
        }
    }
}

fn rgb(color: u32) -> [u8; 3] {
    let [_, r, g, b] = color.to_be_bytes();
    [r, g, b]
}

fn retained_coverage(values: &[f32], cutoffs: Cutoffs) -> Vec<u8> {
    let (r, a) = (fr(cutoffs.outside), fr(cutoffs.inside));
    values
        .iter()
        .map(|&v| {
            let f = v as f64;
            if f < r {
                0
            } else if f >= a || r == a {
                255
            } else {
                ((255.0 * (f - r)) / (a - r)).trunc() as u8
            }
        })
        .collect()
}

fn advanced(
    font: &Font,
    layout: &Layout,
    metrics: &LineMetrics,
    options: &Options,
    cutoffs: Cutoffs,
    canvas: &mut Canvas,
) -> Result<(), Error> {
    let color = rgb(options.color);
    if options.underline {
        let length = if font.zoned() { layout.raw_text_width.ceil() } else { (layout.raw_text_width * 4.0).floor() / 4.0 };
        canvas.underline(2, metrics.baseline as i64 + 1, length, color);
    }
    let grid = if options.align == Align::Left { Grid::Pixel } else { Grid::Subpixel };
    for placement in layout.placements.iter().filter(|p| p.has_ink) {
        let imp1 = font.outline(placement.code).ok_or(Error::MissingGlyph(placement.code))?;
        let setup = retained_setup(imp1, metrics.size as f64, grid, 2.0 + placement.mask_pen_x + 0.5, -metrics.baseline)
            .ok_or(Error::Unsupported("glyph setup"))?;
        let (width, height) = (setup.width as usize, setup.height as usize);
        let distances = grayscale_distances(&flatten(imp1, &setup.matrix), width, height, cutoffs.outside, cutoffs.inside);
        let coverage = retained_coverage(&distances.values, cutoffs);
        canvas.glyph(&coverage, (width, height), (setup.origin_x, setup.origin_y), color);
    }
    Ok(())
}

fn normal(font: &Font, layout: &Layout, metrics: &LineMetrics, options: &Options, canvas: &mut Canvas) -> Result<(), Error> {
    let (width, height) = (canvas.width, canvas.height);
    let em_square = font.em_square as f64;
    let color = rgb(options.color);
    let inked = layout.placements.iter().filter(|p| p.has_ink);
    let densities: Vec<u8> = match options.quality {
        Quality::Low => {
            let mut coverage = vec![0u8; width * height];
            for placement in inked {
                let imp1 = font.outline(placement.code).ok_or(Error::MissingGlyph(placement.code))?;
                let origin_x = 2.0 + round_ties_even(placement.pen_x);
                let at = normal::Placement { origin_x, baseline_y: metrics.baseline, size: metrics.size as f64, em_square };
                if !low_coverage(imp1, &at, &mut coverage, width, height) {
                    return Err(Error::Unsupported("curved pixel font outline"));
                }
            }
            coverage
        }
        Quality::High => {
            let mut masks = vec![0u16; width * height];
            for placement in inked {
                let imp1 = font.outline(placement.code).ok_or(Error::MissingGlyph(placement.code))?;
                let origin_x = 2.0 + placement.mask_pen_x;
                let at = normal::Placement { origin_x, baseline_y: metrics.baseline, size: metrics.size as f64, em_square };
                if !sample_masks(imp1, &at, &mut masks, width, height) {
                    return Err(Error::Unsupported("curved pixel font outline"));
                }
            }
            masks.into_iter().map(density).collect()
        }
    };
    for (i, &r) in densities.iter().enumerate().filter(|(_, r)| **r != 0) {
        let scale = r as u32 + 1;
        let pixel = &mut canvas.pixels[i * 4..i * 4 + 4];
        for (dst, c) in pixel.iter_mut().zip(color) {
            *dst = ((c as u32 * scale) >> 8) as u8;
        }
        pixel[3] = r;
    }
    Ok(())
}

pub fn render(font: &Font, text: &str, options: &Options) -> Result<Bitmap, Error> {
    let units: Vec<u16> = text.encode_utf16().collect();
    check(font, &units, options)?;
    let is_normal = options.antialias == Antialias::Normal;
    let metrics = LineMetrics::resolve(font, options.size, is_normal, options.quality);
    let layout = layout(font, &units, options)?;
    if layout.text_width > MAX_TEXT_WIDTH || (layout.text_width + 128.0) * (options.size as f64 * 2.0 + 8.0) > MAX_BITMAP_BYTES {
        return Err(Error::TooLong);
    }
    let width = (layout.field_width.ceil() as usize).max(1);
    let height = (metrics.field_height.ceil() as usize).max(1);
    let mut canvas = Canvas { width, height, pixels: vec![0; width * height * 4] };
    match options.antialias {
        Antialias::Normal => normal(font, &layout, &metrics, options, &mut canvas)?,
        Antialias::Advanced { sharpness, thickness } => {
            let color = ColorType::of(options.color);
            let cutoffs = text_field_cutoffs(options.size as f64, thickness, sharpness, color, font.csm_table.unwrap_or(0));
            advanced(font, &layout, &metrics, options, cutoffs, &mut canvas)?
        }
    }
    Ok(Bitmap { width: width as u32, height: height as u32, layout, metrics, pixels: canvas.pixels })
}
