use serde::{Deserialize, Serialize};

choices! {
    /// Who may enter a group.
    GroupDoor {
        /// Anybody.
        Open,
        /// Those its administrators accept.
        OnRequest,
        /// Nobody.
        Closed,
    }
}

starts_as!(GroupDoor::Open);

choices! {
    /// What somebody is in a group.
    GroupRole {
        /// They are not in it.
        Outsider,
        /// They asked to enter and wait.
        Waiting,
        /// A member.
        Member,
        /// An administrator.
        Admin,
        /// The owner.
        Owner,
        /// They may not enter.
        Blocked,
        /// They have been invited.
        Invited,
    }
}

starts_as!(GroupRole::Outsider);

/// A group of the list of somebody.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupEntry {
    /// The number of the group.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// The code of its badge.
    pub badge: String,
    /// Whether it is the one they show.
    pub is_favourite: bool,
    /// The account number of its owner.
    pub owner: i32,
    /// Whether it has a forum.
    pub has_forum: bool,
}

/// The groups. The answers of the hotel arrive later as events.
#[plugin_macros::calls(Groups)]
pub trait GroupsHost {
    /// Asks the hotel for the groups you are in. They arrive at the event `my_groups`.
    #[needs(Groups)]
    #[while_drawing]
    fn ask_mine(&mut self);

    /// Asks the hotel about a group without opening it. It arrives at the event `group`.
    #[while_drawing]
    fn ask(&mut self, id: i32);

    /// Asks the hotel for a page of the members of a group. The first page is 0. They arrive at the event `group_members`.
    #[while_drawing]
    fn ask_members(&mut self, id: i32, page: u32);

    /// Asks the hotel for the members whose name has these letters. They arrive at the event `group_members`.
    #[while_drawing]
    fn find_members(&mut self, id: i32, name: &str);

    /// Enters a group, or asks to.
    #[needs(Groups)]
    fn join(&mut self, id: i32);

    /// Leaves a group.
    #[needs(Groups)]
    fn leave(&mut self, id: i32);

    /// Shows a group of yours on your avatar, or none.
    #[needs(Groups)]
    fn show_on_me(&mut self, id: Option<i32>);

    /// Opens the window of a group.
    fn open(&mut self, id: i32);

    /// Opens the forum of a group.
    fn open_forum(&mut self, id: i32);
}
