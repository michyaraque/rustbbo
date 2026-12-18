use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AvatarEffect {
    pub kind: i32,
    pub sub_kind: i32,
    pub duration: i32,
    pub inactive_in_inventory: i32,
    pub seconds_left_if_active: i32,
    pub permanent: bool,
}

impl AvatarEffect {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            kind: r.int()?,
            sub_kind: r.int()?,
            duration: r.int()?,
            inactive_in_inventory: r.int()?,
            seconds_left_if_active: r.int()?,
            permanent: r.bool()?,
        })
    }
}

pub fn parse_avatar_effects(r: &mut Reader) -> WireResult<Vec<AvatarEffect>> {
    (0..r.int()?.max(0)).map(|_| AvatarEffect::parse(r)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AvatarEffectAdded {
    pub kind: i32,
    pub sub_kind: i32,
    pub duration: i32,
    pub permanent: bool,
}

impl AvatarEffectAdded {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { kind: r.int()?, sub_kind: r.int()?, duration: r.int()?, permanent: r.bool()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AvatarEffectActivated {
    pub kind: i32,
    pub duration: i32,
    pub permanent: bool,
}

impl AvatarEffectActivated {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { kind: r.int()?, duration: r.int()?, permanent: r.bool()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Writer;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn effect_inventory_entries_in_wire_order() {
        let b = body(|w| {
            w.int(2).int(12).int(0).int(3600).int(2).int(-1).bool(false);
            w.int(40).int(1).int(86400).int(0).int(500).bool(true);
        });
        let effects = parse_avatar_effects(&mut Reader::new(&b)).unwrap();
        assert_eq!(
            effects[0],
            AvatarEffect { kind: 12, sub_kind: 0, duration: 3600, inactive_in_inventory: 2, seconds_left_if_active: -1, permanent: false }
        );
        assert_eq!((effects[1].kind, effects[1].seconds_left_if_active, effects[1].permanent), (40, 500, true));
    }

    #[test]
    fn added_and_activated_effects() {
        let added = AvatarEffectAdded::parse(&mut Reader::new(&body(|w| {
            w.int(7).int(1).int(600).bool(false);
        })))
        .unwrap();
        assert_eq!(added, AvatarEffectAdded { kind: 7, sub_kind: 1, duration: 600, permanent: false });
        let activated = AvatarEffectActivated::parse(&mut Reader::new(&body(|w| {
            w.int(7).int(600).bool(true);
        })))
        .unwrap();
        assert_eq!(activated, AvatarEffectActivated { kind: 7, duration: 600, permanent: true });
    }
}
