use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
    pub persisted_message_user: bool,
    pub vip_member: bool,
    pub pocket_user: bool,
    pub relationship_status: i16,
}

impl Friend {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, name, gender, online, following_allowed) = (r.int()?, r.string()?, r.int()?, r.bool()?, r.bool()?);
        let (figure, category, motto) = (r.string()?, r.int()?, r.string()?);
        let real_name = r.string()?;
        r.str()?;
        let (persisted_message_user, vip_member, pocket_user, relationship_status) = (r.bool()?, r.bool()?, r.bool()?, r.short()?);
        Ok(Self {
            id,
            name,
            gender,
            online,
            following_allowed,
            figure,
            category,
            motto,
            real_name,
            persisted_message_user,
            vip_member,
            pocket_user,
            relationship_status,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name).int(self.gender).bool(self.online).bool(self.following_allowed);
        w.str(&self.figure).int(self.category).str(&self.motto).str(&self.real_name).str("");
        w.bool(self.persisted_message_user).bool(self.vip_member).bool(self.pocket_user).short(self.relationship_status);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendListFragment {
    pub total: i32,
    pub index: i32,
    pub friends: Vec<Friend>,
}

impl FriendListFragment {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.total).int(self.index).int(self.friends.len() as i32);
        for f in &self.friends {
            f.write(w);
        }
    }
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

impl FriendChange {
    pub fn write(&self, w: &mut Writer) {
        match self {
            FriendChange::Removed(id) => {
                w.int(-1).int(*id);
            }
            FriendChange::Updated(f) => {
                w.int(0);
                f.write(w);
            }
            FriendChange::Added(f) => {
                w.int(1);
                f.write(w);
            }
        }
    }
}

pub fn write_friend_update(w: &mut Writer, changes: &[FriendChange]) {
    w.int(0).int(changes.len() as i32);
    for c in changes {
        c.write(w);
    }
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
