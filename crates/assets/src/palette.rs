use serde_json::Value;

const ENTRIES: usize = 256;
const DEFAULT_COLOR: u32 = 0xFFFFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub id: Box<str>,
    pub source: Box<str>,
    pub colors: Box<[u32]>,
    pub primary: u32,
    pub secondary: u32,
    pub breed: i32,
    pub color_tag: i32,
    pub tags: Vec<Box<str>>,
    pub master: bool,
}

fn leading_hex(text: &str) -> Option<u32> {
    let end = text.bytes().take_while(u8::is_ascii_hexdigit).count();
    u32::from_str_radix(&text[..end.min(8)], 16).ok()
}

fn leading_int(text: &str) -> Option<i32> {
    let t = text.trim_start();
    let (sign, digits) = match t.as_bytes().first() {
        Some(b'-') => (-1, &t[1..]),
        Some(b'+') => (1, &t[1..]),
        _ => (1, t),
    };
    let end = digits.bytes().take_while(u8::is_ascii_digit).count();
    digits[..end].parse::<i32>().ok().map(|n| n * sign)
}

fn attribute(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

impl Palette {
    pub fn colorize(&self, straight_rgba: &mut [u8]) {
        for px in straight_rgba.as_chunks_mut::<4>().0 {
            let c = self.colors[px[1] as usize];
            px[0] = (c >> 16) as u8;
            px[1] = (c >> 8) as u8;
            px[2] = c as u8;
        }
    }

    pub fn tag_name(&self) -> &'static str {
        usize::try_from(self.color_tag).ok().and_then(|i| COLOR_TAGS.get(i)).copied().unwrap_or("")
    }
}

pub const COLOR_TAGS: [&str; 19] = [
    "Null",
    "Black",
    "White",
    "Grey",
    "Red",
    "Orange",
    "Pink",
    "Green",
    "Lime",
    "Blue",
    "Light-Blue",
    "Dark-Blue",
    "Yellow",
    "Brown",
    "Dark-Brown",
    "Beige",
    "Cyan",
    "Purple",
    "Gold",
];

pub fn parse_palettes(definitions: Option<&Value>, bytes: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<Palette> {
    let Some(Value::Object(map)) = definitions else { return Vec::new() };
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort_by_key(|k| (k.parse::<u32>().ok().unwrap_or(u32::MAX), k.as_str()));
    let mut out: Vec<Palette> = Vec::new();
    for key in keys {
        let def = &map[key];
        let id = attribute(def.get("id")).unwrap_or_else(|| key.clone());
        let source = attribute(def.get("source")).unwrap_or_default();
        if id.is_empty() || source.is_empty() || out.iter().any(|p| *p.id == *id) {
            continue;
        }
        let Some(raw) = bytes(&source) else { continue };
        let mut colors: Vec<u32> = raw.as_chunks::<3>().0.iter().map(|c| (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).collect();
        colors.resize(colors.len().max(ENTRIES), 0);
        let mut primary = DEFAULT_COLOR;
        let mut secondary = DEFAULT_COLOR;
        if let Some(c) = attribute(def.get("color1")).filter(|c| !c.is_empty()) {
            primary = leading_hex(&c).unwrap_or(0);
            secondary = primary;
        }
        if let Some(c) = attribute(def.get("color2")).filter(|c| !c.is_empty()) {
            secondary = leading_hex(&c).unwrap_or(0);
        }
        let tags = match def.get("tags") {
            Some(Value::Array(list)) => list.iter().filter_map(|t| attribute(Some(t))).map(Into::into).collect(),
            _ => Vec::new(),
        };
        out.push(Palette {
            id: id.into(),
            source: source.into(),
            colors: colors.into_boxed_slice(),
            primary: primary & DEFAULT_COLOR,
            secondary: secondary & DEFAULT_COLOR,
            breed: attribute(def.get("breed")).and_then(|b| leading_int(&b)).unwrap_or(0),
            color_tag: attribute(def.get("colorTag")).and_then(|t| leading_int(&t)).unwrap_or(-1),
            tags,
            master: def.get("master") == Some(&Value::Bool(true)),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_map_the_green_channel_and_keep_alpha() {
        let defs = serde_json::json!({
            "1": {"id": 1, "source": "palette_1", "color1": "AABBCC", "color2": "112233", "breed": 3, "colorTag": 4, "tags": ["body"], "master": true},
            "0": {"id": 0, "source": "palette_0"},
            "2": {"id": 2, "source": "missing"}
        });
        let palettes = parse_palettes(Some(&defs), |name| match name {
            "palette_0" => Some(vec![0, 0, 0, 10, 20, 30]),
            "palette_1" => Some(vec![0; 768]),
            _ => None,
        });
        assert_eq!(palettes.len(), 2);
        let p = &palettes[0];
        assert_eq!(&*p.source, "palette_0");
        assert_eq!((&*p.id, p.primary, p.secondary, p.colors.len()), ("0", 0xFFFFFF, 0xFFFFFF, 256));
        let q = &palettes[1];
        assert_eq!((q.primary, q.secondary, q.breed, q.color_tag, q.master, q.tag_name()), (0xAABBCC, 0x112233, 3, 4, true, "Red"));
        assert_eq!(q.tags, vec![Box::from("body")]);
        let mut px = [200, 1, 50, 128, 9, 2, 9, 0];
        p.colorize(&mut px);
        assert_eq!(px, [10, 20, 30, 128, 0, 0, 0, 0]);
    }
}
