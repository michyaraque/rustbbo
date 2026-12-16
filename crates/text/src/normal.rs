use crate::imp1::{Imp1, Op};

const SAMPLES: [f64; 4] = [0.125, 0.375, 0.625, 0.875];

#[derive(Debug, Clone, Copy)]
struct Segment {
    from_x: f64,
    from_y: f64,
    to_x: f64,
    to_y: f64,
}

pub struct Placement {
    pub origin_x: f64,
    pub baseline_y: f64,
    pub size: f64,
    pub em_square: f64,
}

fn segments(imp1: &Imp1, at: &Placement) -> Option<Vec<Segment>> {
    let scale = (20.0 * (at.size / at.em_square)) / imp1.normalization_factor;
    let mut out = Vec::new();
    let mut start: Option<(f64, f64)> = None;
    for command in &imp1.commands {
        let point = (at.origin_x + (command.x - imp1.reference_x) * scale, at.baseline_y + (imp1.reference_y - command.y) * scale);
        match command.op {
            Op::Move => start = Some(point),
            Op::Quad => return None,
            Op::Line => {
                let (from_x, from_y) = start?;
                out.push(Segment { from_x, from_y, to_x: point.0, to_y: point.1 });
                start = Some(point);
            }
        }
    }
    Some(out)
}

struct Bounds {
    first_x: usize,
    last_x: usize,
    first_y: usize,
    last_y: usize,
}

fn bounds(segments: &[Segment], width: usize, height: usize) -> Bounds {
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for s in segments {
        min_x = min_x.min(s.from_x).min(s.to_x);
        max_x = max_x.max(s.from_x).max(s.to_x);
        min_y = min_y.min(s.from_y).min(s.to_y);
        max_y = max_y.max(s.from_y).max(s.to_y);
    }
    let clamp = |v: f64, limit: usize| v.max(0.0).min(limit as f64) as usize;
    Bounds {
        first_x: clamp(min_x.floor() - 1.0, width),
        last_x: clamp(max_x.ceil() + 1.0, width),
        first_y: clamp(min_y.floor() - 1.0, height),
        last_y: clamp(max_y.ceil() + 1.0, height),
    }
}

fn non_zero_winding(segments: &[Segment], x: f64, y: f64) -> bool {
    let mut winding = 0i32;
    for s in segments {
        let dx = s.to_x - s.from_x;
        let dy = s.to_y - s.from_y;
        let cross = dx * (y - s.from_y) - (x - s.from_x) * dy;
        if s.from_y <= y {
            if s.to_y > y && cross > 0.0 {
                winding += 1;
            }
        } else if s.to_y <= y && cross < 0.0 {
            winding -= 1;
        }
    }
    winding != 0
}

pub fn sample_masks(imp1: &Imp1, at: &Placement, masks: &mut [u16], width: usize, height: usize) -> bool {
    if !imp1.filled {
        return false;
    }
    let Some(segments) = segments(imp1, at) else { return false };
    if segments.is_empty() {
        return true;
    }
    let b = bounds(&segments, width, height);
    for y in b.first_y..b.last_y {
        for x in b.first_x..b.last_x {
            let mut mask = 0u16;
            let mut bit = 1u16;
            for sy in SAMPLES {
                for sx in SAMPLES {
                    if non_zero_winding(&segments, x as f64 + sx, y as f64 + sy) {
                        mask |= bit;
                    }
                    bit = bit.wrapping_shl(1);
                }
            }
            masks[y * width + x] |= mask;
        }
    }
    true
}

pub fn low_coverage(imp1: &Imp1, at: &Placement, coverage: &mut [u8], width: usize, height: usize) -> bool {
    if !imp1.filled {
        return false;
    }
    let Some(segments) = segments(imp1, at) else { return false };
    if segments.is_empty() {
        return true;
    }
    let b = bounds(&segments, width, height);
    for y in b.first_y..b.last_y {
        for x in b.first_x..b.last_x {
            if non_zero_winding(&segments, x as f64 + 0.5, y as f64 + 0.5) {
                coverage[y * width + x] = 255;
            }
        }
    }
    true
}

pub fn density(mask: u16) -> u8 {
    match mask.count_ones() {
        0 => 0,
        n => (n * 16 - 1) as u8,
    }
}
