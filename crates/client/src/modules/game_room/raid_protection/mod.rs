mod rules;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    GetRaidProtectionSettings, RAID_SETTINGS_SAVED, RaidProtectionCapability, RaidProtectionRules, RaidProtectionSettings,
    RaidProtectionSettingsResult, RoomEntryInfo, SaveRaidProtectionSettings, parse_guest_room_result,
};
use proto::wire::{Reader, WireResult};

use self::window::{Click, SettingsWindow};
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};

const ENABLED: &str = "raid.protection.enabled";
const LINK: &str = "navigator/raidprotection/";
const CONFIRM_TITLE: &str = "${raid.protection.settings.confirm.title}";
const CONFIRM_ACTIVE: &str = "${raid.protection.settings.confirm.active}";
const CONFIRM_INACTIVE: &str = "${raid.protection.settings.confirm.inactive}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Draft {
    room_id: i32,
    rules: RaidProtectionRules,
    known: RaidProtectionSettings,
}

#[derive(Default)]
pub struct RaidProtection {
    room_id: i32,
    entered: bool,
    can_manage: bool,
    settings: Option<RaidProtectionSettings>,
    requested: bool,
    saving: bool,
    unconfirmed: Option<Draft>,
    window: Option<SettingsWindow>,
}

impl ModuleDef<Client> for RaidProtection {
    const MANIFEST: Manifest = Manifest::new("game_room_raid_protection")
        .views(views::VIEWS)
        .describe("Raid protection settings of the room")
        .deps(&["game_room"])
        .autoload(38)
        .layer(121)
        .packets(&[
            "RoomEntryInfo",
            "GetGuestRoomResult",
            "RaidProtectionCapability",
            "RaidProtectionSettings",
            "RaidProtectionSettingsResult",
        ]);
}

fn is_enabled(ctx: &Ctx) -> bool {
    ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(ENABLED))
}

fn linked_room(link: &str) -> Option<i32> {
    let id = link.strip_prefix(LINK)?;
    id.bytes().all(|byte| byte.is_ascii_digit()).then(|| id.parse().ok())?.filter(|id| *id > 0)
}

impl RaidProtection {
    fn manages(&self, room_id: i32) -> bool {
        self.can_manage && self.entered && room_id > 0 && self.room_id == room_id
    }

    fn withdraw_confirmation(&mut self, ctx: &mut Ctx) {
        if self.unconfirmed.take().is_some() {
            ctx.emit(Event::ConfirmWithdrawn(ConfirmAction::EnableRaidProtection));
        }
        if let Some(window) = self.window.as_mut().filter(|_| !self.saving) {
            window.set_saving(false);
        }
    }

