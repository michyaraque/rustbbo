pub const LEVELS: i32 = 30;

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    if s == 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    [hue_to_rgb(p, q, h + 1.0 / 3.0), hue_to_rgb(p, q, h), hue_to_rgb(p, q, h - 1.0 / 3.0)]
}

fn packed(rgb: [f64; 3]) -> u32 {
    let channel = |v: f64| ((255.0 * v).trunc() as i64 & 255) as u32;
    (channel(rgb[0]) << 16) | (channel(rgb[1]) << 8) | channel(rgb[2])
}

fn multiplier(v: f64) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

fn tint(rgb: [f64; 3]) -> u32 {
    u32::from_be_bytes([0, multiplier(rgb[0]), multiplier(rgb[1]), multiplier(rgb[2])])
}

#[derive(Debug, Clone)]
pub struct HeightColors {
    free: Vec<[f64; 3]>,
    occupied: Vec<[f64; 3]>,
}

impl Default for HeightColors {
    fn default() -> Self {
        let mut free = Vec::with_capacity(LEVELS as usize);
        let mut occupied = Vec::with_capacity(LEVELS as usize);
        for level in 0..LEVELS {
            let mut hue = 0.6 - (level as f64 / LEVELS as f64) * 0.85;
            if hue < 0.0 {
                hue += 1.0;
            }
            free.push(hsl_to_rgb(hue, 1.0, 0.5));
            occupied.push(hsl_to_rgb(hue, 0.33, 0.4));
        }
        Self { free, occupied }
    }
}

impl HeightColors {
    pub fn len(&self) -> i32 {
        self.free.len() as i32
    }

    pub fn tile_tint(&self, level: i32, occupied: bool) -> u32 {
        let map = if occupied { &self.occupied } else { &self.free };
        map.get(level.clamp(0, LEVELS - 1) as usize).copied().map_or(0xFFFFFF, tint)
    }

    pub fn bar_color(&self, level: i32) -> u32 {
        self.free.get(level.clamp(0, LEVELS - 1) as usize).copied().map_or(0, packed)
    }

    pub fn bar_level(&self, column: i32, width: i32) -> i32 {
        (self.len() - 1).min(((column as f64 / width as f64) * self.len() as f64).trunc() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_sweep_the_hue_from_blue_to_purple() {
        let colors = HeightColors::default();
        assert_eq!(colors.len(), LEVELS);
        assert_eq!(colors.bar_color(0), 0x0065FF);
        assert_eq!(colors.bar_color(LEVELS - 1), 0xAA00FF);
        assert_eq!(hsl_to_rgb(0.0, 0.0, 0.25), [0.25, 0.25, 0.25]);
    }

    #[test]
    fn bar_columns_map_onto_levels() {
        let colors = HeightColors::default();
        assert_eq!(colors.bar_level(0, 315), 0);
        assert_eq!(colors.bar_level(11, 315), 1);
        assert_eq!(colors.bar_level(314, 315), 29);
    }
}
