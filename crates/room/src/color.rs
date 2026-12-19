fn round(v: f64) -> u32 {
    (v + 0.5).floor() as u32
}

pub fn rgb_to_hsl(rgb: u32) -> u32 {
    let r = ((rgb >> 16) & 255) as f64 / 255.0;
    let g = ((rgb >> 8) & 255) as f64 / 255.0;
    let b = (rgb & 255) as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        if g > b { 60.0 * (g - b) / delta } else { 60.0 * (g - b) / delta + 360.0 }
    } else if max == g {
        60.0 * (b - r) / delta + 120.0
    } else {
        60.0 * (r - g) / delta + 240.0
    };
    let light = 0.5 * (max + min);
    let saturation = if delta == 0.0 {
        0.0
    } else if light <= 0.5 {
        delta / light * 0.5
    } else {
        delta / (1.0 - light) * 0.5
    };
    (round(hue / 360.0 * 255.0) << 16) + (round(saturation * 255.0) << 8) + round(light * 255.0)
}

fn channel(t: f64, p: f64, q: f64) -> f64 {
    let t = if t < 0.0 {
        t + 1.0
    } else if t > 1.0 {
        t - 1.0
    } else {
        t
    };
    if t * 6.0 < 1.0 {
        p + (q - p) * 6.0 * t
    } else if t * 2.0 < 1.0 {
        q
    } else if t * 3.0 < 2.0 {
        p + (q - p) * 6.0 * (2.0 / 3.0 - t)
    } else {
        p
    }
}

pub fn hsl_to_rgb(hsl: u32) -> u32 {
    let h = ((hsl >> 16) & 255) as f64 / 255.0;
    let s = ((hsl >> 8) & 255) as f64 / 255.0;
    let l = (hsl & 255) as f64 / 255.0;
    let (r, g, b) = if s > 0.0 {
        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let p = 2.0 * l - q;
        (channel(h + 1.0 / 3.0, p, q), channel(h, p, q), channel(h - 1.0 / 3.0, p, q))
    } else {
        (l, l, l)
    };
    (round(r * 255.0) << 16) + (round(g * 255.0) << 8) + round(b * 255.0)
}

pub fn lighten(rgb: u32, factor: f64) -> u32 {
    let hsl = rgb_to_hsl(rgb);
    let light = (((hsl & 255) as f64 * factor).trunc() as u32).min(255);
    hsl_to_rgb((hsl & !255) | light)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trips_and_lightens() {
        assert_eq!(hsl_to_rgb(rgb_to_hsl(0x808080)), 0x808080);
        assert_eq!(lighten(0x808080, 1.5), 0xC0C0C0);
        assert_eq!(lighten(0x000000, 2.0), 0x000000);
    }
}
