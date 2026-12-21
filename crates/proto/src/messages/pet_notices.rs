use super::{PetData, PetFigure};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetReceived {
    pub bought_as_gift: bool,
    pub pet: PetData,
}

impl PetReceived {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { bought_as_gift: r.bool()?, pet: PetData::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.bought_as_gift);
        self.pet.write(w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetLevelNotification {
    pub pet_id: i32,
    pub name: String,
    pub level: i32,
    pub figure: PetFigure,
}

impl PetLevelNotification {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { pet_id: r.int()?, name: r.string()?, level: r.int()?, figure: PetFigure::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).str(&self.name).int(self.level);
        self.figure.write(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round<T>(write: impl FnOnce(&mut Writer), parse: impl FnOnce(&mut Reader) -> WireResult<T>) -> T {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        write(&mut w);
        w.finish();
        let mut r = Reader::new(&buf[6..]);
        let value = parse(&mut r).unwrap();
        assert_eq!(r.remaining(), 0, "the whole message is read");
        value
    }

    #[test]
    fn pet_notices_round_trip() {
        let figure = PetFigure { type_id: 1, palette_id: 2, color: "FFFFFF".into(), breed_id: 0, custom_parts: Vec::new() };
        let pet = PetData { id: 5, name: "Biscuit".into(), figure: figure.clone(), level: 1, rarity_level: 0, room: None };
        let received = PetReceived { bought_as_gift: true, pet };
        assert_eq!(round(|w| received.write(w), PetReceived::parse), received);
        let level = PetLevelNotification { pet_id: 5, name: "Biscuit".into(), level: 4, figure };
        assert_eq!(round(|w| level.write(w), PetLevelNotification::parse), level);
    }
}
