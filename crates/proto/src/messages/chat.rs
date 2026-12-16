use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub index: i32,
    pub text: String,
    pub gesture: i32,
    pub style: i32,
}

impl Chat {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { index: r.int()?, text: r.string()?, gesture: r.int()?, style: r.int()? })
    }
}
