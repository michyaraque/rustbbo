pub(super) const GLYPH_HEIGHT: i32 = 9;
pub(super) const GLYPH_SPACING_X: i32 = -1;
pub(super) const ELLIPSIS: &str = "...";

#[derive(Debug, Clone, Copy)]
pub(super) struct Glyph {
    pub(super) source_x: i32,
    pub(super) width: i32,
}

pub(super) fn glyph(text: &str) -> Option<Glyph> {
    let (source_x, width) = match text {
        "0" => (0, 7),
        "1" => (8, 4),
        "2" => (13, 7),
        "3" => (21, 7),
        "4" => (29, 7),
        "5" => (37, 7),
        "6" => (45, 7),
        "7" => (53, 7),
        "8" => (61, 7),
        "9" => (69, 7),
        "/" => (77, 12),
        "..." => (90, 8),
        _ => return None,
    };
    Some(Glyph { source_x, width })
}

pub(super) fn glyphs(text: &str) -> Vec<Glyph> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix(ELLIPSIS) {
            out.extend(glyph(ELLIPSIS));
            rest = tail;
            continue;
        }
        let ch = rest.chars().next().map_or(1, char::len_utf8);
        out.extend(glyph(&rest[..ch]));
        rest = &rest[ch..];
    }
    out
}

pub(super) fn measure(text: &str) -> i32 {
    let g = glyphs(text);
    if g.is_empty() {
        return 0;
    }
    g.iter().map(|g| g.width).sum::<i32>() + GLYPH_SPACING_X * (g.len() as i32 - 1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub key: String,
    pub(super) parts: Vec<(String, i32)>,
    pub width: i32,
}

pub(super) fn plan(key: String, texts: &[&str]) -> Plan {
    let parts: Vec<(String, i32)> = texts.iter().filter(|t| !t.is_empty()).map(|t| (t.to_string(), measure(t))).collect();
    let width = if parts.is_empty() { 0 } else { parts.iter().map(|p| p.1).sum::<i32>() + GLYPH_SPACING_X * (parts.len() as i32 - 1) };
    Plan { key, parts, width }
}

pub fn render_plan(current: &str, max: &str, available: i32) -> Plan {
    let available = available.max(0);
    let full = plan(format!("full:{current}/{max}"), &[current, "/", max]);
    if full.width <= available {
        return full;
    }
    let only = plan(format!("current:{current}"), &[current]);
    if only.width <= available {
        return only;
    }
    for n in (1..=current.len()).rev() {
        let prefix = &current[..n];
        let p = plan(format!("truncated:{prefix}..."), &[prefix, ELLIPSIS]);
        if p.width <= available {
            return p;
        }
    }
    let dots = plan("truncated:...".into(), &[ELLIPSIS]);
    if dots.width <= available { dots } else { Plan { key: "empty".into(), parts: Vec::new(), width: 0 } }
}
