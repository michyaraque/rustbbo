use proto::messages::GroupDetails;
use ui::window::Window;

use super::{DELETION_ENABLED, Groups, MODERATOR, details, overview, room_info, texts, view};
use crate::host::Ctx;

const ROOM_INFO_ENABLED: &str = "groupRoomInfo.enabled";

impl Groups {
    pub(super) fn on_group_badge(&mut self, ctx: &mut Ctx, group_id: i32, code: String) {
        if let Some(group) = self.shown.as_mut().filter(|g| g.group_id == group_id) {
            group.badge_code = code.clone();
            let asset = self.images.asset(ctx, &code);
            if let Some(logo) = self.details.window.as_mut().and_then(|w| w.node_mut("group_logo")) {
                view::badge_widget(logo, asset.as_deref());
            }
        }
        if let Some(group) = self.room.group.as_mut().filter(|g| g.group_id == group_id) {
            group.badge_code = code.clone();
            self.refresh_room(ctx);
        }
        if let Some(data) = self.search.data.as_mut().filter(|d| d.group_id == group_id) {
            data.badge_code = code.clone();
            let asset = self.images.asset(ctx, &code);
            if let Some(logo) = self.members.window.as_mut().and_then(|w| w.node_mut("group_logo")) {
                view::badge_widget(logo, asset.as_deref());
            }
        }
    }

    pub(super) fn keep_badges(&mut self, ctx: &Ctx) {
        if self.profile.visible() {
            for code in self.profile.badge_codes() {
                self.images.asset(ctx, &code);
            }
        }
        let shown = self.shown.as_ref().filter(|_| self.details.visible()).map(|g| g.badge_code.clone());
        let room = self.room.group.as_ref().filter(|_| self.room.visible()).map(|g| g.badge_code.clone());
        let members = self.search.data.as_ref().filter(|_| self.members.visible()).map(|d| d.badge_code.clone());
        for code in [shown, room, members].into_iter().flatten() {
            self.images.asset(ctx, &code);
        }
    }

    pub(super) fn on_details(&mut self, ctx: &mut Ctx, group: GroupDetails) {
        let Some(texts) = texts(ctx) else { return };
        self.profile.on_group_details(ctx, &group, &mut self.images);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let showing = self.details.visible() && self.shown.as_ref().is_some_and(|g| g.group_id == group.group_id);
        if showing || group.open_details {
            let window = self.details.window.get_or_insert_with(|| overview::build(&boot.content.ui.groups));
            let badge = self.images.asset(ctx, &group.badge_code);
            let permissions = details::Permissions {
                deletion_enabled: texts.flag(DELETION_ENABLED),
                moderator: ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR),
            };
            let ui = &boot.content.ui;
            overview::fill(window, &group, &texts, badge.as_deref(), permissions.can_delete(&group));
            crate::windows::autosize(window, ui, &mut ctx.state.text);
            if group.open_details {
                window.visible = true;
            }
            self.shown = Some(group.clone());
        }
        if texts.flag(ROOM_INFO_ENABLED) && group.group_id == self.room.expected {
            self.room.expanded = true;
            self.room.group = Some(group);
            self.refresh_room(ctx);
        }
    }

    pub(super) fn refresh_room(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let code = self.room.group.as_ref().map(|g| g.badge_code.clone());
        let badge = code.and_then(|c| self.images.asset(ctx, &c));
        self.room.refresh(&boot.content.ui.groups, badge.as_deref());
        if let Some(window) = self.room.window.as_mut() {
            crate::windows::autosize(window, &boot.content.ui, &mut ctx.state.text);
            room_info::clear_icon(window);
        }
    }

    pub(super) fn close_details(&mut self) {
        self.details.close();
        self.shown = None;
    }

    pub(super) fn show_club_required(&mut self, ctx: &Ctx, manage: bool) {
        let (Some(boot), Some(texts)) = (ctx.state.boot.as_ref(), texts(ctx)) else { return };
        let window = self.club.window.get_or_insert_with(|| Window::new(boot.content.ui.groups.club_required.root.clone()));
        let key = if manage { "${group.hcrequired.info.manage}" } else { "${group.hcrequired.info.join}" };
        window.caption("info_txt", texts.localize(key));
        window.visible = true;
        window.arrange();
    }

    pub(super) fn on_room_info(&mut self, ctx: &mut Ctx, group_id: i32) {
        if !texts(ctx).is_some_and(|t| t.flag(ROOM_INFO_ENABLED)) {
            return;
        }
        if group_id > 0 {
            self.room.expected = group_id;
            ctx.send("GetGroupDetails", |w| {
                w.int(group_id).bool(false);
            });
        } else {
            self.room.expected = 0;
            self.room.close();
        }
    }
}
