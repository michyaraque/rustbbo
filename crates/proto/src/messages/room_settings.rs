use super::navigator::DoorMode;
use super::preferences::FloodFilter;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModerationLevel {
    #[default]
    None,
    UsersWithRights,
    All,
    GroupAdmins,
    GroupAdminsAndRights,
}

impl ModerationLevel {
    pub fn wire(self) -> i32 {
        match self {
            Self::None => 0,
            Self::UsersWithRights => 1,
            Self::All => 2,
            Self::GroupAdmins => 4,
            Self::GroupAdminsAndRights => 5,
        }
    }

    pub fn from_wire(value: i32) -> Self {
        match value {
            1 => Self::UsersWithRights,
            2 => Self::All,
            4 => Self::GroupAdmins,
            5 => Self::GroupAdminsAndRights,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoomModerationSettings {
    pub who_can_mute: ModerationLevel,
    pub who_can_kick: ModerationLevel,
    pub who_can_ban: ModerationLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomSettingsData {
    pub room_id: i32,
    pub name: String,
    pub description: String,
    pub door: DoorMode,
    pub category_id: i32,
    pub maximum_visitors: i32,
    pub maximum_visitors_limit: i32,
    pub tags: Vec<String>,
    pub trade_mode: i32,
    pub allow_pets: bool,
    pub allow_food_consume: bool,
    pub allow_walk_through: bool,
    pub hide_walls: bool,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
    pub flood_filter: FloodFilter,
    pub leave_on_door_tile: bool,
    pub idle_sleep: bool,
    pub idle_sleep_timeout: i32,
    pub idle_autokick: bool,
    pub idle_autokick_timeout: i32,
    pub mute_all_pets: bool,
    pub moderation: RoomModerationSettings,
    pub hidden_by_builders_club: bool,
}

impl RoomSettingsData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (room_id, name, description) = (r.int()?, r.string()?, r.string()?);
        let (door, category_id, maximum_visitors, maximum_visitors_limit) = (DoorMode::from_wire(r.int()?), r.int()?, r.int()?, r.int()?);
        let tags = (0..r.int()?.max(0)).map(|_| r.string()).collect::<WireResult<Vec<_>>>()?;
        let trade_mode = r.int()?;
        let flag = |r: &mut Reader| r.int().map(|v| v == 1);
        let (allow_pets, allow_food_consume, allow_walk_through, hide_walls) = (flag(r)?, flag(r)?, flag(r)?, flag(r)?);
        let (wall_thickness, floor_thickness, flood_filter) = (r.int()?, r.int()?, FloodFilter::from_wire(r.int()?));
        let (leave_on_door_tile, idle_sleep, idle_sleep_timeout) = (r.bool()?, r.bool()?, r.int()?);
        let (idle_autokick, idle_autokick_timeout, mute_all_pets) = (r.bool()?, r.int()?, r.bool()?);
        let moderation = RoomModerationSettings {
            who_can_mute: ModerationLevel::from_wire(r.int()?),
            who_can_kick: ModerationLevel::from_wire(r.int()?),
            who_can_ban: ModerationLevel::from_wire(r.int()?),
        };
        let hidden_by_builders_club = r.bool()?;
        Ok(Self {
            room_id,
            name,
            description,
            door,
            category_id,
            maximum_visitors,
            maximum_visitors_limit,
            tags,
            trade_mode,
            allow_pets,
            allow_food_consume,
            allow_walk_through,
            hide_walls,
            wall_thickness,
            floor_thickness,
            flood_filter,
            leave_on_door_tile,
            idle_sleep,
            idle_sleep_timeout,
            idle_autokick,
            idle_autokick_timeout,
            mute_all_pets,
            moderation,
            hidden_by_builders_club,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).str(&self.name).str(&self.description).int(self.door.to_wire());
        w.int(self.category_id).int(self.maximum_visitors).int(self.maximum_visitors_limit).int(self.tags.len() as i32);
        for tag in &self.tags {
            w.str(tag);
        }
        w.int(self.trade_mode);
        for flag in [self.allow_pets, self.allow_food_consume, self.allow_walk_through, self.hide_walls] {
            w.int(flag as i32);
        }
        w.int(self.wall_thickness).int(self.floor_thickness).int(self.flood_filter.wire());
        w.bool(self.leave_on_door_tile).bool(self.idle_sleep).int(self.idle_sleep_timeout);
        w.bool(self.idle_autokick).int(self.idle_autokick_timeout).bool(self.mute_all_pets);
        let m = self.moderation;
        w.int(m.who_can_mute.wire()).int(m.who_can_kick.wire()).int(m.who_can_ban.wire()).bool(self.hidden_by_builders_club);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaveRoomSettings {
    pub room_id: i32,
    pub name: String,
    pub description: String,
    pub door: i32,
    pub password: Option<String>,
    pub maximum_visitors: i32,
    pub category_id: i32,
    pub tags: Vec<String>,
    pub trade_mode: i32,
    pub allow_pets: bool,
    pub allow_food_consume: bool,
    pub allow_walk_through: bool,
    pub hide_walls: bool,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
    pub moderation: RoomModerationSettings,
    pub flood_filter: i32,
    pub leave_on_door_tile: bool,
    pub idle_sleep: bool,
    pub idle_sleep_timeout: i32,
    pub idle_autokick: bool,
    pub idle_autokick_timeout: i32,
    pub mute_all_pets: bool,
}

impl SaveRoomSettings {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).str(&self.name).str(&self.description).int(self.door);
        w.str(self.password.as_deref().unwrap_or("")).int(self.maximum_visitors).int(self.category_id);
        let tags: Vec<&String> = self.tags.iter().filter(|t| !t.is_empty()).collect();
        w.int(tags.len() as i32);
        for tag in tags {
            w.str(tag);
        }
        w.int(self.trade_mode).bool(self.allow_pets).bool(self.allow_food_consume).bool(self.allow_walk_through).bool(self.hide_walls);
        w.int(self.wall_thickness).int(self.floor_thickness);
        let m = self.moderation;
        w.int(m.who_can_mute.wire()).int(m.who_can_kick.wire()).int(m.who_can_ban.wire()).int(self.flood_filter);
        w.bool(self.leave_on_door_tile).bool(self.idle_sleep).int(self.idle_sleep_timeout);
        w.bool(self.idle_autokick).int(self.idle_autokick_timeout).bool(self.mute_all_pets);
    }

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (room_id, name, description, door) = (r.int()?, r.string()?, r.string()?, r.int()?);
        let password = Some(r.string()?).filter(|p| !p.is_empty());
        let (maximum_visitors, category_id) = (r.int()?, r.int()?);
        let tags = (0..r.int()?.max(0)).map(|_| r.string()).collect::<WireResult<Vec<_>>>()?;
        let (trade_mode, allow_pets, allow_food_consume, allow_walk_through, hide_walls) =
            (r.int()?, r.bool()?, r.bool()?, r.bool()?, r.bool()?);
        let (wall_thickness, floor_thickness) = (r.int()?, r.int()?);
        let moderation = RoomModerationSettings {
            who_can_mute: ModerationLevel::from_wire(r.int()?),
            who_can_kick: ModerationLevel::from_wire(r.int()?),
            who_can_ban: ModerationLevel::from_wire(r.int()?),
        };
        let flood_filter = r.int()?;
        let (leave_on_door_tile, idle_sleep, idle_sleep_timeout) = (r.bool()?, r.bool()?, r.int()?);
        let (idle_autokick, idle_autokick_timeout, mute_all_pets) = (r.bool()?, r.int()?, r.bool()?);
        Ok(Self {
            room_id,
            name,
            description,
            door,
            password,
            maximum_visitors,
            category_id,
            tags,
            trade_mode,
            allow_pets,
            allow_food_consume,
            allow_walk_through,
            hide_walls,
            wall_thickness,
            floor_thickness,
            moderation,
            flood_filter,
            leave_on_door_tile,
            idle_sleep,
            idle_sleep_timeout,
            idle_autokick,
            idle_autokick_timeout,
            mute_all_pets,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomUser {
    pub id: i32,
    pub name: String,
}

impl RoomUser {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, name: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomUsers {
    pub room_id: i32,
    pub users: Vec<RoomUser>,
}

impl RoomUsers {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let room_id = r.int()?;
        let users = (0..r.int()?.max(0)).map(|_| RoomUser::parse(r)).collect::<WireResult<Vec<_>>>()?;
        Ok(Self { room_id, users })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.users.len() as i32);
        for user in &self.users {
            user.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomSettingsSaveError {
    pub room_id: i32,
    pub code: SaveErrorCode,
    pub info: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveErrorCode {
    InvalidName,
    UnacceptableName,
    UnacceptableDescription,
    InvalidTag,
    NonUserChoosableTag,
    InvalidPassword,
    TooManyCharactersInTag,
    CustomMessage,
    Other(i32),
}

impl SaveErrorCode {
    pub fn from_wire(value: i32) -> Self {
        match value {
            7 => Self::InvalidName,
            8 => Self::UnacceptableName,
            10 => Self::UnacceptableDescription,
            11 => Self::InvalidTag,
            12 => Self::NonUserChoosableTag,
            5 => Self::InvalidPassword,
            13 => Self::TooManyCharactersInTag,
            16 => Self::CustomMessage,
            other => Self::Other(other),
        }
    }

    pub fn wire(self) -> i32 {
        match self {
            Self::InvalidName => 7,
            Self::UnacceptableName => 8,
            Self::UnacceptableDescription => 10,
            Self::InvalidTag => 11,
            Self::NonUserChoosableTag => 12,
            Self::InvalidPassword => 5,
            Self::TooManyCharactersInTag => 13,
            Self::CustomMessage => 16,
            Self::Other(v) => v,
        }
    }
}

impl RoomSettingsSaveError {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, code: SaveErrorCode::from_wire(r.int()?), info: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatCategory {
    pub id: i32,
    pub name: String,
    pub visible: bool,
    pub automatic: bool,
    pub automatic_key: String,
    pub global_key: String,
    pub staff_only: bool,
}

impl FlatCategory {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            id: r.int()?,
            name: r.string()?,
            visible: r.bool()?,
            automatic: r.bool()?,
            automatic_key: r.string()?,
            global_key: r.string()?,
            staff_only: r.bool()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name).bool(self.visible).bool(self.automatic).str(&self.automatic_key).str(&self.global_key);
        w.bool(self.staff_only);
    }

    pub fn visible_name(&self) -> String {
        if self.global_key.is_empty() { self.name.clone() } else { format!("${{navigator.flatcategory.global.{}}}", self.global_key) }
    }
}

pub fn parse_flat_categories(r: &mut Reader) -> WireResult<Vec<FlatCategory>> {
    (0..r.int()?.max(0)).map(|_| FlatCategory::parse(r)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomEntryInfo {
    pub room_id: i32,
    pub owner: bool,
}

impl RoomEntryInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, owner: r.bool()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn data() -> RoomSettingsData {
        RoomSettingsData {
            room_id: 9,
            name: "Garden".into(),
            description: "A test room".into(),
            door: DoorMode::FriendsOnly,
            category_id: 3,
            maximum_visitors: 25,
            maximum_visitors_limit: 50,
            tags: vec!["green".into()],
            trade_mode: 2,
            allow_pets: true,
            allow_food_consume: false,
            allow_walk_through: true,
            hide_walls: false,
            wall_thickness: -1,
            floor_thickness: 1,
            flood_filter: FloodFilter::Loose,
            leave_on_door_tile: true,
            idle_sleep: true,
            idle_sleep_timeout: 120,
            idle_autokick: false,
            idle_autokick_timeout: 0,
            mute_all_pets: true,
            moderation: RoomModerationSettings {
                who_can_mute: ModerationLevel::UsersWithRights,
                who_can_kick: ModerationLevel::All,
                who_can_ban: ModerationLevel::GroupAdminsAndRights,
            },
            hidden_by_builders_club: false,
        }
    }

    #[test]
    fn room_settings_data_round_trips() {
        let d = data();
        let b = body(|w| d.write(w));
        assert_eq!(RoomSettingsData::parse(&mut Reader::new(&b)).unwrap(), d);
    }

    #[test]
    fn save_writes_booleans_and_skips_empty_tags() {
        let save = SaveRoomSettings {
            room_id: 9,
            name: "Garden".into(),
            door: 2,
            password: Some("pw".into()),
            tags: vec!["a".into(), String::new()],
            allow_pets: true,
            flood_filter: 1,
            idle_sleep: true,
            idle_sleep_timeout: 60,
            ..Default::default()
        };
        let b = body(|w| save.write(w));
        let parsed = SaveRoomSettings::parse(&mut Reader::new(&b)).unwrap();
        assert_eq!(parsed.tags, ["a"]);
        assert_eq!(parsed, SaveRoomSettings { tags: vec!["a".into()], ..save });
    }

    #[test]
    fn categories_name_global_keys() {
        let cat = FlatCategory {
            id: 1,
            name: "Chat".into(),
            visible: true,
            automatic: false,
            automatic_key: String::new(),
            global_key: "chat".into(),
            staff_only: false,
        };
        let b = body(|w| {
            w.int(1);
            cat.write(w);
        });
        let parsed = parse_flat_categories(&mut Reader::new(&b)).unwrap();
        assert_eq!(parsed[0].visible_name(), "${navigator.flatcategory.global.chat}");
        assert_eq!(FlatCategory { global_key: String::new(), ..cat }.visible_name(), "Chat");
    }
}
