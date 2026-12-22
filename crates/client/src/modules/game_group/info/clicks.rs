use super::group_actions::join;
use super::{Groups, NAME, PAGE_FIELD, confirm, details, members, profile_view, room_info};
use crate::host::Ctx;

impl Groups {
    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(index) = self.confirms.iter().rposition(|c| c.window.accepts(&ctx.state.ui, x, y)) {
            if let Some(answer) = self.confirms[index].window.hit(x, y).and_then(|p| confirm::classify(&p)) {
                self.answer(ctx, index, answer);
            }
            return;
        }
        if self.pick_type(ctx, x, y) {
            return;
        }
        let page_focused = ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, PAGE_FIELD));
        if let Some(window) = self.members.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            let action = window.hit(x, y).and_then(|p| members::classify(&p));
            if page_focused && !matches!(action, Some(members::Action::PageInput | members::Action::Close)) {
                ctx.state.focus = None;
                self.navigate_to_input_page(ctx);
            } else if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME)
                && !matches!(action, Some(members::Action::Filter | members::Action::PageInput))
            {
                ctx.state.focus = None;
            }
            if let Some(action) = action {
                self.member_action(ctx, action);
            }
            return;
        }
        if page_focused {
            ctx.state.focus = None;
            self.navigate_to_input_page(ctx);
        }
        if let Some(window) = self.club.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            let path = window.hit(x, y).unwrap_or_default();
            if path.iter().any(|p| matches!(p.as_str(), "header_button_close" | "cancel_link_region")) {
                self.club.close();
            } else if path.iter().any(|p| matches!(p.as_str(), "join_button" | "more_info_link_region")) {
                ctx.emit(crate::session::club::open_center());
                self.club.close();
            }
            return;
        }
        if let Some(window) = self.details.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            if let Some(action) = window.hit(x, y).and_then(|p| details::classify(&p)) {
                self.details_action(ctx, action);
            }
            return;
        }
        if let Some(path) = self.profile.window().filter(|w| w.accepts(&ctx.state.ui, x, y)).map(|w| w.hit(x, y).unwrap_or_default()) {
            if let Some(action) = profile_view::classify(&path) {
                self.profile.act(ctx, action);
            } else if let (Some(action), Some(group)) = (details::classify(&path), self.profile.group().cloned()) {
                self.group_action(ctx, group, action, true);
            }
            return;
        }
        if let Some(window) = self.room.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            let Some(action) = window.hit(x, y).and_then(|p| room_info::classify(&p)) else { return };
            let Some(group) = self.room.group.clone() else { return };
            match action {
                room_info::Action::Toggle => {
                    self.room.expanded = !self.room.expanded;
                    self.refresh_room(ctx);
                }
                room_info::Action::Info => ctx.send("GetGroupDetails", |w| {
                    w.int(group.group_id).bool(true);
                }),
                room_info::Action::Manage => ctx.send("GetGuildEditInfo", |w| {
                    w.int(group.group_id);
                }),
                room_info::Action::Join => {
                    if let Some(w) = self.room.window.as_mut() {
                        w.enable("join_button", false);
                    }
                    join(ctx, group.group_id);
                }
            }
        }
    }
}
