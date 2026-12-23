use serde::{Deserialize, Serialize};

use crate::api::{GroupDoor, GroupEntry, GroupRole};

/// Your groups, as an answer to `Groups.ask_mine()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyGroups {
    /// All of them.
    pub groups: Vec<GroupEntry>,
}

/// A group, as an answer to `Groups.ask(id)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    /// The number of the group.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// What it says about itself.
    pub description: String,
    /// The code of its badge.
    pub badge: String,
    /// The number of its room.
    pub room: i32,
    /// The name of its room.
    pub room_name: String,
    /// The name of its owner.
    pub owner: String,
    /// The day it was made, as the hotel writes it.
    pub created: String,
    /// How many members it has.
    pub members: u32,
    /// Who may enter.
    pub door: GroupDoor,
    /// What you are in it.
    pub my_role: GroupRole,
    /// Whether you show it on your avatar.
    pub is_favourite: bool,
    /// Whether it has a forum.
    pub has_forum: bool,
}

/// Somebody of a group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupMember {
    /// The number of their account.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// The code of their look.
    pub figure: String,
    /// What they are in the group.
    pub role: GroupRole,
    /// The day they entered, as the hotel writes it.
    pub since: String,
}

/// A page of the members of a group, as an answer to `Groups.ask_members(id, page)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupMembers {
    /// The number of the group.
    pub group: i32,
    /// Which page it is. The first one is 0.
    pub page: u32,
    /// How many pages there are.
    pub pages: u32,
    /// How many members there are in all the pages.
    pub total: u32,
    /// Those of this page.
    pub members: Vec<GroupMember>,
}

/// The forum of a group has been opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForumOpened {
    /// The number of the group.
    pub group: i32,
}
