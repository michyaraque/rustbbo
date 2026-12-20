use proto::messages::{DoorMode, ModerationLevel, RoomModerationSettings, RoomSettingsData};
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::room::{Navigation, hide_children};
use super::save::{Field, FormValues, Tab, moderation_key, moderation_levels, tag_text, thickness_index, visitor_options};
use crate::windows::dropdown::{self, Menus};

const CONTENT: &str = "content_container";
const PASSWORD_CONTAINER: &str = "password_container";
const REMOVE_LINK_REGION: &str = "remove_link_region";
const DISABLED_BLEND: f32 = 0.5;
const REMOVE_ICON_OFFSET: i32 = 15;
pub const DOOR_MODES: [(&str, DoorMode); 5] = [
    ("doormode_open", DoorMode::Open),
    ("doormode_doorbell", DoorMode::Doorbell),
    ("doormode_invisible", DoorMode::Invisible),
    ("doormode_password", DoorMode::Password),
    ("doormode_friends", DoorMode::FriendsOnly),
];
const TRADE_MODES: [&str; 3] = [
    "${navigator.roomsettings.trade_not_allowed}",
    "${navigator.roomsettings.trade_not_with_Controller}",
    "${navigator.roomsettings.trade_allowed}",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    AllowPets,
    AllowFoodConsume,
    MuteAllPets,
    AllowWalkThrough,
    HideWalls,
    DoNotLeaveOnDoorTile,
    IdleSleep,
    IdleAutokick,
}

impl Check {
    pub const ALL: [Check; 8] = [
        Self::AllowPets,
        Self::AllowFoodConsume,
        Self::MuteAllPets,
        Self::AllowWalkThrough,
        Self::HideWalls,
        Self::DoNotLeaveOnDoorTile,
        Self::IdleSleep,
        Self::IdleAutokick,
    ];

    pub fn checkbox(self) -> &'static str {
        match self {
            Self::AllowPets => "allow_pets_checkbox",
            Self::AllowFoodConsume => "allow_foodconsume_checkbox",
            Self::MuteAllPets => "mute_all_pets_checkbox",
            Self::AllowWalkThrough => "allow_walk_through_checkbox",
            Self::HideWalls => "hide_walls_checkbox",
            Self::DoNotLeaveOnDoorTile => "do_not_leave_on_door_tile_checkbox",
            Self::IdleSleep => "idle_sleep_checkbox",
            Self::IdleAutokick => "idle_autokick_checkbox",
        }
    }

    pub fn behaviour(self) -> bool {
        matches!(self, Self::DoNotLeaveOnDoorTile | Self::IdleSleep | Self::IdleAutokick)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.checkbox() == name)
    }
}

pub struct SettingsForm {
    pub window: Window,
    pub data: RoomSettingsData,
    pub tab: Tab,
    pub navigator_view: bool,
    pub texts: [String; Field::ALL.len()],
    checks: [bool; Check::ALL.len()],
    enabled: [bool; Check::ALL.len()],
    door: Option<DoorMode>,
    categories: Vec<i32>,
    visitors: Vec<i32>,
    mute_levels: Vec<ModerationLevel>,
    kick_levels: Vec<ModerationLevel>,
    ban_levels: Vec<ModerationLevel>,
}

impl Menus for SettingsForm {
    const MENUS: &'static [&'static str] = &[
        "categories",
        "maxvisitors",
        "tradesettings",
        "wall_thickness",
        "floor_thickness",
        "chat_flood_sensitivity",
        "moderation_mute_dropdown",
        "moderation_kick_dropdown",
        "moderation_ban_dropdown",
    ];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

fn set_blend(window: &mut Window, name: &str, enabled: bool) {
    if let Some(n) = window.node_mut(name) {
        n.blend = if enabled { 1.0 } else { DISABLED_BLEND };
        if n.state == State::Disabled || !enabled {
            n.state = if enabled { State::Default } else { State::Disabled };
        }
    }
}

impl SettingsForm {
    pub fn new(template: &Node, data: RoomSettingsData, navigation: &Navigation, friends_label: String) -> Self {
        let mut window = Window::new(template.clone());
        let navigator_view = navigation.entered_id() != data.room_id;
        window.show(REMOVE_LINK_REGION, !navigator_view);
        window.caption("doormode_friends_label", friends_label);
        window.show(PASSWORD_CONTAINER, false);
        window.show("tradesettings_label", true);
        window.show("tradesettings", true);
        Self {
            window,
            data,
            tab: Tab::Basic,
            navigator_view,
            texts: Default::default(),
            checks: [false; Check::ALL.len()],
            enabled: [true; Check::ALL.len()],
            door: None,
            categories: Vec::new(),
            visitors: Vec::new(),
            mute_levels: Vec::new(),
            kick_levels: Vec::new(),
            ban_levels: Vec::new(),
        }
    }

