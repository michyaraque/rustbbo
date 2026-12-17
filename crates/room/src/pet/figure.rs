pub const DEFAULT_COLOR: u32 = 0xFFFFFF;
const HEAD_ONLY: &str = "head";
const NOT_A_NUMBER: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetCustomPart {
    pub layer_id: i32,
    pub part_id: i32,
    pub palette_id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PetFigureData {
    pub type_id: Option<i32>,
    pub palette_id: Option<i32>,
    pub color: Option<u32>,
    pub head_only: bool,
    pub custom_parts: Vec<PetCustomPart>,
}

pub fn parse_int(text: &str, radix: u32) -> Option<i64> {
    let t = text.trim_start();
    let (negative, rest) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let end = rest.char_indices().find(|(_, c)| !c.is_digit(radix)).map_or(rest.len(), |(i, _)| i);
    let value = i64::from_str_radix(&rest[..end.min(15)], radix).ok()?;
    Some(if negative { -value } else { value })
}

fn int_or_nan(text: Option<&str>) -> i32 {
    parse_int(text.unwrap_or("0"), 10).map_or(NOT_A_NUMBER, |v| v as i32)
}

impl PetFigureData {
    pub fn parse(figure: &str) -> Self {
        let tokens: Vec<&str> = figure.split(' ').collect();
        let head_only = tokens.len() >= 4 && tokens[3] == HEAD_ONLY;
        let type_id = if tokens.is_empty() { Some(0) } else { parse_int(tokens[0], 10).map(|v| v as i32) };
        let palette_id = if tokens.len() >= 2 { parse_int(tokens[1], 10).map(|v| v as i32) } else { Some(0) };
        let color = if tokens.len() >= 3 { parse_int(tokens[2], 16).map(|v| v as u32) } else { Some(DEFAULT_COLOR) };
        let shift = head_only as usize;
        let start = 4 + shift;
        let mut custom_parts = Vec::new();
        if tokens.len() > start {
            let count = parse_int(tokens[3 + shift], 10).unwrap_or(0).max(0) as usize;
            let data = &tokens[start..(start + count * 3).min(tokens.len())];
            for chunk in data.chunks(3) {
                custom_parts.push(PetCustomPart {
                    layer_id: int_or_nan(chunk.first().copied()),
                    part_id: int_or_nan(chunk.get(1).copied()),
                    palette_id: int_or_nan(chunk.get(2).copied()),
                });
            }
        }
        Self { type_id, palette_id, color, head_only, custom_parts }
    }

    pub fn custom_part(&self, layer: usize) -> Option<&PetCustomPart> {
        self.custom_parts.iter().find(|p| p.layer_id >= 0 && p.layer_id as usize == layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figure_strings_follow_the_reference_layout() {
        let f = PetFigureData::parse("15 4 ffaa00 2 1 3 -1 4 5 6");
        assert_eq!((f.type_id, f.palette_id, f.color, f.head_only), (Some(15), Some(4), Some(0xFFAA00), false));
        assert_eq!(
            f.custom_parts,
            vec![PetCustomPart { layer_id: 1, part_id: 3, palette_id: -1 }, PetCustomPart { layer_id: 4, part_id: 5, palette_id: 6 }]
        );
        let head = PetFigureData::parse("0 2 FFFFFF head 1 2 7 9");
        assert!(head.head_only);
        assert_eq!(head.custom_parts, vec![PetCustomPart { layer_id: 2, part_id: 7, palette_id: 9 }]);
        let short = PetFigureData::parse("3");
        assert_eq!((short.type_id, short.palette_id, short.color), (Some(3), Some(0), Some(DEFAULT_COLOR)));
        assert_eq!(PetFigureData::parse("x 1 zz").color, None);
        assert_eq!(head.custom_part(2).map(|p| p.part_id), Some(7));
    }
}
