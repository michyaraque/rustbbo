const COLORS: [(&str, u32); 8] = [
    ("purple", 0x90_3B62),
    ("blue", 0x3B_6290),
    ("green", 0x62_903B),
    ("yellow", 0xA2_A129),
    ("lilac", 0x69_3F8C),
    ("orange", 0xA5_6C25),
    ("turquoise", 0x28_9AA2),
    ("red", 0x9A_3031),
];

pub fn tint(name: &str) -> Option<u32> {
    if name.is_empty() {
        return None;
    }
    Some(COLORS.iter().find(|(color, _)| color.eq_ignore_ascii_case(name)).map_or(0, |(_, rgb)| *rgb))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_in_any_case_and_unknown_ones_are_black() {
        assert_eq!(tint("Purple"), Some(0x90_3B62));
        assert_eq!(tint("pink"), Some(0));
        assert_eq!(tint(""), None);
    }
}
