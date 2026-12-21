fn channels(rgb: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| f64::from((rgb >> shift) & 0xFF) / 255.0)
}

fn hue_and_saturation([r, g, b]: [f64; 3], value: f64) -> (f64, f64) {
    let spread = value - r.min(g).min(b);
    if spread == 0.0 {
        return (0.0, 0.0);
    }
    let sector = if value == r {
        (g - b) / spread + if g < b { 6.0 } else { 0.0 }
    } else if value == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    (sector / 6.0, spread / value)
}

fn rgb(hue: f64, saturation: f64, value: f64) -> u32 {
    let sector = hue.rem_euclid(1.0) * 6.0;
    let part = sector.fract();
    let low = value * (1.0 - saturation);
    let falling = value * (1.0 - saturation * part);
    let rising = value * (1.0 - saturation * (1.0 - part));
    let channels = match sector as u32 % 6 {
        0 => [value, rising, low],
        1 => [falling, value, low],
        2 => [low, value, rising],
        3 => [low, falling, value],
        4 => [rising, low, value],
        _ => [value, low, falling],
    };
    channels.into_iter().fold(0, |rgb, c| (rgb << 8) | (c.clamp(0.0, 1.0) * 255.0).round() as u32)
}

#[must_use]
pub fn shaded(color: u32, shade: f64) -> u32 {
    let parts = channels(color);
    let value = parts.into_iter().fold(0.0, f64::max);
    let (hue, saturation) = hue_and_saturation(parts, value);
    if saturation == 0.0 {
        rgb(hue, 0.0, value - shade)
    } else {
        rgb(hue, (saturation + shade).clamp(0.0, 1.0), (value - shade / 2.0).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greys_darken_and_colours_gain_saturation() {
        assert_eq!(shaded(0x808080, 0.0), 0x808080);
        assert_eq!(shaded(0xFFFFFF, 0.2), 0xCCCCCC);
        assert_eq!(shaded(0xDDEBF9, 0.0), 0xDDEBF9);
        assert_eq!(shaded(0xFF8080, 0.5), 0xBF0000);
    }
}
