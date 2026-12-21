pub const CHAT_KEY: i32 = 84;
pub const WASD: [i32; 4] = [87, 65, 83, 68];
pub const ARROWS: [i32; 4] = [38, 37, 40, 39];
pub const ROWS: [&[i32]; 5] = [
    &[49, 50, 51, 52, 53, 54, 55, 56, 57, 48],
    &[81, 87, 69, 82, 84, 89, 85, 73, 79, 80],
    &[65, 83, 68, 70, 71, 72, 74, 75, 76, 13],
    &[90, 88, 67, 86, 66, 78, 77, 38],
    &[32, 37, 40, 39],
];
const NAMED: [(i32, &str, &str); 6] =
    [(13, "enter", "Enter"), (32, "space", "Space"), (37, "left", "\u{2190}"), (38, "up", "\u{2191}"), (39, "right", "\u{2192}"), (40, "down", "\u{2193}")];

pub fn keys() -> impl Iterator<Item = i32> {
    ROWS.iter().flat_map(|row| row.iter().copied())
}

pub fn input_name(code: i32) -> Option<String> {
    if code == CHAT_KEY {
        return None;
    }
    if (65..=90).contains(&code) || (48..=57).contains(&code) {
        return char::from_u32(code as u32).map(|c| format!("key_{}", c.to_ascii_lowercase()));
    }
    NAMED.iter().find(|(c, _, _)| *c == code).map(|(_, name, _)| format!("key_{name}"))
}

pub fn label(code: i32) -> String {
    NAMED.iter().find(|(c, _, _)| *c == code).map_or_else(|| char::from_u32(code as u32).map(String::from).unwrap_or_default(), |(_, _, l)| l.to_string())
}

pub fn bound(code: i32) -> i32 {
    WASD.iter().position(|&k| k == code).map_or(code, |i| ARROWS[i])
}

pub fn units(code: i32) -> i32 {
    match code {
        32 => 5,
        13 => 2,
        _ => 1,
    }
}

pub fn arrow(code: i32) -> Option<usize> {
    (37..=40).contains(&code).then(|| [2, 1, 3, 0][(code - 37) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_name_their_inputs_like_the_reference() {
        assert_eq!(input_name(65).as_deref(), Some("key_a"));
        assert_eq!(input_name(48).as_deref(), Some("key_0"));
        assert_eq!(input_name(13).as_deref(), Some("key_enter"));
        assert_eq!(input_name(CHAT_KEY), None);
        assert_eq!(label(38), "\u{2191}");
        assert_eq!(label(81), "Q");
        assert_eq!(bound(65), 37);
        assert_eq!(bound(81), 81);
        assert_eq!(keys().count(), 42);
    }
}
