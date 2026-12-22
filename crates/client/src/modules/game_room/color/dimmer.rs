use super::hsl::WHITE;
use crate::scene::room_tint::RoomTint;

const BACKGROUND_ONLY_EFFECT: i32 = 2;
const MIN_PARTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DimmerState {
    pub state: i32,
    pub preset: i32,
    pub effect: i32,
    pub color: u32,
    pub brightness: u8,
    pub lighting: bool,
}

fn int(part: Option<&str>) -> i32 {
    let s = part.unwrap_or("").trim_start();
    let end = s.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+')))).map_or(s.len(), |(i, _)| i);
    s[..end].parse().unwrap_or(0)
}

impl DimmerState {
    pub const REMOVED: Self = Self { state: 0, preset: 1, effect: 1, color: WHITE, brightness: 255, lighting: false };

    pub fn parse(data: &str) -> Option<Self> {
        let parts: Vec<&str> = data.split(',').collect();
        if parts.len() < MIN_PARTS {
            return None;
        }
        let state = int(parts.first().copied()) - 1;
        let hex = parts[3].get(1..).unwrap_or("");
        let digits = hex.find(|c: char| !c.is_ascii_hexdigit()).map_or(hex, |i| &hex[..i]);
        let mut color = u32::from_str_radix(digits, 16).unwrap_or(0);
        let mut brightness = int(parts.get(4).copied()).clamp(0, 255) as u8;
        if state == 0 {
            color = WHITE;
            brightness = 255;
        }
        let lighting = state > 0 && parts.get(5).is_some_and(|p| p.eq_ignore_ascii_case("true"));
        Some(Self { state, preset: int(parts.get(1).copied()), effect: int(parts.get(2).copied()), color, brightness, lighting })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DimmerWidget {
    dimmer: i32,
    effect: i32,
    color: u32,
    brightness: u8,
    lighting: bool,
}

impl Default for DimmerWidget {
    fn default() -> Self {
        Self { dimmer: 0, effect: 0, color: WHITE, brightness: 255, lighting: false }
    }
}

impl DimmerWidget {
    pub fn tint(&self) -> RoomTint {
        RoomTint {
            color: self.color,
            brightness: self.brightness,
            background_only: self.effect == BACKGROUND_ONLY_EFFECT,
            keeps_furni_lights: self.lighting,
        }
    }

    pub fn on_state(&mut self, id: i32, s: DimmerState) -> RoomTint {
        if s.state > 0 {
            self.dimmer = id;
        }
        if self.dimmer == id {
            self.effect = s.effect;
            self.color = s.color;
            self.brightness = s.brightness;
            self.lighting = s.lighting;
        }
        self.tint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimmer_data_parses_like_the_reference() {
        let on = DimmerState::parse("2,3,1,#FF8800,180,true").unwrap();
        assert_eq!((on.state, on.preset, on.effect, on.color, on.brightness, on.lighting), (1, 3, 1, 0xFF8800, 180, true));
        let off = DimmerState::parse("1,3,2,#FF8800,180,true").unwrap();
        assert_eq!((off.state, off.color, off.brightness, off.lighting), (0, WHITE, 255, false));
        assert_eq!(DimmerState::parse("2,3,1"), None);
    }

    #[test]
    fn the_widget_follows_the_dimmer_that_was_switched_on() {
        let tint = |color, brightness, background_only| RoomTint { color, brightness, background_only, keeps_furni_lights: false };
        let mut widget = DimmerWidget::default();
        let on = DimmerState::parse("2,1,2,#102030,100").unwrap();
        assert_eq!(widget.on_state(7, on), tint(0x102030, 100, true));
        let other = DimmerState::parse("1,1,1,#FFFFFF,255").unwrap();
        assert_eq!(widget.on_state(8, other), tint(0x102030, 100, true));
        assert_eq!(widget.on_state(7, DimmerState::REMOVED), tint(WHITE, 255, false));
    }
}
