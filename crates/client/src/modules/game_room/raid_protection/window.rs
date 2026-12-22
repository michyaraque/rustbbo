use assets::gamedata::Variables;
use proto::messages::{RaidProtectionRules, RaidProtectionSettings};
use ui::skin::State as Look;
use ui::window::Window;

use super::rules::{ACTIONS, BAN_SECONDS, GUARD_SECONDS, KICK, SENSITIVITIES, index_of};
use crate::content::localization::{fill, locale_time};
use crate::host::{Ctx, Frame};
use crate::windows::dialog::{Dialog, named};
use crate::windows::dropdown::{DropPopup, Menus, populate};
use crate::windows::{WindowPainter, autosize, disable_choices, panel};

const VIEW: &str = "raid_protection_settings";
const ENABLED: &str = "enabled_checkbox";
const GUARD_ENABLED: &str = "guard_enabled_checkbox";
const DETECTION: &str = "detection_sensitivity_dropdown";
const ACTION: &str = "action_type_dropdown";
const BAN_DURATION: &str = "ban_duration_dropdown";
const GUARD_DURATION: &str = "guard_duration_dropdown";
const GUARD_SENSITIVITY: &str = "guard_sensitivity_dropdown";
const SAVE: &str = "save_button";
const CANCEL: &str = "cancel_button";
const SENSITIVITY_TEXTS: [&str; 3] = [
    "raid.protection.settings.sensitivity.low",
    "raid.protection.settings.sensitivity.medium",
    "raid.protection.settings.sensitivity.high",
];
const ACTION_TEXTS: [&str; 2] = ["raid.protection.settings.action.kick", "raid.protection.settings.action.temporary_ban"];
const NO_RAID: &str = "raid.protection.settings.status.inactive";
const LAST_RAID: &str = "raid.protection.settings.status.inactive.last";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Save,
    Cancel,
}

pub struct SettingsWindow {
    pub dialog: Dialog,
    settings: RaidProtectionSettings,
    menu: Option<DropPopup>,
    saving: bool,
}

impl Menus for SettingsWindow {
    const MENUS: &'static [&'static str] = &[DETECTION, ACTION, BAN_DURATION, GUARD_DURATION, GUARD_SENSITIVITY];

    fn window(&self) -> &Window {
        &self.dialog.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.dialog.window
    }
}

fn durations(texts: &Variables, seconds: &[i32]) -> Vec<String> {
    seconds.iter().map(|value| texts.get(&format!("raid.protection.settings.duration.{value}")).unwrap_or_default()).collect()
}

fn inactive_text(texts: &Variables, last_raid_at: i32) -> String {
    if last_raid_at <= 0 {
        return texts.get(NO_RAID).unwrap_or_default();
    }
    let at = locale_time(i64::from(last_raid_at) * 1000, &jiff::tz::TimeZone::system());
    fill(&texts.get(LAST_RAID).unwrap_or_default(), "timestamp", &at)
}

