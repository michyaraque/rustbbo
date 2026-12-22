mod browser;
mod inbox;
mod pages;
mod popup;
mod row;
mod settings;
mod texts;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    GetGroupInvitationSettings, GroupInvitationAction, GroupInvitationActionResult, GroupInvitationChange, GroupInvitationSettings,
    GroupInvitationUpdate, GroupMemberUpdate, GroupSearchResult, InvitationAnswer, RejectAllGroupInvitations, RespondToGroupInvitation,
    SetGroupInvitationSettings,
};
use proto::wire::{Reader, WireResult};

use self::browser::Browser;
use self::inbox::{Inbox, Waiting};
use self::popup::{InvitationPopup, Suppression};
use self::settings::SettingsWindow;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Focus, Frame};
use crate::session::club;
use crate::session::notification::{Notification, NotificationStyle};
use crate::windows::panel;

const NAME: &str = "game_group_invitations";
const SEARCH: &str = "search";
const OPEN_LINK: &str = "groups/open";
const INVITES_LINK: &str = "groups/invites";
const RECEIVED: &str = "${groups.invitation.notification}";
const ALL_REJECTED: &str = "${groups.invitation.reject_all.done}";
const CLUB_REQUIRED: &str = "${groups.create.hc_required}";
const LAST_MODE: usize = 2;

#[derive(Default)]
pub struct Invitations {
    browser: Browser,
    inbox: Inbox,
    popup: Option<InvitationPopup>,
    settings: Option<SettingsWindow>,
    settings_requested: bool,
    confirming: bool,
}

impl ModuleDef<Client> for Invitations {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Groups window, invitations received and who may invite the user")
        .deps(&["game_group_info"])
        .autoload(42)
        .layer(114)
        .packets(&[
            "GroupInvitationCount",
            "GroupInvitationUpdate",
            "GroupInvitationActionResult",
            "GroupInvitationSettings",
            "GroupSearchResult",
            "GuildMemberships",
            "GuildMembershipUpdated",
            "GuildMembershipRejected",
            "GroupDetailsChanged",
            "GroupDeactivated",
        ]);
}

fn notify(ctx: &mut Ctx, text: impl Into<String>, link: Option<&str>) {
    let notification = Notification::new(text, NotificationStyle::Info);
    ctx.emit(Event::Notify(match link {
        Some(link) => notification.link(link),
        None => notification,
    }));
}

fn result_text(code: i32) -> String {
    format!("${{groups.result.{code}}}")
}

fn own_id(ctx: &Ctx) -> i32 {
    ctx.state.me.as_ref().map_or(0, |me| me.id)
}

impl Invitations {
    fn set_count(&mut self, ctx: &mut Ctx, count: i32) {
        if ctx.state.pending.group_invitations() != count {
            ctx.state.pending.set_group_invitations(count);
            self.browser.show_count(count, &self.inbox);
        }
    }

    fn respond(&mut self, ctx: &mut Ctx, invitation_id: i32, answer: InvitationAnswer) {
        if self.inbox.start(invitation_id) {
            self.refresh_actions(ctx);
            ctx.post(&RespondToGroupInvitation { invitation_id, answer });
        }
    }

    fn refresh_actions(&mut self, ctx: &Ctx) {
        self.browser.show_actions(ctx.state.pending.group_invitations(), &self.inbox);
        if let (Some(popup), Some(current)) = (self.popup.as_mut(), self.inbox.current()) {
            popup.set_busy(self.inbox.is_busy(current.invitation_id));
        }
    }

    fn present_next(&mut self, ctx: &mut Ctx) {
        while let Some(next) = self.inbox.advance() {
            let Waiting::Shown(invitation) = next else {
                notify(ctx, RECEIVED, Some(INVITES_LINK));
                continue;
            };
            let (group, invitation_id) = (invitation.group.clone(), invitation.invitation_id);
            let busy = self.inbox.is_busy(invitation_id);
            if self.popup.is_none() {
                self.popup = InvitationPopup::open(ctx);
            }
            if let Some(popup) = self.popup.as_mut() {
                popup.show(ctx, &group);
                popup.set_busy(busy);
            }
            return;
        }
    }

