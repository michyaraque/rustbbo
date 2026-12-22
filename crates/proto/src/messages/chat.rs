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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandItemReceived {
    pub giver_index: i32,
    pub item: i32,
}

impl HandItemReceived {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { giver_index: r.int()?, item: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecialSystemChat {
    pub user_index: i32,
    pub kind: i32,
}

impl SpecialSystemChat {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_index: r.int()?, kind: r.int()? })
    }
}

pub fn parse_chat_tracking(r: &mut Reader) -> WireResult<i32> {
    Chat::parse(r)?;
    for _ in 0..r.int()? {
        r.str()?;
        r.str()?;
        r.bool()?;
    }
    r.int()
}

pub fn parse_style_ids(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

pub fn parse_style_change(r: &mut Reader) -> WireResult<(bool, i32)> {
    Ok((r.bool()?, r.int()?))
}
