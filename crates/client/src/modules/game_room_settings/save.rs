use proto::messages::{DoorMode, ModerationLevel, RoomModerationSettings, RoomSettingsData, SaveRoomSettings};

pub const MIN_IDLE_SLEEP: i32 = 30;
pub const MAX_IDLE_SLEEP: i32 = 3600;
pub const MIN_IDLE_AUTOKICK: i32 = 60;
pub const MAX_IDLE_AUTOKICK: i32 = 600 * 60;
pub const MIN_AUTOKICK_SLEEP_GAP: i32 = 30;
const HASH: char = '#';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Basic,
    AccessRights,
    RoomRights,
    ClubAndChat,
    Moderation,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Self::Basic, Self::AccessRights, Self::RoomRights, Self::ClubAndChat, Self::Moderation];

    pub fn id(self) -> usize {
        self as usize + 1
    }

    pub fn from_id(id: usize) -> Option<Self> {
        Self::ALL.get(id.checked_sub(1)?).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Description,
    Tag1,
    Tag2,
    Password,
    PasswordConfirm,
    IdleSleepTimeout,
    IdleAutokickTimeout,
}

impl Field {
    pub const ALL: [Field; 8] = [
        Self::Name,
        Self::Description,
        Self::Tag1,
        Self::Tag2,
        Self::Password,
        Self::PasswordConfirm,
        Self::IdleSleepTimeout,
        Self::IdleAutokickTimeout,
    ];

    pub fn input(self) -> &'static str {
        match self {
            Self::Name => "room_name",
            Self::Description => "description",
            Self::Tag1 => "tag1",
            Self::Tag2 => "tag2",
            Self::Password => "password",
            Self::PasswordConfirm => "password_confirm",
            Self::IdleSleepTimeout => "idle_sleep_timeout",
            Self::IdleAutokickTimeout => "idle_autokick_timeout",
        }
    }

    pub fn max_chars(self) -> usize {
        match self {
            Self::Name => 60,
            Self::Description => 255,
            Self::Tag1 | Self::Tag2 | Self::Password | Self::PasswordConfirm => 30,
            Self::IdleSleepTimeout | Self::IdleAutokickTimeout => 5,
        }
    }

    pub fn digits_only(self) -> bool {
        matches!(self, Self::IdleSleepTimeout | Self::IdleAutokickTimeout)
    }

    pub fn from_input(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.input() == name)
    }

    pub fn accept(self, text: &str) -> String {
        text.chars().filter(|c| !self.digits_only() || c.is_ascii_digit()).take(self.max_chars()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub tab: Tab,
    pub field: Field,
    pub message: &'static str,
}

impl FieldError {
    fn new(tab: Tab, field: Field, message: &'static str) -> Self {
        Self { tab, field, message }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormValues {
    pub name: String,
    pub description: String,
    pub door: Option<DoorMode>,
    pub password: String,
    pub password_confirm: String,
    pub category: Option<i32>,
    pub trade_mode: Option<i32>,
    pub maximum_visitors: Option<i32>,
    pub allow_pets: bool,
    pub allow_food_consume: bool,
    pub mute_all_pets: bool,
    pub allow_walk_through: bool,
    pub hide_walls: bool,
    pub wall_index: Option<usize>,
    pub floor_index: Option<usize>,
    pub tags: [String; 2],
    pub moderation: RoomModerationSettings,
    pub flood_index: Option<usize>,
    pub do_not_leave_on_door_tile: bool,
    pub idle_sleep: bool,
    pub idle_sleep_text: String,
    pub idle_autokick: bool,
    pub idle_autokick_text: String,
}

pub fn thickness_index(thickness: i32) -> usize {
    match thickness {
        -2 => 0,
        -1 => 1,
        1 => 3,
        _ => 2,
    }
}

pub fn parse_positive_timeout(text: &str) -> i32 {
    let t = text.trim();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return -1;
    }
    t.parse::<i32>().ok().filter(|v| *v > 0).unwrap_or(-1)
}

pub fn idle_sleep_valid(v: i32) -> bool {
    (MIN_IDLE_SLEEP..=MAX_IDLE_SLEEP).contains(&v)
}

pub fn idle_autokick_valid(v: i32) -> bool {
    (MIN_IDLE_AUTOKICK..=MAX_IDLE_AUTOKICK).contains(&v)
}

pub fn idle_offset_valid(sleep: i32, autokick: i32) -> bool {
    autokick >= sleep + MIN_AUTOKICK_SLEEP_GAP
}

pub fn tag_text(tag: Option<&String>) -> String {
    tag.map_or_else(String::new, |t| format!("{HASH}{t}"))
}

fn tag_value(text: &str) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    Some(text.strip_prefix(HASH).unwrap_or(text).to_string())
}

impl FormValues {
    fn timeouts(&self) -> (i32, i32) {
        let sleep = if self.idle_sleep { parse_positive_timeout(&self.idle_sleep_text) } else { 0 };
        let autokick = if self.idle_autokick { parse_positive_timeout(&self.idle_autokick_text) } else { 0 };
        (sleep, autokick)
    }

    pub fn behaviour_ready(&self, vip: bool) -> bool {
        if !vip {
            return true;
        }
        let (sleep, autokick) = self.timeouts();
        !((self.idle_sleep && !idle_sleep_valid(sleep))
            || (self.idle_autokick && !idle_autokick_valid(autokick))
            || (self.idle_sleep && self.idle_autokick && !idle_offset_valid(sleep, autokick)))
    }

    pub fn autokick_message(&self) -> &'static str {
        let (sleep, autokick) = self.timeouts();
        if self.idle_sleep
            && self.idle_autokick
            && idle_sleep_valid(sleep)
            && idle_autokick_valid(autokick)
            && !idle_offset_valid(sleep, autokick)
        {
            "${navigator.roomsettings.idle_autokick_timeout.offset.invalid}"
        } else {
            "${navigator.roomsettings.idle_autokick_timeout.invalid}"
        }
    }

    pub fn build(&self, original: &RoomSettingsData, vip: bool) -> Result<SaveRoomSettings, FieldError> {
        let door = self.door.unwrap_or(original.door);
        let mut password = None;
        if door == DoorMode::Password {
            if self.password != self.password_confirm {
                return Err(FieldError::new(Tab::AccessRights, Field::PasswordConfirm, "${navigator.roomsettings.invalidconfirm}"));
            }
            if !self.password.is_empty() {
                password = Some(self.password.clone());
            }
        }
        let mut save = SaveRoomSettings {
            room_id: original.room_id,
            name: self.name.clone(),
            description: self.description.clone(),
            door: door.to_wire(),
            password,
            maximum_visitors: self.maximum_visitors.unwrap_or(original.maximum_visitors),
            category_id: self.category.unwrap_or(original.category_id),
            tags: self.tags.iter().filter_map(|t| tag_value(t)).collect(),
            trade_mode: self.trade_mode.unwrap_or(original.trade_mode),
            allow_pets: self.allow_pets,
            allow_food_consume: self.allow_food_consume,
            allow_walk_through: self.allow_walk_through,
            hide_walls: self.hide_walls,
            wall_thickness: self.wall_index.unwrap_or(2) as i32 - 2,
            floor_thickness: self.floor_index.unwrap_or(2) as i32 - 2,
            moderation: self.moderation,
            flood_filter: self.flood_index.unwrap_or(0) as i32,
            leave_on_door_tile: original.leave_on_door_tile,
            idle_sleep: original.idle_sleep,
            idle_sleep_timeout: original.idle_sleep_timeout,
            idle_autokick: original.idle_autokick,
            idle_autokick_timeout: original.idle_autokick_timeout,
            mute_all_pets: self.mute_all_pets,
        };
        if vip {
            let (sleep, autokick) = self.timeouts();
            if self.idle_sleep && !idle_sleep_valid(sleep) {
                return Err(FieldError::new(
                    Tab::ClubAndChat,
                    Field::IdleSleepTimeout,
                    "${navigator.roomsettings.idle_sleep_timeout.invalid}",
                ));
            }
            if (self.idle_autokick && !idle_autokick_valid(autokick))
                || (self.idle_sleep && self.idle_autokick && !idle_offset_valid(sleep, autokick))
            {
                return Err(FieldError::new(Tab::ClubAndChat, Field::IdleAutokickTimeout, self.autokick_message()));
            }
            save.leave_on_door_tile = !self.do_not_leave_on_door_tile;
            save.idle_sleep = self.idle_sleep;
            save.idle_sleep_timeout = if self.idle_sleep { sleep } else { 0 };
            save.idle_autokick = self.idle_autokick;
            save.idle_autokick_timeout = if self.idle_autokick { autokick } else { 0 };
        }
        Ok(save)
    }
}

