use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    pub id: i32,
    pub name: String,
    pub gender: i32,
    pub online: bool,
    pub following_allowed: bool,
    pub figure: String,
    pub category: i32,
    pub motto: String,
    pub real_name: String,
}

impl Friend {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, name, gender, online, following_allowed) = (r.int()?, r.string()?, r.int()?, r.bool()?, r.bool()?);
        let (figure, category, motto) = (r.string()?, r.int()?, r.string()?);
        let real_name = r.string()?;
        r.str()?;
        r.bool()?;
        r.bool()?;
        r.bool()?;
        r.short()?;
        Ok(Self { id, name, gender, online, following_allowed, figure, category, motto, real_name })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendListFragment {
    pub total: i32,
    pub index: i32,
    pub friends: Vec<Friend>,
}

pub fn parse_friend_fragment(r: &mut Reader) -> WireResult<FriendListFragment> {
    let (total, index, count) = (r.int()?, r.int()?, r.int()?);
    let friends = (0..count.max(0)).map(|_| Friend::parse(r)).collect::<WireResult<_>>()?;
    Ok(FriendListFragment { total, index, friends })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendChange {
    Removed(i32),
    Updated(Friend),
    Added(Friend),
}

pub fn parse_friend_update(r: &mut Reader) -> WireResult<Vec<FriendChange>> {
    for _ in 0..r.int()?.max(0) {
        r.int()?;
        r.str()?;
    }
    let mut changes = Vec::new();
    for _ in 0..r.int()?.max(0) {
        changes.push(match r.int()? {
            -1 => FriendChange::Removed(r.int()?),
            0 => FriendChange::Updated(Friend::parse(r)?),
            _ => FriendChange::Added(Friend::parse(r)?),
        });
    }
    Ok(changes)
}
