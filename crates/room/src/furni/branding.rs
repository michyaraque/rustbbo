use proto::messages::StuffValues;

pub const BRANDED_IMAGE_TAG: &str = "branded_image";
const IMAGE_URL_KEY: &str = "imageUrl";
const OFFSET_KEYS: [&str; 3] = ["offsetX", "offsetY", "offsetZ"];
const NO_SCALE: &str = "noscale";
const FORCE_32: &str = "force32";
const SMALL_SIZE: i32 = 32;
const LARGE_SIZE: i32 = 64;
const ZOOMED_IN_SCALE: f64 = 64.0;
const HALF_SUFFIX: &str = "#half";

fn js_int(value: Option<&str>) -> Option<i32> {
    let s = value?.trim_start();
    let end = s.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+')))).map_or(s.len(), |(i, _)| i);
    s[..end].parse().ok()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Branding {
    url: Option<String>,
    half_key: String,
    offset: [i32; 3],
    image: Option<(u32, u32)>,
}

impl Branding {
    pub fn receive(&mut self, values: &StuffValues) -> bool {
        let mut changed = false;
        if let Some(url) = values.get(IMAGE_URL_KEY).map(|u| u.replacen("http:", "https:", 1))
            && self.url.as_deref() != Some(url.as_str())
        {
            self.half_key = format!("{url}{HALF_SUFFIX}");
            self.url = Some(url);
            self.image = None;
            changed = true;
        }
        for (slot, key) in self.offset.iter_mut().zip(OFFSET_KEYS) {
            if let Some(v) = js_int(values.get(key))
                && *slot != v
            {
                *slot = v;
                changed = true;
            }
        }
        changed
    }

    pub fn half_key(&self) -> &str {
        &self.half_key
    }

    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    pub fn wants_half(&self, size: i32) -> bool {
        self.url.as_deref().is_some_and(|u| !u.contains(NO_SCALE) && (size == SMALL_SIZE || u.contains(FORCE_32)))
    }

    pub fn set_image(&mut self, dims: Option<(u32, u32)>) -> bool {
        let dims = dims.filter(|&(w, h)| w > 1 || h > 1);
        if dims != self.image {
            self.image = dims;
            return true;
        }
        false
    }

    pub fn ready(&self) -> bool {
        self.url.is_some() && self.image.is_some()
    }

    pub fn offset(&self) -> [i32; 3] {
        self.offset
    }

    pub fn image_size(&self, size: i32) -> Option<(u32, u32)> {
        let (w, h) = self.image?;
        Some(if self.wants_half(size) { (w / 2, h / 2) } else { (w, h) })
    }

    pub fn directional_offset(&self, size: i32, direction: i32) -> Option<(f64, f64)> {
        let (w, h) = self.image?;
        let divisor = match size {
            LARGE_SIZE => 1.0,
            SMALL_SIZE => 2.0,
            _ => return None,
        };
        let (w, h) = (w as f64 / divisor, h as f64 / divisor);
        Some(match direction {
            1 => (0.0, -h),
            3 => (0.0, 0.0),
            5 => (-w, 0.0),
            7 => (-w, -h),
            4 => (-w / 2.0, -h / 2.0),
            _ => (0.0, 0.0),
        })
    }

    pub fn scaled(offset: i32, scale: i32) -> f64 {
        offset as f64 * scale as f64 / ZOOMED_IN_SCALE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> StuffValues {
        StuffValues::Map(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    #[test]
    fn image_url_is_forced_to_https_and_offsets_parse_leading_integers() {
        let mut b = Branding::default();
        assert!(b.receive(&map(&[("imageUrl", "http://example.test/bg.png"), ("offsetX", "12px"), ("offsetZ", "-3")])));
        assert_eq!((b.url(), b.offset()), (Some("https://example.test/bg.png"), [12, 0, -3]));
        assert!(!b.receive(&map(&[("imageUrl", "https://example.test/bg.png"), ("offsetY", "x")])));
    }

    #[test]
    fn background_offsets_follow_the_direction_and_size() {
        let mut b = Branding::default();
        b.receive(&map(&[("imageUrl", "https://example.test/a.png")]));
        assert!(!b.set_image(Some((1, 1))), "a 1x1 image is not a valid ad image");
        assert!(b.set_image(Some((101, 40))));
        assert_eq!(b.directional_offset(64, 5), Some((-101.0, 0.0)));
        assert_eq!(b.directional_offset(32, 4), Some((-25.25, -10.0)));
        assert_eq!(b.image_size(32), Some((50, 20)));
        assert_eq!(b.directional_offset(1, 4), None);
    }
}