    fn put_off(&mut self, ctx: &mut Ctx) {
        self.inbox.put_off();
        if let Some(popup) = self.popup.as_mut() {
            popup.hide();
        }
        self.present_next(ctx);
    }

    fn remove(&mut self, ctx: &mut Ctx, invitation_id: i32) {
        let Some(was_shown) = self.inbox.remove(invitation_id) else { return };
        if was_shown {
            if let Some(popup) = self.popup.as_mut() {
                popup.hide();
            }
            self.present_next(ctx);
        }
        self.browser.remove(ctx, invitation_id, &self.inbox);
    }

    fn on_result(&mut self, ctx: &mut Ctx, result: GroupInvitationActionResult) {
        if result.action == GroupInvitationAction::RejectAll {
            return self.on_all_rejected(ctx, &result);
        }
        self.inbox.finish(result.invitation_id);
        self.refresh_actions(ctx);
        if let Some(count) = result.count {
            self.set_count(ctx, count);
        }
        if !result.still_pending && result.action != GroupInvitationAction::Cancel {
            self.remove(ctx, result.invitation_id);
        }
        if let Some(group) = &result.group {
            self.browser.update_group(ctx, group, &self.inbox);
        }
        if result.result_code == 0 {
            return;
        }
        let shown = self.inbox.current().is_some_and(|current| current.invitation_id == result.invitation_id);
        match (self.popup.as_mut().filter(|_| shown), ctx.state.boot.as_ref()) {
            (Some(popup), Some(boot)) => popup.show_error(result.result_code, &boot.gamedata.texts),
            _ => notify(ctx, result_text(result.result_code), Some(INVITES_LINK)),
        }
    }

    fn on_all_rejected(&mut self, ctx: &mut Ctx, result: &GroupInvitationActionResult) {
        self.inbox.rejecting_all = false;
        if let Some(count) = result.count {
            self.set_count(ctx, count);
        }
        self.refresh_actions(ctx);
        if result.result_code != 0 {
            return notify(ctx, result_text(result.result_code), None);
        }
        self.inbox.clear_waiting();
        if let Some(popup) = self.popup.as_mut() {
            popup.hide();
        }
        self.browser.all_rejected(ctx, &self.inbox);
        notify(ctx, ALL_REJECTED, None);
    }

    fn on_update(&mut self, ctx: &mut Ctx, update: GroupInvitationUpdate) {
        self.set_count(ctx, update.count);
        match update.change {
            GroupInvitationChange::Removed => self.remove(ctx, update.invitation_id),
            GroupInvitationChange::Received(_) if self.inbox.knows(update.invitation_id) => {}
            GroupInvitationChange::Received(received) => {
                self.browser.receive(ctx, update.invitation_id, &received, &self.inbox);
                if self.inbox.receive(update.invitation_id, received.room_id, received.group) {
                    self.present_next(ctx);
                } else {
                    notify(ctx, RECEIVED, Some(INVITES_LINK));
                }
            }
            GroupInvitationChange::Unknown(_) => {}
        }
    }

    fn open_settings(&mut self, ctx: &mut Ctx) {
        if self.settings.is_none() {
            self.settings = SettingsWindow::open(ctx);
        }
        let Some(settings) = self.settings.as_mut() else { return };
        settings.show(ctx);
        if !self.settings_requested {
            self.settings_requested = true;
            settings.set_waiting(true);
            ctx.post(&GetGroupInvitationSettings);
        }
    }

    fn change_mode(&mut self, ctx: &mut Ctx, mode: usize) {
        let Some(settings) = self.settings.as_mut().filter(|_| !self.settings_requested && mode <= LAST_MODE) else { return };
        self.settings_requested = true;
        settings.set_waiting(true);
        ctx.post(&SetGroupInvitationSettings { mode: mode as i32 });
    }

    fn on_settings(&mut self, ctx: &mut Ctx, received: GroupInvitationSettings) {
        self.settings_requested = false;
        if let Some(settings) = self.settings.as_mut() {
            settings.receive(received.result_code, received.mode);
        }
        if received.result_code != 0 {
            notify(ctx, result_text(received.result_code), None);
        }
    }