pub fn moderation_levels(group: bool, kick: bool) -> Vec<ModerationLevel> {
    let mut levels = vec![ModerationLevel::None, ModerationLevel::UsersWithRights];
    if kick {
        levels.push(ModerationLevel::All);
    }
    if group {
        levels.extend([ModerationLevel::GroupAdmins, ModerationLevel::GroupAdminsAndRights]);
    }
    levels
}

pub fn moderation_key(level: ModerationLevel) -> &'static str {
    match level {
        ModerationLevel::None => "${navigator.roomsettings.moderation.none}",
        ModerationLevel::All => "${navigator.roomsettings.moderation.all}",
        ModerationLevel::UsersWithRights => "${navigator.roomsettings.moderation.rights}",
        ModerationLevel::GroupAdmins => "${navigator.roomsettings.moderation.group_admins}",
        ModerationLevel::GroupAdminsAndRights => "${navigator.roomsettings.moderation.group_admins_and_rights}",
    }
}

pub fn visitor_options(maximum: i32, vip: bool) -> (Vec<i32>, usize) {
    let limit = if vip { 75 } else { 50 };
    let mut options: Vec<i32> = (10..=limit).step_by(5).collect();
    let mut selected = options.iter().position(|v| *v == maximum);
    if maximum > limit {
        options.push(limit);
        selected = Some(options.len() - 1);
    }
    (options, selected.unwrap_or(0))
}

#[cfg(test)]
mod tests;
