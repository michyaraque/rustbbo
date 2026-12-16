use crate::bundle::Font;
use crate::num::{floor_twips, round_quarter, round_rational_ties_even, round_ties_even};
use crate::setup::{Grid, pixel_setup};
use crate::{Align, Error, Quality};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub code: u32,
    pub pen_x: f64,
    pub mask_pen_x: f64,
    pub anchor_x: f64,
    pub phase: u8,
    pub has_ink: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub placements: Vec<Placement>,
    pub raw_text_width: f64,
    pub text_width: f64,
    pub field_width: f64,
}

impl Layout {
    fn new(placements: Vec<Placement>, raw_text_width: f64, text_width: f64) -> Self {
        Self { placements, raw_text_width, text_width, field_width: text_width + 4.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMetrics {
    pub size: u32,
    pub ascent: f64,
    pub descent: f64,
    pub field_height: f64,
    pub baseline: f64,
}

impl LineMetrics {
    pub fn resolve(font: &Font, size: u32, normal: bool, quality: Quality) -> Self {
        let em = font.em_square as f64;
        let ascent = floor_twips(font.ascent * size as f64 / em);
        let descent = floor_twips(font.descent * size as f64 / em);
        let baseline = match (normal, quality) {
            (true, Quality::High) => round_quarter(ascent + 2.0),
            _ => round_ties_even(ascent + 2.0),
        };
        Self { size, ascent, descent, field_height: ascent + descent + 4.0, baseline }
    }
}

fn metric(font: &Font, code: u32) -> Result<(i64, bool), Error> {
    font.metric(code).and_then(|m| Some((m.advance?, m.has_ink))).ok_or(Error::MissingGlyph(code))
}

fn safe(value: i64) -> Result<i64, Error> {
    if value.unsigned_abs() > (1 << 53) - 1 { Err(Error::TooLong) } else { Ok(value) }
}

fn next_kerning(font: &Font, kerning: bool, units: &[u16], i: usize) -> i64 {
    match units.get(i + 1) {
        Some(&next) if kerning => font.kerning(units[i] as u32, next as u32),
        _ => 0,
    }
}

pub fn layout_native(font: &Font, units: &[u16], size: u32, kerning: bool, spacing: f64, align: Align) -> Result<Layout, Error> {
    if align != Align::Left {
        return layout_nominal(font, units, size, kerning, spacing);
    }
    if font.zoned() {
        return layout_zoned(font, units, size, kerning, spacing);
    }
    if spacing != 0.0 {
        return Err(Error::Unsupported("letter spacing requires zoned fonts"));
    }
    let em = font.em_square;
    let size = size as i64;
    let mut pen = 0i64;
    let mut previous = None;
    let mut placements = Vec::with_capacity(units.len());
    for &unit in units {
        let code = unit as u32;
        let (advance, has_ink) = metric(font, code)?;
        if let Some(left) = previous.filter(|_| kerning) {
            pen += font.kerning(left, code);
        }
        let v = safe(pen * size)?;
        let w = v.div_euclid(em);
        let rounded = round_rational_ties_even((v - w * em) * 8, em);
        let anchor = w + i64::from(rounded >= 4);
        placements.push(Placement {
            code,
            pen_x: v as f64 / em as f64,
            mask_pen_x: w as f64 + rounded as f64 / 8.0,
            anchor_x: anchor as f64,
            phase: (rounded & 7) as u8,
            has_ink,
        });
        pen += advance;
        previous = Some(code);
    }
    let total = safe(pen * size)?;
    let text_width = ((total * 20) as f64 / em as f64).floor() / 20.0;
    Ok(Layout::new(placements, total as f64 / em as f64, text_width))
}

fn layout_nominal(font: &Font, units: &[u16], size: u32, kerning: bool, spacing: f64) -> Result<Layout, Error> {
    let spacing = round_ties_even(spacing * 20.0) / 20.0;
    let mut pen = 0.0f64;
    let mut twips = 0.0f64;
    let mut placements = Vec::with_capacity(units.len());
    for (i, &unit) in units.iter().enumerate() {
        let code = unit as u32;
        let (advance, has_ink) = metric(font, code)?;
        let quarter = round_quarter(pen);
        let whole = quarter.floor();
        let phase = round_ties_even((quarter - whole) * 8.0);
        placements.push(Placement {
            code,
            pen_x: (pen * 20.0).floor() / 20.0,
            mask_pen_x: quarter,
            anchor_x: whole + if phase >= 4.0 { 1.0 } else { 0.0 },
            phase: (phase as i64 & 7) as u8,
            has_ink,
        });
        let m = advance + next_kerning(font, kerning, units, i);
        let step = (m as f64 * size as f64) / font.em_square as f64 + spacing;
        pen += step;
        twips += (step * 20.0).floor();
    }
    Ok(Layout::new(placements, pen, twips / 20.0))
}

fn layout_zoned(font: &Font, units: &[u16], size: u32, kerning: bool, spacing: f64) -> Result<Layout, Error> {
    let spacing = round_ties_even(spacing * 20.0) / 20.0;
    let mut pen = 0.0f64;
    let mut placements = Vec::with_capacity(units.len());
    for (i, &unit) in units.iter().enumerate() {
        let code = unit as u32;
        let (advance, has_ink) = metric(font, code)?;
        let whole = pen.floor();
        let phase = round_ties_even((pen - whole) * 8.0);
        let mask_pen_x = whole + phase / 8.0;
        placements.push(Placement {
            code,
            pen_x: pen,
            mask_pen_x,
            anchor_x: whole + if phase >= 4.0 { 1.0 } else { 0.0 },
            phase: (phase as i64 & 7) as u8,
            has_ink,
        });
        let (mut scale, mut residual) = (size as f64 / 1024.0, 0.0);
        if has_ink {
            let outline = font.outline(code).ok_or(Error::MissingGlyph(code))?;
            let setup = pixel_setup(outline, size as f64, Grid::Pixel, mask_pen_x + 0.5, 0.0).ok_or(Error::Unsupported("glyph setup"))?;
            scale = setup.normalized_scale_x;
            residual = setup.residual_x;
        }
        let m = advance + next_kerning(font, kerning, units, i);
        pen += (m as f64 / 20.0) * scale + residual + spacing;
    }
    Ok(Layout::new(placements, pen, (pen * 20.0).floor() / 20.0))
}

pub fn layout_normal(font: &Font, units: &[u16], size: u32, kerning: bool) -> Result<Layout, Error> {
    let em = font.em_square;
    let size = size as i64;
    let mut twips = 0i64;
    let mut raw = 0i64;
    let mut placements = Vec::with_capacity(units.len());
    for (i, &unit) in units.iter().enumerate() {
        let code = unit as u32;
        let (advance, has_ink) = metric(font, code)?;
        let pen_x = twips as f64 / 20.0;
        placements.push(Placement { code, pen_x, mask_pen_x: round_quarter(pen_x), anchor_x: 0.0, phase: 0, has_ink });
        let m = advance + next_kerning(font, kerning, units, i);
        twips = safe(twips + safe(m * size * 20)?.div_euclid(em))?;
        raw = safe(raw + safe(m * size)?)?;
    }
    Ok(Layout::new(placements, raw as f64 / em as f64, twips as f64 / 20.0))
}