    fn ask_to_reject_all(&mut self, ctx: &mut Ctx) {
        if ctx.state.pending.group_invitations() == 0 || self.inbox.rejecting_all || self.confirming {
            return;
        }
        self.confirming = true;
        ctx.emit(Event::Alert(Alert {
            kind: AlertKind::ConfirmThen(ConfirmAction::RejectGroupInvitations),
            title: "${groups.invitation.reject_all.title}".into(),
            summary: "${groups.invitation.reject_all.confirm}".into(),
        }));
    }

    fn reject_all(&mut self, ctx: &mut Ctx) {
        self.confirming = false;
        if ctx.state.pending.group_invitations() == 0 || self.inbox.rejecting_all {
            return;
        }
        self.inbox.rejecting_all = true;
        self.refresh_actions(ctx);
        ctx.post(&RejectAllGroupInvitations);
    }

    fn create_group(&mut self, ctx: &mut Ctx) {
        let subscription = &ctx.state.club.purse;
        if subscription.vip && subscription.minutes_until_expiration(ctx.time()) > 0 {
            ctx.post(&proto::messages::GetGuildCreationInfo);
        } else {
            ctx.emit(club::open_center());
            notify(ctx, CLUB_REQUIRED, None);
        }
    }

    fn reset(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.confirming) {
            ctx.emit(Event::ConfirmWithdrawn(ConfirmAction::RejectGroupInvitations));
        }
        self.settings_requested = false;
        self.inbox = Inbox::default();
        self.browser.reset(ctx);
        if let Some(settings) = self.settings.as_mut() {
            settings.hide();
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.hide();
        }
        self.set_count(ctx, 0);
    }

    fn click_popup(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(click) = self.popup.as_mut().and_then(|popup| popup.click(ctx, x, y)) else { return false };
        let current = self.inbox.current().map(|current| current.invitation_id);
        match click {
            popup::Click::Accept | popup::Click::Reject => {
                let answer = if click == popup::Click::Accept { InvitationAnswer::Accept } else { InvitationAnswer::Reject };
                if let Some(id) = current {
                    self.respond(ctx, id, answer);
                }
            }
            popup::Click::Later => self.put_off(ctx),
            popup::Click::Suppressed(suppression) => {
                self.inbox.suppress_room(suppression == Suppression::ThisRoom);
                self.inbox.suppress_everything = suppression == Suppression::Everywhere;
            }
            popup::Click::Handled => {}
        }
        true
    }

    fn click_settings(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(picked) = self.settings.as_mut().and_then(|settings| settings.click(ctx, x, y)) else { return false };
        if let Some(mode) = picked {
            self.change_mode(ctx, mode);
        }
        true
    }

    fn click_browser(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let path = self.browser.window().and_then(|window| panel::clicked(&window.dialog.window, &ctx.state.ui, x, y));
        let Some(click) = path.and_then(|path| window::classify(&path)) else { return };
        match click {
            window::Click::Close => {
                self.browser.close();
                ctx.state.focus.take_if(|focus| focus.owner == NAME);
            }
            window::Click::Settings => self.open_settings(ctx),
            window::Click::RejectAll => self.ask_to_reject_all(ctx),
            window::Click::Create => self.create_group(ctx),
            window::Click::Previous => self.browser.turn(ctx, -1, &self.inbox),
            window::Click::Next => self.browser.turn(ctx, 1, &self.inbox),
            window::Click::Search => ctx.state.focus = Some(Focus::new(NAME, SEARCH, self.browser.typed())),
            window::Click::Section(section) => self.browser.choose(ctx, section, &self.inbox),
            window::Click::Open(row) => {
                if let Some(entry) = self.browser.entry(row) {
                    ctx.emit(Event::ClientLink(format!("group/{}", entry.group.group_id)));
                }
            }
            window::Click::HomeRoom(row) => {
                if let Some(entry) = self.browser.entry(row).filter(|entry| entry.group.home_room_id > 0) {
                    ctx.emit(Event::ClientLink(format!("navigator/goto/{}", entry.group.home_room_id)));
                }
            }
            window::Click::Accept(row) | window::Click::Reject(row) => {
                let accepted = matches!(click, window::Click::Accept(_));
                let answer = if accepted { InvitationAnswer::Accept } else { InvitationAnswer::Reject };
                if let Some(id) = self.browser.entry(row).and_then(|entry| entry.invitation_id()) {
                    self.respond(ctx, id, answer);
                }
            }
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "GroupInvitationCount" => {
                let count = r.int()?;
                self.set_count(ctx, count);
            }
            "GroupInvitationUpdate" => self.on_update(ctx, GroupInvitationUpdate::parse(r)?),
            "GroupInvitationActionResult" => self.on_result(ctx, GroupInvitationActionResult::parse(r)?),
            "GroupInvitationSettings" => self.on_settings(ctx, GroupInvitationSettings::parse(r)?),
            "GroupSearchResult" => self.browser.on_result(ctx, GroupSearchResult::parse(r)?, &self.inbox),
            "GuildMemberships" => self.browser.on_memberships(ctx, &self.inbox),
            "GuildMembershipUpdated" => {
                if GroupMemberUpdate::parse(r)?.member.user_id == own_id(ctx) {
                    self.browser.refresh(ctx, &self.inbox);
                }
            }
            "GuildMembershipRejected" => {
                let (_group, user_id) = (r.int()?, r.int()?);
                if user_id == own_id(ctx) {
                    self.browser.refresh(ctx, &self.inbox);
                }
            }
            _ => self.browser.refresh(ctx, &self.inbox),
        }
        Ok(())
    }
}

