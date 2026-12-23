//! Colours.

use serde::{Deserialize, Serialize};

/// A colour: `Color::RED`, `Color::rgb(255, 128, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Color(u32);

impl Color {
    const NAMED: [(&'static str, Self); 10] = [
        ("black", Self::BLACK),
        ("white", Self::WHITE),
        ("red", Self::RED),
        ("orange", Self::ORANGE),
        ("yellow", Self::YELLOW),
        ("green", Self::GREEN),
        ("blue", Self::BLUE),
        ("purple", Self::PURPLE),
        ("pink", Self::PINK),
        ("grey", Self::GREY),
    ];

    /// The colour with this name in English, or with this code: `Color::named("#ff8000")`.
    pub fn named(text: &str) -> Option<Self> {
        let known = Self::NAMED.iter().find(|(name, _)| name.eq_ignore_ascii_case(text)).map(|(_, color)| *color);
        known.or_else(|| {
            let code = text.strip_prefix('#').unwrap_or(text);
            let is_code = code.len() == 6 && code.bytes().all(|digit| digit.is_ascii_hexdigit());
            u32::from_str_radix(code, 16).ok().filter(|_| is_code).map(Self)
        })
    }

    /// Black.
    pub const BLACK: Self = Self(0);
    /// White.
    pub const WHITE: Self = Self(0xFF_FFFF);
    /// Red.
    pub const RED: Self = Self(0xCC_0000);
    /// Orange.
    pub const ORANGE: Self = Self(0xE6_7300);
    /// Yellow.
    pub const YELLOW: Self = Self(0xE6_B800);
    /// Green.
    pub const GREEN: Self = Self(0x00_8000);
    /// Blue.
    pub const BLUE: Self = Self(0x00_55CC);
    /// Purple.
    pub const PURPLE: Self = Self(0x77_22AA);
    /// Pink.
    pub const PINK: Self = Self(0xDD_4499);
    /// Grey.
    pub const GREY: Self = Self(0x77_7777);

    /// A colour by its amount of red, green and blue, each from 0 to 255.
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self(((red as u32) << 16) | ((green as u32) << 8) | blue as u32)
    }

    #[doc(hidden)]
    pub const fn of(number: u32) -> Self {
        Self(number & 0xFF_FFFF)
    }

    #[doc(hidden)]
    pub const fn number(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_read_by_its_name_or_its_code() {
        assert_eq!(
            (Color::named("Red"), Color::named("#ff8000"), Color::named("FF8000")),
            (Some(Color::RED), Some(Color(0xFF_8000)), Some(Color(0xFF_8000)))
        );
        assert_eq!((Color::named("reddish"), Color::named("#ff80"), Color::named("+f8000")), (None, None, None));
    }
}
