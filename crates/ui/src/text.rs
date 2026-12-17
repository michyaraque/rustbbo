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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EtchingPosition {
    pub dx: i32,
    pub dy: i32,
}

impl EtchingPosition {
    pub const BOTTOM: EtchingPosition = EtchingPosition { dx: 0, dy: 1 };

    pub fn parse(name: &str) -> Option<Self> {
        let (dx, dy) = match name {
            "top_left" | "top-left" => (-1, -1),
            "top" => (0, -1),
            "top_right" | "top-right" => (1, -1),
            "left" => (-1, 0),
            "right" => (1, 0),
            "bottom_left" | "bottom-left" => (-1, 1),
            "bottom" => (0, 1),
            "bottom_right" | "bottom-right" => (1, 1),
            _ => return None,
        };
        Some(Self { dx, dy })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub face: Box<str>,
    pub size: u16,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub kerning: bool,
    pub color: Option<u32>,
    pub rendering: Rendering,
    pub etching_color: Option<u32>,
    pub etching_position: Option<EtchingPosition>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            face: "Ubuntu".into(),
            size: 11,
            bold: false,
            italic: false,
            underline: false,
            kerning: false,
            color: None,
            rendering: Rendering::default(),
            etching_color: None,
            etching_position: None,
        }
    }
}

pub const REGULAR: &str = "regular";
const VOLTER_REGULAR: &str = REGULAR;
const UBUNTU_REGULAR: &str = "u_regular";
const ILLUMINA_REGULAR: &str = "il_regular";

pub fn theme_text_style(element_style: i32) -> Option<&'static str> {
    match element_style {
        0..=2 => Some(VOLTER_REGULAR),
        3..=7 | 10_000..=10_007 => Some(UBUNTU_REGULAR),
        100..=299 => Some(ILLUMINA_REGULAR),
        _ => None,
    }
}

#[derive(Debug, Clone, Default)]
pub struct TextStyles {
    styles: AHashMap<Box<str>, TextStyle>,
}

fn argb(value: &str) -> Option<u32> {
    let hex = value.trim().trim_start_matches('#').trim_start_matches("0x");
    u32::from_str_radix(hex, 16).ok()
}

fn color(value: &str) -> Option<u32> {
    argb(value).map(|c| c & 0xFF_FFFF)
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
                    "kerning" => style.kerning = value == "true",
                    "color" => style.color = color(value),
                    "anti-alias-type" if value == "normal" => style.rendering.antialias = AntiAlias::Normal,
                    "sharpness" => style.rendering.sharpness = value.parse().unwrap_or(0),
                    "thickness" => style.rendering.thickness = value.parse().unwrap_or(0),
                    "etching-color" => style.etching_color = argb(value),
                    "etching-position" => style.etching_position = EtchingPosition::parse(value),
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

    pub fn for_element(&self, element_style: i32) -> &TextStyle {
        static PLAIN: std::sync::LazyLock<TextStyle> = std::sync::LazyLock::new(TextStyle::default);
        theme_text_style(element_style).and_then(|n| self.get(n)).or_else(|| self.get(REGULAR)).unwrap_or(&PLAIN)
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

    #[test]
    fn element_styles_default_to_their_theme_text_style() {
        let s = TextStyles::parse(
            "regular { font-family: Volter; font-size: 9; }\nu_regular { font-family: Ubuntu; font-size: 12; }\nil_regular { font-family: Ubuntu; font-size: 11; etching-color: #b2ffffff; etching-position: bottom; }",
        );
        assert_eq!(&*s.for_element(0).face, "Volter");
        assert_eq!(s.for_element(2).size, 9);
        assert_eq!(s.for_element(3).size, 12);
        assert_eq!(s.for_element(10_007).size, 12);
        assert_eq!(s.for_element(150).etching_color, Some(0xB2FF_FFFF));
        assert_eq!(s.for_element(299).etching_position, Some(EtchingPosition::BOTTOM));
        assert_eq!(&*s.for_element(42).face, "Volter");
        assert_eq!(TextStyles::default().for_element(3), &TextStyle::default());
    }
}