    pub fn place_remove_icon(&mut self) {
        let link_x = self.window.root.find("remove_link").map(|n| n.rect.x);
        if let (Some(x), Some(icon)) = (link_x, self.window.node_mut("remove_icon")) {
            icon.rect.x = x - REMOVE_ICON_OFFSET;
        }
    }

    pub fn tab_hidden(&self, tab: Tab) -> bool {
        self.navigator_view && matches!(tab, Tab::AccessRights | Tab::RoomRights)
    }

    pub fn refresh_tabs(&mut self) {
        if let Some(content) = self.window.node_mut(CONTENT) {
            hide_children(content);
        }
        self.window.show(&format!("tab_container_{}", self.tab.id()), true);
        let shown = Tab::ALL.iter().filter(|t| !self.tab_hidden(**t)).count() as i32;
        let width = self.window.root.rect.w / shown.max(1) - 1;
        for tab in Tab::ALL {
            let hidden = self.tab_hidden(tab);
            let name = format!("tab_{}", tab.id());
            if let Some(n) = self.window.node_mut(&name) {
                n.visible = !hidden;
                let height = n.rect.h;
                n.resize(if hidden { 0 } else { width }, height);
                n.state = if tab == self.tab { State::Selected } else { State::Default };
            }
        }
        self.window.arrange();
    }

    pub fn populate(&mut self, navigation: &Navigation, vip: bool, employee: bool, localize: &dyn Fn(&str) -> String) {
        let data = self.data.clone();
        self.set_text(Field::Name, &data.name);
        self.set_text(Field::Description, &data.description);
        self.set_text(Field::Password, "");
        self.set_text(Field::PasswordConfirm, "");
        if navigation.entered.is_some() {
            self.window.show("doormode_override_info", data.hidden_by_builders_club && !employee);
            let door = if DOOR_MODES.iter().any(|(_, d)| *d == data.door) { data.door } else { DoorMode::Open };
            self.select_door(door);
        }
        let listed: Vec<_> = navigation.listed_categories(data.category_id).collect();
        self.categories = listed.iter().map(|c| c.id).collect();
        let names = listed.iter().map(|c| localize(&c.visible_name())).collect();
        let selected = self.categories.iter().position(|id| *id == data.category_id).unwrap_or(0) as i32;
        dropdown::populate(&mut self.window, "categories", names, selected);
        dropdown::populate(&mut self.window, "tradesettings", TRADE_MODES.iter().map(|k| localize(k)).collect(), data.trade_mode);
        let (visitors, index) = visitor_options(data.maximum_visitors, vip);
        dropdown::populate(&mut self.window, "maxvisitors", visitors.iter().map(i32::to_string).collect(), index as i32);
        self.visitors = visitors;
        self.set_text(Field::Tag1, &tag_text(data.tags.first()));
        self.set_text(Field::Tag2, &tag_text(data.tags.get(1)));
        let values = [
            data.allow_pets,
            data.allow_food_consume,
            data.mute_all_pets,
            data.allow_walk_through,
            data.hide_walls,
            !data.leave_on_door_tile,
            data.idle_sleep,
            data.idle_autokick,
        ];
        self.checks = values;
        let timeout = |v: i32| if v > 0 { v.to_string() } else { String::new() };
        self.set_text(Field::IdleSleepTimeout, &timeout(data.idle_sleep_timeout));
        self.set_text(Field::IdleAutokickTimeout, &timeout(data.idle_autokick_timeout));
        for (menu, index) in [
            ("chat_flood_sensitivity", data.flood_filter.wire() as usize),
            ("wall_thickness", thickness_index(data.wall_thickness)),
            ("floor_thickness", thickness_index(data.floor_thickness)),
        ] {
            self.select(menu, index);
        }
        self.refresh_behaviour(vip);
        self.populate_moderation(navigation.group_id() > 0, &data.moderation, localize);
    }

    fn populate_moderation(&mut self, group: bool, current: &RoomModerationSettings, localize: &dyn Fn(&str) -> String) {
        self.mute_levels = moderation_levels(group, false);
        self.ban_levels = moderation_levels(group, false);
        self.kick_levels = moderation_levels(group, true);
        let menus = [
            ("moderation_mute_dropdown", &self.mute_levels, current.who_can_mute),
            ("moderation_ban_dropdown", &self.ban_levels, current.who_can_ban),
            ("moderation_kick_dropdown", &self.kick_levels, current.who_can_kick),
        ];
        for (menu, levels, level) in menus {
            let items = levels.iter().map(|l| localize(moderation_key(*l))).collect();
            let index = levels.iter().position(|l| *l == level).unwrap_or(0) as i32;
            dropdown::populate(&mut self.window, menu, items, index);
        }
    }

    pub fn set_text(&mut self, field: Field, text: &str) {
        self.texts[field as usize] = text.to_string();
        let caption = text.to_string();
        self.window.caption(field.input(), caption);
    }

