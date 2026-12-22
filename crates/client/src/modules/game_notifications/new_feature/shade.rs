fn rounded(value: f64) -> u32 {
    (value + 0.5).floor() as u32
}

fn channels(color: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| f64::from(color >> shift & 255) / 255.0)
}

fn packed([a, b, c]: [f64; 3]) -> u32 {
    (rounded(a * 255.0) << 16) + (rounded(b * 255.0) << 8) + rounded(c * 255.0)
}

fn to_hsl(rgb: u32) -> u32 {
    let [r, g, b] = channels(rgb);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let delta = max - min;
    let lightness = 0.5 * (max + min);
    if delta == 0.0 {
        return packed([0.0, 0.0, lightness]);
    }
    let hue = if max == r {
        60.0 * (g - b) / delta + if g > b { 0.0 } else { 360.0 }
    } else if max == g {
        60.0 * (b - r) / delta + 120.0
    } else {
        60.0 * (r - g) / delta + 240.0
    };
    let saturation = 0.5 * delta / if lightness <= 0.5 { lightness } else { 1.0 - lightness };
    packed([hue / 360.0, saturation, lightness])
}

fn channel(low: f64, high: f64, turn: f64) -> f64 {
    let turn = if turn < 0.0 {
        turn + 1.0
    } else if turn > 1.0 {
        turn - 1.0
    } else {
        turn
    };
    if turn * 6.0 < 1.0 {
        low + (high - low) * 6.0 * turn
    } else if turn * 2.0 < 1.0 {
        high
    } else if turn * 3.0 < 2.0 {
        low + (high - low) * 6.0 * (2.0 / 3.0 - turn)
    } else {
        low
    }
}

fn to_rgb(hsl: u32) -> u32 {
    let [hue, saturation, lightness] = channels(hsl);
    if saturation <= 0.0 {
        return packed([lightness; 3]);
    }
    let high = if lightness < 0.5 { lightness * (1.0 + saturation) } else { lightness + saturation - lightness * saturation };
    let low = 2.0 * lightness - high;
    packed([1.0 / 3.0, 0.0, -1.0 / 3.0].map(|shift| channel(low, high, hue + shift)))
}

pub fn button(background: u32) -> u32 {
    let hsl = to_hsl(background);
    let lightness = 255 - (255 - (hsl & 255)) / 2;
    to_rgb(lightness | (hsl & 0xff_ff00))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_way_to_hsl_and_back() {
        for color in [0x00_0000, 0xff_ffff, 0xff_0000, 0x00_ff00, 0x00_00ff, 0x80_8080] {
            let back = channels(to_rgb(to_hsl(color)));
            assert!(channels(color).iter().zip(back).all(|(a, b)| (a - b).abs() < 0.02), "{color:06x}");
        }
    }

    #[test]
    fn a_button_is_halfway_to_white() {
        assert_eq!(button(0x80_8080), 0xc0_c0c0);
        assert_eq!(button(0xff_ffff), 0xff_ffff);
    }
}
