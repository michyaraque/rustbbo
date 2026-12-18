use proto::messages::{BadgeSetting, GuildCreationInfo, GuildEditInfo, OwnedRoom};

pub const TYPE_REGULAR: i32 = 0;
pub const TYPE_EXCLUSIVE: i32 = 1;
pub const TYPE_PRIVATE: i32 = 2;
pub const RIGHTS_MEMBERS: i32 = 0;
pub const RIGHTS_ADMINS: i32 = 1;
pub const MAX_NAME_LENGTH: usize = 30;
pub const MAX_DESCRIPTION_LENGTH: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Identity = 1,
    Badge = 2,
    Colors = 3,
    Confirm = 4,
    Settings = 5,
}

impl Step {
    pub const ALL: [Step; 5] = [Step::Identity, Step::Badge, Step::Colors, Step::Confirm, Step::Settings];

    pub fn id(self) -> i32 {
        self as i32
    }

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    pub fn limited(id: i32) -> Self {
        Self::from_id(id.clamp(Step::Identity.id(), Step::Confirm.id())).unwrap_or(Step::Identity)
    }

    pub fn has_previous(self) -> bool {
        self != Self::limited(self.id() - 1)
    }

    pub fn has_next(self) -> bool {
        self != Self::limited(self.id() + 1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data {
    pub exists: bool,
    pub is_owner: bool,
    pub group_id: i32,
    pub name: String,
    pub description: String,
    pub base_room_id: i32,
    pub primary_color_id: i32,
    pub secondary_color_id: i32,
    pub kind: i32,
    pub rights_level: i32,
    pub badge: Vec<BadgeSetting>,
    pub badge_code: String,
    pub membership_count: i32,
    pub cost: i32,
    pub rooms: Vec<OwnedRoom>,
}

impl From<GuildCreationInfo> for Data {
    fn from(info: GuildCreationInfo) -> Self {
        Self {
            exists: false,
            is_owner: true,
            group_id: 0,
            name: String::new(),
            description: String::new(),
            base_room_id: 0,
            primary_color_id: 0,
            secondary_color_id: 0,
            kind: TYPE_REGULAR,
            rights_level: RIGHTS_MEMBERS,
            badge: info.badge,
            badge_code: String::new(),
            membership_count: 0,
            cost: info.cost,
            rooms: info.rooms,
        }
    }
}

impl From<GuildEditInfo> for Data {
    fn from(info: GuildEditInfo) -> Self {
        Self {
            exists: true,
            is_owner: info.is_owner,
            group_id: info.group_id,
            name: info.name,
            description: info.description,
            base_room_id: info.base_room_id,
            primary_color_id: info.primary_color_id,
            secondary_color_id: info.secondary_color_id,
            kind: info.kind,
            rights_level: info.rights_level,
            badge: info.badge,
            badge_code: info.badge_code,
            membership_count: info.membership_count,
            cost: 0,
            rooms: info.rooms,
        }
    }
}

impl Data {
    pub fn room_selection(&self) -> usize {
        self.rooms.iter().position(|r| r.room_id == self.base_room_id).map_or(0, |i| i + 1)
    }

    pub fn room_at(&self, selection: Option<usize>) -> Option<&OwnedRoom> {
        selection.and_then(|s| s.checked_sub(1)).and_then(|i| self.rooms.get(i))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub kind: i32,
    pub rights_level: i32,
    pub modified: bool,
}

impl Settings {
    pub fn new(data: &Data) -> Self {
        Self { kind: data.kind, rights_level: data.rights_level, modified: false }
    }

    pub fn set_kind(&mut self, kind: i32) {
        self.modified |= kind != self.kind;
        self.kind = kind;
    }

    pub fn set_rights(&mut self, rights_level: i32) {
        self.modified |= rights_level != self.rights_level;
        self.rights_level = rights_level;
    }

    pub fn selected_type(&self) -> i32 {
        match self.kind {
            TYPE_EXCLUSIVE | TYPE_PRIVATE => self.kind,
            _ => TYPE_REGULAR,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creation_walks_four_steps_and_edit_has_settings() {
        assert!(!Step::Identity.has_previous() && Step::Identity.has_next());
        assert!(Step::Colors.has_next() && !Step::Confirm.has_next());
        assert_eq!((Step::limited(0), Step::limited(9)), (Step::Identity, Step::Confirm));
        assert_eq!(Step::from_id(5), Some(Step::Settings));
    }

    #[test]
    fn base_room_selection_counts_the_placeholder() {
        let room = |id| OwnedRoom { room_id: id, name: format!("r{id}"), has_controllers: false };
        let info = GuildCreationInfo { cost: 10, rooms: vec![room(3), room(4)], badge: vec![] };
        let mut data = Data::from(info);
        assert_eq!((data.exists, data.is_owner, data.room_selection()), (false, true, 0));
        data.base_room_id = 4;
        assert_eq!(data.room_selection(), 2);
        assert_eq!(data.room_at(Some(1)).map(|r| r.room_id), Some(3));
        assert_eq!((data.room_at(Some(0)), data.room_at(None)), (None, None));
    }

    #[test]
    fn settings_track_changes_and_show_large_types_as_regular() {
        let data = Data { kind: 3, ..Data::from(GuildCreationInfo { cost: 0, rooms: vec![], badge: vec![] }) };
        let mut settings = Settings::new(&data);
        assert_eq!(settings.selected_type(), TYPE_REGULAR);
        settings.set_kind(3);
        assert!(!settings.modified);
        settings.set_rights(RIGHTS_ADMINS);
        assert!(settings.modified);
    }
}