    pub fn show_typing(&mut self, field: Option<(Field, &str)>) {
        for f in Field::ALL {
            let typing = field.filter(|(t, _)| *t == f);
            if let Some((_, text)) = typing {
                self.texts[f as usize] = f.accept(text);
            }
            let caption = self.texts[f as usize].clone();
            if let Some(n) = self.window.node_mut(f.input()) {
                n.caption = caption;
                n.vars.insert("caret".into(), if typing.is_some() { "true" } else { "false" }.into());
            }
        }
    }

    pub fn select_door(&mut self, door: DoorMode) {
        self.door = Some(door);
        for (name, mode) in DOOR_MODES {
            self.window.select(name, mode == door);
        }
        self.window.show(PASSWORD_CONTAINER, door == DoorMode::Password);
    }

    pub fn door_at(path: &[String]) -> Option<DoorMode> {
        let last = path.last()?;
        DOOR_MODES.iter().find(|(n, _)| *n == last).map(|(_, d)| *d)
    }

    pub fn toggle(&mut self, check: Check) -> bool {
        let i = check as usize;
        if !self.enabled[i] {
            return false;
        }
        self.checks[i] = !self.checks[i];
        self.apply_check(check);
        true
    }

    fn apply_check(&mut self, check: Check) {
        let i = check as usize;
        if let Some(n) = self.window.node_mut(check.checkbox()) {
            n.state = match (self.enabled[i], self.checks[i]) {
                (false, _) => State::Disabled,
                (true, true) => State::Selected,
                (true, false) => State::Default,
            };
            n.blend = if self.enabled[i] { 1.0 } else { DISABLED_BLEND };
        }
    }

    pub fn checked(&self, check: Check) -> bool {
        self.checks[check as usize]
    }

    pub fn refresh_behaviour(&mut self, vip: bool) {
        for check in [Check::HideWalls, Check::DoNotLeaveOnDoorTile, Check::IdleSleep, Check::IdleAutokick] {
            self.enabled[check as usize] = vip;
        }
        for name in [
            "wall_thickness",
            "floor_thickness",
            "hide_walls_text",
            "do_not_leave_on_door_tile_text",
            "idle_sleep_text",
            "idle_autokick_text",
        ] {
            set_blend(&mut self.window, name, vip);
        }
        for (check, field, label) in [
            (Check::IdleSleep, Field::IdleSleepTimeout, "idle_sleep_timeout_label"),
            (Check::IdleAutokick, Field::IdleAutokickTimeout, "idle_autokick_timeout_label"),
        ] {
            let on = vip && self.checked(check);
            set_blend(&mut self.window, field.input(), on);
            set_blend(&mut self.window, label, on);
        }
        for check in Check::ALL {
            self.apply_check(check);
        }
    }

    pub fn timeout_enabled(&self, field: Field) -> bool {
        self.window.root.find(field.input()).is_some_and(|n| n.state != State::Disabled)
    }

    pub fn values(&self) -> FormValues {
        let text = |f: Field| self.texts[f as usize].clone();
        let level = |menu: &str, levels: &[ModerationLevel]| self.selection(menu).and_then(|i| levels.get(i)).copied().unwrap_or_default();
        FormValues {
            name: text(Field::Name),
            description: text(Field::Description),
            door: self.door,
            password: text(Field::Password),
            password_confirm: text(Field::PasswordConfirm),
            category: self.categories.get(self.selection("categories").unwrap_or(0)).copied(),
            trade_mode: self.selection("tradesettings").map(|i| i as i32),
            maximum_visitors: self.visitors.get(self.selection("maxvisitors").unwrap_or(0)).copied(),
            allow_pets: self.checked(Check::AllowPets),
            allow_food_consume: self.checked(Check::AllowFoodConsume),
            mute_all_pets: self.checked(Check::MuteAllPets),
            allow_walk_through: self.checked(Check::AllowWalkThrough),
            hide_walls: self.checked(Check::HideWalls),
            wall_index: self.selection("wall_thickness"),
            floor_index: self.selection("floor_thickness"),
            tags: [text(Field::Tag1), text(Field::Tag2)],
            moderation: RoomModerationSettings {
                who_can_mute: level("moderation_mute_dropdown", &self.mute_levels),
                who_can_kick: level("moderation_kick_dropdown", &self.kick_levels),
                who_can_ban: level("moderation_ban_dropdown", &self.ban_levels),
            },
            flood_index: self.selection("chat_flood_sensitivity"),
            do_not_leave_on_door_tile: self.checked(Check::DoNotLeaveOnDoorTile),
            idle_sleep: self.checked(Check::IdleSleep),
            idle_sleep_text: text(Field::IdleSleepTimeout),
            idle_autokick: self.checked(Check::IdleAutokick),
            idle_autokick_text: text(Field::IdleAutokickTimeout),
        }
    }

    pub fn switch_to(&mut self, tab: Tab) {
        self.tab = tab;
        for t in Tab::ALL {
            self.window.select(&format!("tab_{}", t.id()), t == tab);
        }
    }
}
