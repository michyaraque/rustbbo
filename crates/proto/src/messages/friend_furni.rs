use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockSide {
    Owner,
    Friend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FriendFurniStartConfirmation {
    pub furni_id: i32,
    pub side: LockSide,
}

impl FriendFurniStartConfirmation {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, side: if r.bool()? { LockSide::Owner } else { LockSide::Friend } })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).bool(self.side == LockSide::Owner);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FriendFurniConfirmLock {
    pub furni_id: i32,
    pub confirmed: bool,
}

impl FriendFurniConfirmLock {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, confirmed: r.bool()? })
    }
}

impl Outgoing for FriendFurniConfirmLock {
    const NAME: &'static str = "FriendFurniConfirmLock";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).bool(self.confirmed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 0);
        write(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn confirmations_tell_the_owner_from_the_friend() {
        for (side, flag) in [(LockSide::Owner, 1), (LockSide::Friend, 0)] {
            let start = FriendFurniStartConfirmation { furni_id: 12, side };
            let data = bytes(|w| start.write(w));
            assert_eq!(data, [0, 0, 0, 12, flag]);
            assert_eq!(FriendFurniStartConfirmation::parse(&mut Reader::new(&data)).unwrap(), start);
        }
    }

    #[test]
    fn answers_carry_the_furni_and_the_decision() {
        let answer = FriendFurniConfirmLock { furni_id: 12, confirmed: true };
        let data = bytes(|w| answer.write(w));
        assert_eq!(data, [0, 0, 0, 12, 1]);
        assert_eq!(FriendFurniConfirmLock::parse(&mut Reader::new(&data)).unwrap(), answer);
    }
}
