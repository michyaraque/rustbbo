use crate::imp1::Imp1;
use crate::num::{fr, round_ties_even};

const ONE_THIRD_BIAS: f64 = 1.0 / 3.0;
const FIVE_THIRDS_BIAS: f64 = 5.0 / 3.0;
const ZONE_SCALE_THRESHOLD: f64 = 0.800000011920929;
const ONE_SIXTH_BIAS: f64 = 0.1666666716337204;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    Pixel,
    Subpixel,
}

impl Grid {
    fn size(self) -> f64 {
        match self {
            Grid::Pixel => 1.0,
            Grid::Subpixel => 3.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Zones {
    mask: u32,
    x_coordinate: f64,
    y_coordinate: f64,
    x_span: f64,
    y_span: f64,
}

impl Zones {
    fn decode(imp1: &Imp1) -> Self {
        let word = |i: usize| f32::from_bits(imp1.encoded_saz[i]) as f64;
        let mask = imp1.saz_mask;
        let x = mask & 1 != 0;
        let y = mask & 2 != 0;
        Self {
            mask,
            x_coordinate: if x { word(0) } else { 0.0 },
            y_coordinate: if y { word(1) } else { 0.0 },
            x_span: if x { word(2) } else { 0.0 },
            y_span: if y { word(3) } else { 0.0 },
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Axis {
    offset: f64,
    translation: f64,
    residual: f64,
}

fn fit_zone_scale(scale: f64, em: f64, span: f64, threshold: f64, grid: f64) -> f64 {
    if span == 0.0 {
        return fr(scale);
    }
    let o = fr(em * span);
    let d = fr(fr(scale) * o);
    let c = if threshold == 0.5 { round_ties_even(d * grid) / grid } else { (d + threshold).trunc() };
    if c <= 0.0 { fr(scale) } else { fr(fr(scale) * (c / d)) }
}

fn plain_axis(pen: f64, scale: f64, reference: f64, lcd: bool) -> Axis {
    let s = fr(scale * reference);
    let o = fr(pen - s);
    let offset = (o - if lcd { ONE_THIRD_BIAS } else { 0.0 }).floor();
    Axis { offset, translation: fr(fr(o - 0.5) - offset), residual: 0.0 }
}

struct ZoneAxis {
    pen: f64,
    scale: f64,
    em: f64,
    reference: f64,
    coordinate: f64,
    grid: f64,
    lcd: bool,
}

fn zone_axis(a: ZoneAxis) -> Axis {
    let c = fr(a.reference + a.em * a.coordinate);
    let f = fr(a.scale * a.reference);
    let l = fr(fr(a.pen - f) - 0.5);
    let b = fr(l + a.scale * c);
    let residual = fr(((b * a.grid).floor() + 0.5) / a.grid - b);
    let u = fr(l + residual);
    let offset = (u + if a.lcd { ONE_SIXTH_BIAS } else { 0.5 }).floor();
    Axis { offset, translation: fr(u - offset), residual }
}

#[derive(Debug, Clone, Copy)]
pub struct Setup {
    pub scale_x: f64,
    pub scale_y: f64,
    pub normalized_scale_x: f64,
    pub residual_x: f64,
    pub matrix: [f64; 6],
    pub width: u32,
    pub height: u32,
    pub origin_x: i64,
    pub origin_y: i64,
}

pub fn pixel_setup(imp1: &Imp1, point_size: f64, grid: Grid, pen_x: f64, pen_y: f64) -> Option<Setup> {
    if !imp1.filled || imp1.saz_mask & !3 != 0 {
        return None;
    }
    let size = fr(point_size);
    let scale = fr(size / imp1.normalized_em);
    let zones = Zones::decode(imp1);
    let scale_x = fit_zone_scale(scale, imp1.normalized_em, zones.x_span, 0.5, grid.size());
    let scale_y = fit_zone_scale(scale, imp1.normalized_em, zones.y_span, ZONE_SCALE_THRESHOLD, 1.0);
    let x = if zones.mask & 1 == 0 {
        plain_axis(fr(pen_x), scale_x, imp1.reference_x, true)
    } else {
        zone_axis(ZoneAxis {
            pen: fr(pen_x),
            scale: scale_x,
            em: imp1.normalized_em,
            reference: imp1.reference_x,
            coordinate: zones.x_coordinate,
            grid: grid.size(),
            lcd: true,
        })
    };
    let y = if zones.mask & 2 == 0 {
        plain_axis(fr(pen_y), scale_y, imp1.reference_y, false)
    } else {
        zone_axis(ZoneAxis {
            pen: fr(pen_y),
            scale: scale_y,
            em: imp1.normalized_em,
            reference: imp1.reference_y,
            coordinate: zones.y_coordinate,
            grid: 1.0,
            lcd: false,
        })
    };
    let width = (scale_x + FIVE_THIRDS_BIAS).trunc();
    let height = (scale_y + 1.0).trunc();
    if !(1.0..=65535.0).contains(&width) || !(1.0..=65535.0).contains(&height) {
        return None;
    }
    Some(Setup {
        scale_x,
        scale_y,
        normalized_scale_x: fr(scale_x * imp1.normalization_factor),
        residual_x: x.residual,
        matrix: [scale_x, 0.0, x.translation, 0.0, scale_y, y.translation],
        width: width as u32,
        height: height as u32,
        origin_x: x.offset as i64,
        origin_y: -(height + y.offset) as i64,
    })
}

pub fn retained_setup(imp1: &Imp1, point_size: f64, grid: Grid, pen_x: f64, pen_y: f64) -> Option<Setup> {
    let base = pixel_setup(imp1, point_size, grid, pen_x, pen_y)?;
    let zones = Zones::decode(imp1);
    let x = if zones.mask & 1 == 0 {
        plain_axis(fr(pen_x), base.scale_x, imp1.reference_x, false)
    } else {
        zone_axis(ZoneAxis {
            pen: fr(pen_x),
            scale: base.scale_x,
            em: imp1.normalized_em,
            reference: imp1.reference_x,
            coordinate: zones.x_coordinate,
            grid: grid.size(),
            lcd: false,
        })
    };
    let width = (base.scale_x + 1.0).trunc();
    if !(1.0..=65535.0).contains(&width) {
        return None;
    }
    Some(Setup {
        matrix: [base.scale_x, 0.0, x.translation, 0.0, base.scale_y, base.matrix[5]],
        width: width as u32,
        origin_x: x.offset as i64,
        residual_x: x.residual,
        ..base
    })
}
