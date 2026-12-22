use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialRoomEffect {
    Rotate,
    Shake,
    Flip,
    Disco,
}

impl SpecialRoomEffect {
    pub fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        Ok(Self::from_wire(r.int()?))
    }

    fn from_wire(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Rotate),
            1 => Some(Self::Shake),
            2 => Some(Self::Flip),
            3 => Some(Self::Disco),
            _ => None,
        }
    }
}
