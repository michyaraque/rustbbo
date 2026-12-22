use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const LINKED: i16 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelinkTeleport {
    pub source_id: i32,
    pub target_id: i32,
}

impl RelinkTeleport {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { source_id: r.int()?, target_id: r.int()? })
    }
}

impl Outgoing for RelinkTeleport {
    const NAME: &'static str = "RelinkTeleport";

    fn write(&self, w: &mut Writer) {
        w.int(self.source_id).int(self.target_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeleportRelinkResult {
    Linked,
    Failed,
}

impl TeleportRelinkResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(if r.short()? == LINKED { Self::Linked } else { Self::Failed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_zero_code_means_success() {
        assert_eq!(TeleportRelinkResult::parse(&mut Reader::new(&[0, 0])).unwrap(), TeleportRelinkResult::Linked);
        assert_eq!(TeleportRelinkResult::parse(&mut Reader::new(&[0, 2])).unwrap(), TeleportRelinkResult::Failed);
        assert!(TeleportRelinkResult::parse(&mut Reader::new(&[0])).is_err());
    }
}
