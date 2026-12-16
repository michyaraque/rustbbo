use ahash::AHashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AntiAlias {
    Normal,
    #[default]
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rendering {
    pub antialias: AntiAlias,
    pub sharpness: i16,
    pub thickness: i16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub face: Box<str>,
    pub size: u16,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Option<u32>,
    pub rendering: Rendering,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self { face: "Ubuntu".into(), size: 11, bold: false, italic: false, underline: false, color: None, rendering: Rendering::default() }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TextStyles {
    styles: AHashMap<Box<str>, TextStyle>,
}

fn color(value: &str) -> Option<u32> {
    let hex = value.trim().trim_start_matches('#').trim_start_matches("0x");
    u32::from_str_radix(hex, 16).ok().map(|c| c & 0xFF_FFFF)
}

impl TextStyles {
    pub fn parse(css: &str) -> Self {
        let mut styles = AHashMap::new();
        let mut rest = css;
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}').map(|c| open + c) else { break };
            let name = rest[..open].trim();
            let mut style = TextStyle::default();
            for decl in rest[open + 1..close].split(';') {
                let Some((key, value)) = decl.split_once(':') else { continue };
                let value = value.trim();
                match key.trim() {
                    "font-family" => style.face = value.into(),
                    "font-size" => style.size = value.parse().unwrap_or(style.size),
                    "font-weight" => style.bold = value == "bold",
                    "font-style" => style.italic = value == "italic",
                    "text-decoration" => style.underline = value == "underline",
                    "color" => style.color = color(value),
                    "anti-alias-type" if value == "normal" => style.rendering.antialias = AntiAlias::Normal,
                    "sharpness" => style.rendering.sharpness = value.parse().unwrap_or(0),
                    "thickness" => style.rendering.thickness = value.parse().unwrap_or(0),
                    _ => {}
                }
            }
            if !name.is_empty() {
                styles.insert(name.into(), style);
            }
            rest = &rest[close + 1..];
        }
        Self { styles }
    }

    pub fn get(&self, name: &str) -> Option<&TextStyle> {
        self.styles.get(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_blocks() {
        let s = TextStyles::parse(
            "u_bold {\n font-family: Ubuntu;\n font-size: 12;\n font-weight: bold;\n}\nwhite {\n\tfont-size: 11;\n    color: #ffffff;\n}",
        );
        assert_eq!(s.get("u_bold").unwrap(), &TextStyle { size: 12, bold: true, ..TextStyle::default() });
        assert_eq!(s.get("white").unwrap().color, Some(0xFFFFFF));
        assert!(s.get("missing").is_none());
    }

    #[test]
    fn parses_native_rendering() {
        let s = TextStyles::parse(
            "u_regular { font-family: Ubuntu; anti-alias-type: advanced; sharpness: 80; thickness: -15; }\nregular { font-family: Volter; anti-alias-type: normal; }",
        );
        let rendering = Rendering { antialias: AntiAlias::Advanced, sharpness: 80, thickness: -15 };
        assert_eq!(s.get("u_regular").unwrap().rendering, rendering);
        assert_eq!(s.get("regular").unwrap().rendering.antialias, AntiAlias::Normal);
    }
}
