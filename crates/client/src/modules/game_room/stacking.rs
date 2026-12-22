use assets::gamedata::Variables;

const BLOCKED_BIT: &str = "room.stacking_blocked_mask_bit";
const DEFAULT_BLOCKED_BIT: u32 = 14;
const LAST_BIT: u32 = 15;
const NOT_ROOM_TILE: i16 = -1;
const HEIGHT_UNITS: f64 = 256.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackingBits {
    blocked: i32,
}

impl Default for StackingBits {
    fn default() -> Self {
        Self::with_bit(DEFAULT_BLOCKED_BIT)
    }
}

impl StackingBits {
    fn with_bit(bit: u32) -> Self {
        Self { blocked: 1 << bit }
    }

    pub fn of(variables: &Variables) -> Self {
        variables
            .get(BLOCKED_BIT)
            .and_then(|bit| bit.trim().parse().ok())
            .filter(|bit| *bit <= LAST_BIT)
            .map_or_else(Self::default, Self::with_bit)
    }

    pub fn is_room(self, raw: i16) -> bool {
        raw != NOT_ROOM_TILE
    }

    pub fn is_free(self, raw: i16) -> bool {
        self.is_room(raw) && i32::from(raw) & self.blocked == 0
    }

    pub fn height(self, raw: i16) -> f64 {
        if self.is_room(raw) { f64::from(i32::from(raw) & (self.blocked - 1)) / HEIGHT_UNITS } else { -1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_TILES: i16 = 512;

    #[test]
    fn the_blocked_bit_comes_from_the_variables() {
        let bits = StackingBits::of(&Variables::parse("room.stacking_blocked_mask_bit=15"));
        let blocked = i16::MIN | TWO_TILES;
        assert!(bits.is_free(TWO_TILES) && bits.is_room(blocked) && !bits.is_free(blocked));
        assert_eq!((bits.height(blocked), bits.height(0x4000), bits.height(NOT_ROOM_TILE)), (2.0, 64.0, -1.0));
    }

    #[test]
    fn without_the_variable_the_bit_fourteen_blocks() {
        let bits = StackingBits::of(&Variables::parse("room.stacking_blocked_mask_bit=99"));
        assert_eq!(bits, StackingBits::default());
        assert!(!bits.is_free(0x4000 | TWO_TILES) && !bits.is_free(NOT_ROOM_TILE));
        assert_eq!(bits.height(0x4000 | TWO_TILES), 2.0);
    }
}
