use serde::{Deserialize, Serialize};

use crate::rooms::{FoundList, FoundRoom, LookIn, RoomList};

/// The navigator is about to look for rooms.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomSearch {
    /// What is written. It can be changed.
    pub words: String,
}

/// The navigator has found some rooms and is about to show them.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigatorResults {
    /// What was written.
    pub words: String,
    /// The rooms by their lists. Take out, order or change the ones you want.
    pub lists: Vec<FoundList>,
}

impl NavigatorResults {
    /// Leaves only the rooms that fit: `results.keep(|room| room.users < 50);`.
    pub fn keep(&mut self, mut fits: impl FnMut(&FoundRoom) -> bool) {
        for list in &mut self.lists {
            list.rooms.retain(&mut fits);
        }
    }
}

/// The rooms you asked for with `Navigator.ask(…)` or `Navigator.ask_list(…)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundRooms {
    /// The tab where they are.
    pub list: RoomList,
    /// Where the words were looked for.
    pub look_in: LookIn,
    /// The words you asked for.
    pub words: String,
    /// The rooms by their lists.
    pub lists: Vec<FoundList>,
}

impl FoundRooms {
    /// Every room, without its lists.
    pub fn rooms(&self) -> impl Iterator<Item = &FoundRoom> {
        self.lists.iter().flat_map(|list| &list.rooms)
    }
}