impl Module<Client> for Invitations {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(error) = self.handle(ctx, name, r) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => self.reset(ctx),
            Event::ClientLink(link) if link == OPEN_LINK => self.browser.open(ctx, browser::Entry::Overview, &self.inbox),
            Event::ClientLink(link) if link == INVITES_LINK => self.browser.open(ctx, browser::Entry::Invitations, &self.inbox),
            Event::Confirmed(ConfirmAction::RejectGroupInvitations) => self.reject_all(ctx),
            Event::Dismissed(ConfirmAction::RejectGroupInvitations) => self.confirming = false,
            &Event::Press { x, y } => {
                let ui = &ctx.state.ui;
                let popup = self.popup.as_mut().map(|popup| &mut popup.dialog);
                let settings = self.settings.as_mut().map(|settings| &mut settings.dialog);
                let overview = self.browser.window_mut().map(|window| &mut window.dialog);
                for dialog in popup.into_iter().chain(settings).chain(overview) {
                    dialog.press(ui, x as i32, y as i32);
                }
            }
            Event::Release { .. } => {
                let popup = self.popup.as_mut().map(|popup| &mut popup.dialog);
                let settings = self.settings.as_mut().map(|settings| &mut settings.dialog);
                let overview = self.browser.window_mut().map(|window| &mut window.dialog);
                popup.into_iter().chain(settings).chain(overview).for_each(|dialog| dialog.release());
            }
            &Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(popup) = self.popup.as_mut() {
                    popup.hover(x, y);
                }
                if let Some(settings) = self.settings.as_mut() {
                    settings.hover(x, y);
                }
                if let Some(window) = self.browser.window_mut() {
                    window.hover(ctx, x, y);
                }
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(window) = self.browser.window_mut() {
                    panel::wheel(&mut window.dialog.window, steps, x as i32, y as i32);
                }
            }
            &Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if !self.click_popup(ctx, x, y) && !self.click_settings(ctx, x, y) {
                    self.click_browser(ctx, x, y);
                }
            }
            Event::Submit { focus } if focus.is(NAME, SEARCH) => self.browser.search_now(ctx, &self.inbox),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.browser.update(ctx, &self.inbox);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(window) = self.browser.window_mut() {
            window.draw(ctx, frame);
        }
        if let Some(settings) = self.settings.as_mut() {
            settings.draw(ctx, frame);
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.draw(ctx, frame);
        }
    }
}
