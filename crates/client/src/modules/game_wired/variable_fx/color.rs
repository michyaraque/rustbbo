use proto::messages::fx_extra;

use super::ids::ColorType;

pub const RED_TO_GREEN_BANDS: [u32; 3] = [15672088, 16554256, 904478];
const LEVELLING_START_HUE: f64 = 115.0;
const LEVELLING_END_HUE: f64 = 360.0;
const LEVELLING_SATURATION: f64 = 0.85;
const LEVELLING_VALUE: f64 = 0.8;

pub type Extra = [(String, String)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaintColor {
    pub rgb: u32,
    pub metallic: bool,
    pub band: Option<i32>,
    pub snap: bool,
}

pub fn parse_number(text: Option<&str>) -> Option<f64> {
    let Some(text) = text.map(str::trim) else { return Some(0.0) };
    if text.is_empty() {
        return Some(0.0);
    }
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub fn parse_bool(text: Option<&str>) -> Option<bool> {
    match text.map(str::to_lowercase).as_deref() {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}

pub fn parse_color(text: Option<&str>) -> Option<u32> {
    let t = text?.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    let t = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    (t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(t, 16).ok()).flatten()
}

pub fn js_int(value: f64) -> i32 {
    if value.is_finite() { (value.trunc() as i64) as i32 } else { 0 }
}

pub fn paint_color(color: ColorType, extra: &Extra) -> PaintColor {
    let metallic = parse_bool(fx_extra(extra, "metallic")).unwrap_or(color.is_metallic());
    let rgb = parse_color(fx_extra(extra, "color")).unwrap_or(color.rgb());
    PaintColor { rgb, metallic, band: None, snap: false }
}

pub fn red_to_green_band(progress: f64) -> (i32, u32) {
    let t = if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.0 };
    let index = if t < 1.0 / 3.0 {
        0
    } else if t < 2.0 / 3.0 {
        1
    } else {
        2
    };
    (index, RED_TO_GREEN_BANDS[index as usize])
}

pub fn target_paint_color(color: ColorType, extra: &Extra, progress: f64, status_extra: &Extra) -> PaintColor {
    match color {
        ColorType::DynamicRedToGreen => {
            let (index, rgb) = red_to_green_band(progress);
            PaintColor { rgb, metallic: false, band: Some(index), snap: false }
        }
        ColorType::DynamicLevelling => PaintColor { rgb: levelling_rgb(status_extra), metallic: false, band: None, snap: true },
        ColorType::DynamicDelegated | ColorType::DynamicTeamColor => PaintColor {
            rgb: parse_color(fx_extra(status_extra, "delegated_color")).unwrap_or(color.rgb()),
            metallic: false,
            band: None,
            snap: true,
        },
        _ => paint_color(color, extra),
    }
}

pub fn band_rgb(color: ColorType, band: i32) -> Option<u32> {
    (color == ColorType::DynamicRedToGreen).then(|| RED_TO_GREEN_BANDS[band.clamp(0, 2) as usize])
}

fn levelling_rgb(extra: &Extra) -> u32 {
    let max = parse_number(fx_extra(extra, "max_level")).map_or(0, js_int);
    let maxed = fx_extra(extra, "is_maxed").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    if max <= 1 {
        let hue = if maxed { LEVELLING_END_HUE } else { LEVELLING_START_HUE };
        return rgb_from_hsv(hue, LEVELLING_SATURATION, LEVELLING_VALUE);
    }
    let current = parse_number(fx_extra(extra, "current_level")).map_or(0, js_int);
    let t = ((current - 1) as f64 / (max - 1) as f64).clamp(0.0, 1.0);
    rgb_from_hsv(LEVELLING_START_HUE + (LEVELLING_END_HUE - LEVELLING_START_HUE) * t, LEVELLING_SATURATION, LEVELLING_VALUE)
}

fn hue_section(h: f64, c: f64, x: f64) -> [f64; 3] {
    if h < 1.0 {
        [c, x, 0.0]
    } else if h < 2.0 {
        [x, c, 0.0]
    } else if h < 3.0 {
        [0.0, c, x]
    } else if h < 4.0 {
        [0.0, x, c]
    } else if h < 5.0 {
        [x, 0.0, c]
    } else {
        [c, 0.0, x]
    }
}

fn to_byte(v: f64) -> u32 {
    (v * 255.0).floor().clamp(0.0, 255.0) as u32
}

pub fn rgb_from_hsv(hue: f64, saturation: f64, value: f64) -> u32 {
    let h = hue.rem_euclid(360.0);
    let c = value * saturation;
    let s = h / 60.0;
    let x = c * (1.0 - ((s % 2.0) - 1.0).abs());
    let m = value - c;
    let f = hue_section(s, c, x);
    (to_byte(f[0] + m) << 16) | (to_byte(f[1] + m) << 8) | to_byte(f[2] + m)
}

pub fn scale_value_in_hsv(rgb: u32, factor: f64) -> u32 {
    let r = ((rgb >> 16) & 255) as f64 / 255.0;
    let g = ((rgb >> 8) & 255) as f64 / 255.0;
    let b = (rgb & 255) as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    let value = (max * factor).clamp(0.0, 1.0);
    rgb_from_hsv(hue.rem_euclid(360.0), saturation, value)
}

pub fn format_rgb(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0xFF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn extra_color_and_metallic_override_the_type() {
        let c = paint_color(ColorType::Gold, &extra(&[("color", "#3C5B92"), ("metallic", "false")]));
        assert_eq!((c.rgb, c.metallic), (0x3C5B92, false));
        assert!(paint_color(ColorType::Gold, &[]).metallic);
        assert_eq!(parse_color(Some("0xzz0000")), None);
    }

    #[test]
    fn red_to_green_bands_by_thirds() {
        assert_eq!(red_to_green_band(0.2), (0, 15672088));
        assert_eq!(red_to_green_band(0.5).0, 1);
        assert_eq!(red_to_green_band(1.0).0, 2);
    }

    #[test]
    fn levelling_hue_runs_from_green_to_red() {
        let start = target_paint_color(ColorType::DynamicLevelling, &[], 0.0, &extra(&[("max_level", "25"), ("current_level", "1")]));
        assert_eq!(start.rgb, rgb_from_hsv(115.0, 0.85, 0.8));
        assert!(start.snap);
        assert_eq!(rgb_from_hsv(0.0, 1.0, 1.0), 0xFF0000);
    }

    #[test]
    fn stripe_color_halves_the_value() {
        assert_eq!(scale_value_in_hsv(0xFF0000, 0.5), 0x7F0000);
        assert_eq!(format_rgb(0x0a0b0c), "#0a0b0c");
    }
}