impl SettingsWindow {
    pub fn open(ctx: &mut Ctx, settings: RaidProtectionSettings) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?);
        let boot = ctx.state.boot.clone()?;
        let texts = &boot.gamedata.texts;
        let named_texts = |keys: &[&str]| keys.iter().map(|key| texts.get(key).unwrap_or_default()).collect::<Vec<_>>();
        populate(&mut window, DETECTION, named_texts(&SENSITIVITY_TEXTS), -1);
        populate(&mut window, ACTION, named_texts(&ACTION_TEXTS), -1);
        populate(&mut window, BAN_DURATION, durations(texts, &BAN_SECONDS), -1);
        populate(&mut window, GUARD_DURATION, durations(texts, &GUARD_SECONDS), -1);
        populate(&mut window, GUARD_SENSITIVITY, named_texts(&SENSITIVITY_TEXTS), -1);
        let mut opened = Self { dialog: Dialog::new(window), settings, menu: None, saving: false };
        opened.update(ctx, settings);
        Some(opened)
    }

    pub fn update(&mut self, ctx: &mut Ctx, settings: RaidProtectionSettings) {
        self.settings = settings;
        let rules = settings.rules;
        self.dialog.window.select(ENABLED, rules.enabled);
        self.dialog.window.select(GUARD_ENABLED, rules.guard_enabled);
        for (menu, values, value) in [
            (DETECTION, &SENSITIVITIES[..], rules.detection_sensitivity),
            (ACTION, &ACTIONS[..], rules.action),
            (BAN_DURATION, &BAN_SECONDS[..], rules.ban_seconds),
            (GUARD_DURATION, &GUARD_SECONDS[..], rules.guard_seconds),
            (GUARD_SENSITIVITY, &SENSITIVITIES[..], rules.guard_sensitivity),
        ] {
            if let Some(index) = index_of(values, value) {
                self.select(menu, index);
            }
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let window = &mut self.dialog.window;
        window.caption("incident_inactive_text", inactive_text(&boot.gamedata.texts, settings.last_raid_at));
        window.show("incident_active_text", settings.incident_active);
        window.show("incident_inactive_text", !settings.incident_active);
        autosize(window, &boot.content.ui, &mut ctx.state.text);
        self.refresh();
    }

    pub fn show(&mut self, ctx: &mut Ctx) {
        self.dialog.window.visible = true;
        ctx.state.ui.activate(self.dialog.window.id());
    }

    pub fn hide(&mut self) {
        self.menu = None;
        self.dialog.window.visible = false;
        self.dialog.release();
    }

    pub fn shows(&self, room_id: i32) -> bool {
        self.dialog.window.visible && self.settings.room_id == room_id
    }

    pub fn set_saving(&mut self, saving: bool) {
        self.saving = saving;
        if self.dialog.window.visible {
            self.refresh();
        }
    }

    fn is_checked(&self, name: &str) -> bool {
        self.dialog.window.root.find(name).is_some_and(|node| node.state == Look::Selected)
    }

    fn refresh(&mut self) {
        let enabled = self.is_checked(ENABLED);
        let guarded = enabled && self.is_checked(GUARD_ENABLED);
        let bans = enabled && self.selection(ACTION) != index_of(&ACTIONS, KICK);
        let sections =
            [("protection_controls", enabled), ("ban_duration_section", bans), ("guard_controls", guarded), (SAVE, !self.saving)];
        for (name, usable) in sections {
            if let Some(section) = self.dialog.window.node_mut(name) {
                disable_choices(section, !usable);
            }
        }
    }

    pub fn draft(&self) -> Option<RaidProtectionRules> {
        let value = |menu: &str, values: &[i32]| values.get(self.selection(menu)?).copied();
        Some(RaidProtectionRules {
            enabled: self.is_checked(ENABLED),
            detection_sensitivity: value(DETECTION, &SENSITIVITIES)?,
            action: value(ACTION, &ACTIONS)?,
            ban_seconds: value(BAN_DURATION, &BAN_SECONDS)?,
            guard_enabled: self.is_checked(GUARD_ENABLED),
            guard_seconds: value(GUARD_DURATION, &GUARD_SECONDS)?,
            guard_sensitivity: value(GUARD_SENSITIVITY, &SENSITIVITIES)?,
        })
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.dialog.hover(x, y);
        if let Some(menu) = self.menu.as_mut() {
            menu.window.hover(x, y, false);
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> Option<Click> {
        if let Some(menu) = self.menu.take() {
            if let Some(index) = menu.picked(x, y) {
                self.select(menu.menu, index);
                self.refresh();
            }
            if menu.window.contains(x, y) {
                return None;
            }
        }
        let path = panel::clicked(&self.dialog.window, &ctx.state.ui, x, y)?;
        if named(&path, SAVE) {
            return Some(Click::Save);
        }
        if named(&path, CANCEL) || panel::is_close(&path) {
            return Some(Click::Cancel);
        }
        if let Some(checkbox) = [ENABLED, GUARD_ENABLED].into_iter().find(|name| named(&path, name)) {
            let checked = self.is_checked(checkbox);
            self.dialog.window.select(checkbox, !checked);
            self.refresh();
        } else if let Some(menu) = self.menu_at(&path) {
            let state = &mut *ctx.state;
            if let Some(boot) = state.boot.as_ref() {
                self.menu = DropPopup::open(&boot.content.ui, &mut state.text, &self.dialog.window, menu, state.ui.desktop);
            }
        }
        None
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.dialog.window.visible {
            return;
        }
        self.dialog.place(ctx);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut self.dialog.window, &mut state.ui);
        if let Some(menu) = self.menu.as_mut() {
            painter.window(&mut menu.window, &mut state.ui);
        }
    }
}
