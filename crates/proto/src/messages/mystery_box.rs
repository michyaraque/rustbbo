use super::{Outgoing, ProductKind};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MysteryBoxKeys {
    pub box_color: String,
    pub key_color: String,
}

impl MysteryBoxKeys {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { box_color: r.string()?, key_color: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.box_color).str(&self.key_color);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GotMysteryBoxPrize {
    pub kind: ProductKind,
    pub class_id: i32,
}

impl GotMysteryBoxPrize {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { kind: ProductKind::parse(&r.str()?), class_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(self.kind.code()).int(self.class_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MysteryBoxWaitingCanceled {
    pub owner_id: i32,
}

impl MysteryBoxWaitingCanceled {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { owner_id: r.int()? })
    }
}

impl Outgoing for MysteryBoxWaitingCanceled {
    const NAME: &'static str = "MysteryBoxWaitingCanceled";

    fn write(&self, w: &mut Writer) {
        w.int(self.owner_id);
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
    fn mystery_box_messages_round_trip() {
        let keys = MysteryBoxKeys { box_color: "purple".into(), key_color: "red".into() };
        assert_eq!(round(|w| keys.write(w), MysteryBoxKeys::parse), keys);
        let prize = GotMysteryBoxPrize { kind: ProductKind::Wall, class_id: 4001 };
        assert_eq!(round(|w| prize.write(w), GotMysteryBoxPrize::parse), prize);
        let canceled = MysteryBoxWaitingCanceled { owner_id: 2 };
        assert_eq!(round(|w| canceled.write(w), MysteryBoxWaitingCanceled::parse), canceled);
    }
}
