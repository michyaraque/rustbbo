use super::super::form::ControlId;

pub const DEFAULT_COLOR: u32 = 9_115_929;

pub struct Swatch {
    pub tag: &'static str,
    pub text_color: u32,
    pub shown_color: u32,
}

const fn swatch(tag: &'static str, text_color: u32, shown_color: u32) -> Swatch {
    Swatch { tag, text_color, shown_color }
}

pub const SWATCHES: [Swatch; 8] = [
    swatch("red", 9_115_929, 10_239_036),
    swatch("orange", 10_238_720, 11_229_215),
    swatch("yellow", 7_297_792, 8_746_022),
    swatch("green", 32_768, 2_528_038),
    swatch("cyan", 32_639, 2_527_890),
    swatch("blue", 19_609, 2_516_904),
    swatch("purple", 4_980_812, 6_760_039),
    swatch("pink", 10_228_827, 11_220_852),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Bold,
    Italic,
    Underline,
    Color,
    Align,
    Placeholder,
    Swatch(usize),
}

const FIRST_SWATCH: i32 = 6;

impl Tool {
    pub fn code(self) -> i32 {
        match self {
            Self::Bold => 0,
            Self::Italic => 1,
            Self::Underline => 2,
            Self::Color => 3,
            Self::Align => 4,
            Self::Placeholder => 5,
            Self::Swatch(index) => FIRST_SWATCH + index as i32,
        }
    }

    pub fn of(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::Bold,
            1 => Self::Italic,
            2 => Self::Underline,
            3 => Self::Color,
            4 => Self::Align,
            5 => Self::Placeholder,
            _ => Self::Swatch(usize::try_from(code - FIRST_SWATCH).ok().filter(|i| *i < SWATCHES.len())?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Palette {
    #[default]
    Closed,
    Open,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolbar {
    pub area: ControlId,
    pub placeholders: ControlId,
    pub color: u32,
    pub palette: Palette,
}

impl Toolbar {
    pub fn new(area: ControlId, placeholders: ControlId) -> Self {
        Self { area, placeholders, color: DEFAULT_COLOR, palette: Palette::Closed }
    }

    pub fn toggle_palette(&mut self) {
        self.palette = if self.palette == Palette::Open { Palette::Closed } else { Palette::Open };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_round_trip_their_codes() {
        for code in 0..FIRST_SWATCH + SWATCHES.len() as i32 {
            assert_eq!(Tool::of(code).map(Tool::code), Some(code));
        }
        assert_eq!(Tool::of(FIRST_SWATCH + SWATCHES.len() as i32), None);
        assert_eq!(Tool::of(-1), None);
    }
}