    fn finish_saving(&mut self) {
        self.saving = false;
        if let Some(window) = self.window.as_mut() {
            window.set_saving(false);
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.requested = false;
        self.withdraw_confirmation(ctx);
        if let Some(window) = self.window.as_mut() {
            window.hide();
        }
    }

    fn clear(&mut self, ctx: &mut Ctx) {
        self.settings = None;
        self.finish_saving();
        self.close(ctx);
        if std::mem::take(&mut self.can_manage) {
            ctx.emit(Event::RaidProtectionAvailable(false));
        }
    }

    fn request(&mut self, ctx: &mut Ctx, room_id: i32) {
        if self.requested || !self.manages(room_id) {
            return;
        }
        self.requested = true;
        if let Some(window) = self.window.as_mut() {
            window.hide();
        }
        ctx.post(&GetRaidProtectionSettings { room_id });
    }

    fn save(&mut self, ctx: &mut Ctx) {
        let (Some(known), Some(window)) = (self.settings, self.window.as_mut()) else { return };
        let Some(rules) = window.draft().filter(rules::is_valid) else { return };
        if self.saving || self.unconfirmed.is_some() {
            return;
        }
        let draft = Draft { room_id: known.room_id, rules, known };
        if known.rules.enabled || !rules.enabled {
            return self.send(ctx, draft, false);
        }
        window.set_saving(true);
        self.unconfirmed = Some(draft);
        let summary = if known.incident_active { CONFIRM_ACTIVE } else { CONFIRM_INACTIVE };
        let kind = AlertKind::ConfirmThen(ConfirmAction::EnableRaidProtection);
        ctx.emit(Event::Alert(Alert { kind, title: CONFIRM_TITLE.into(), summary: summary.into() }));
    }

    fn send(&mut self, ctx: &mut Ctx, draft: Draft, confirmed: bool) {
        self.saving = true;
        if let Some(window) = self.window.as_mut() {
            window.set_saving(true);
        }
        ctx.post(&SaveRaidProtectionSettings { room_id: draft.room_id, rules: draft.rules, confirmed });
    }

    fn confirmed(&mut self, ctx: &mut Ctx) {
        let Some(draft) = self.unconfirmed.take() else { return };
        if self.settings == Some(draft.known) && self.manages(draft.room_id) && !self.saving {
            self.send(ctx, draft, true);
        } else {
            self.dismissed();
        }
    }

    fn dismissed(&mut self) {
        self.unconfirmed = None;
        if !self.saving {
            self.finish_saving();
        }
    }

    fn on_settings(&mut self, ctx: &mut Ctx, settings: RaidProtectionSettings) {
        if !self.manages(settings.room_id) {
            return;
        }
        self.withdraw_confirmation(ctx);
        self.settings = Some(settings);
        if std::mem::take(&mut self.requested) {
            match self.window.as_mut() {
                Some(window) => window.update(ctx, settings),
                None => self.window = SettingsWindow::open(ctx, settings),
            }
            if let Some(window) = self.window.as_mut() {
                window.show(ctx);
            }
        } else if let Some(window) = self.window.as_mut().filter(|window| window.shows(settings.room_id)) {
            window.update(ctx, settings);
        }
    }

    fn on_result(&mut self, ctx: &mut Ctx, result: RaidProtectionSettingsResult) {
        let settings = result.settings;
        if !self.saving || !self.manages(settings.room_id) {
            return;
        }
        self.finish_saving();
        self.settings = Some(settings);
        if let Some(window) = self.window.as_mut().filter(|window| window.shows(settings.room_id)) {
            window.update(ctx, settings);
            if result.code == RAID_SETTINGS_SAVED {
                self.close(ctx);
            }
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "RoomEntryInfo" => {
                self.room_id = RoomEntryInfo::parse(r)?.room_id;
                self.entered = false;
            }
            "GetGuestRoomResult" => {
                let result = parse_guest_room_result(r)?;
                self.entered |= result.enter_room && result.room.id == self.room_id;
            }
            "RaidProtectionCapability" => {
                let capability = RaidProtectionCapability::parse(r)?;
                if !is_enabled(ctx) || capability.room_id != self.room_id || self.room_id <= 0 {
                    return Ok(());
                }
                if capability.can_manage {
                    self.can_manage = true;
                    ctx.emit(Event::RaidProtectionAvailable(true));
                } else {
                    self.clear(ctx);
                }
            }
            "RaidProtectionSettings" => self.on_settings(ctx, RaidProtectionSettings::parse(r)?),
            _ => self.on_result(ctx, RaidProtectionSettingsResult::parse(r)?),
        }
        Ok(())
    }
}

impl Module<Client> for RaidProtection {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(error) = self.handle(ctx, name, r) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) => {
                if let Some(room_id) = linked_room(link) {
                    self.request(ctx, room_id);
                }
            }
            Event::RoomSessionStarted { .. } | Event::RoomLeft => {
                self.clear(ctx);
                (self.room_id, self.entered) = (0, false);
            }
            Event::Confirmed(ConfirmAction::EnableRaidProtection) => self.confirmed(ctx),
            Event::Dismissed(ConfirmAction::EnableRaidProtection) => self.dismissed(),
            _ => {}
        }
        let Some(window) = self.window.as_mut().filter(|window| window.dialog.window.visible) else { return };
        match *event {
            Event::Press { x, y } => {
                window.dialog.press(&ctx.state.ui, x as i32, y as i32);
            }
            Event::Release { .. } => window.dialog.release(),
            Event::Hover { x, y } => window.hover(x as i32, y as i32),
            Event::Click { x, y } => match window.click(ctx, x as i32, y as i32) {
                Some(Click::Save) => self.save(ctx),
                Some(Click::Cancel) => self.close(ctx),
                None => {}
            },
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(window) = self.window.as_mut() {
            window.draw(ctx, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_name_a_room_with_digits_only() {
        assert_eq!(linked_room("navigator/raidprotection/12"), Some(12));
        for link in ["navigator/raidprotection/", "navigator/raidprotection/0", "navigator/raidprotection/+3", "navigator/goto/12"] {
            assert_eq!(linked_room(link), None, "{link}");
        }
        assert_eq!(linked_room("navigator/raidprotection/99999999999"), None);
    }

    #[test]
    fn only_the_entered_room_is_managed() {
        let raid = RaidProtection { room_id: 5, entered: true, can_manage: true, ..RaidProtection::default() };
        assert!(raid.manages(5) && !raid.manages(6));
        assert!(!RaidProtection { entered: false, ..raid }.manages(5));
    }
}
