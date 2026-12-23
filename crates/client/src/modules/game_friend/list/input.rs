use proto::messages::SetRelationshipStatus;
use ui::layout::localize;
use ui::skin::Rect;

use super::asking::QUERY_LIMIT;
use super::dialogs::DialogKind;
use super::view::{self, Click, Field};
use super::{FILTER_FIELD, FriendList, INVITE_FIELD, NAME, QUERY_FIELD};
use crate::additions::{AdditionUse, FriendMenu};
use crate::host::{Ctx, Event, Focus, MessengerAction};

const WHEEL_STEP: i32 = 20;
pub(super) const LIST: &str = "list_content";

impl FriendList {
    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(chooser) = self.chooser.take_if(|c| c.window.contains(x, y)) {
            if let Some(status) = chooser.status_at(x, y) {
                ctx.post(&SetRelationshipStatus { friend_id: chooser.friend_id, status });
            }
            return;
        }
        if self.dialog_click(ctx, x, y) {
            return;
        }
        let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
        if !window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if let Some(click) = window.hit(x, y).and_then(|p| view::classify(&p)) {
            self.handle(ctx, click);
        }
    }

    pub(super) fn right_click(&self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(window) = self.window.as_ref().filter(|window| self.visible && window.accepts(&ctx.state.ui, x, y)) else { return };
        if let Some(friend) = window.hit(x, y).as_deref().and_then(view::friend_at) {
            ctx.emit(Event::Addition(AdditionUse::FriendMenuAsked(FriendMenu { friend, beside: Rect::new(x, y, 0, 0) })));
        }
    }

    pub(super) fn double_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.chooser.as_ref().is_some_and(|c| c.window.contains(x, y)) {
            return;
        }
        let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
        if !window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if let Some(Click::Friend(id)) = window.hit(x, y).and_then(|p| view::classify(&p))
            && self.friends.find(id).is_some_and(|f| f.friend.online)
        {
            ctx.emit(Event::Messenger(MessengerAction::Start(id)));
        }
    }

    pub(super) fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(chooser) = &self.chooser {
            if chooser.window.contains(x, y) {
                return;
            }
            self.chooser = None;
        }
        if let Some(dialog) = self.dialogs.iter_mut().rev().find(|d| d.window.contains(x, y)) {
            if dialog.window.drag_handle(x, y) {
                dialog.drag = Some((x - dialog.window.origin.0, y - dialog.window.origin.1));
            }
            return;
        }
        let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
        if window.accepts(&ctx.state.ui, x, y) && window.drag_handle(x, y) {
            self.drag = Some((x - window.origin.0, y - window.origin.1));
        }
    }

    pub(super) fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        for dialog in &mut self.dialogs {
            if let Some((dx, dy)) = dialog.drag {
                dialog.window.origin = (x - dx, y - dy);
            }
            dialog.window.hover(x, y, false);
        }
        let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            window.origin = (x - dx, y - dy);
            self.origin = Some(window.origin);
            self.chooser = None;
        }
        window.hover(x, y, false);
        let path = window.hit(x, y).unwrap_or_default();
        let tip = view::tooltip(&path)
            .map(|t| localize(&t, |k| ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(k))))
            .unwrap_or_default();
        if tip != self.info {
            self.info = tip.clone();
            window.caption("info_text", tip);
        }
        let over = path
            .last()
            .is_some_and(|l| l == "user_info_region" || l == "bg_region")
            .then(|| view::row_name(&path).map(str::to_string))
            .flatten();
        if over != self.hovered_row {
            if let Some(previous) = self.hovered_row.take() {
                view::hover_eye(&mut window.root, &previous, false);
            }
            if let Some(row) = over.as_deref() {
                view::hover_eye(&mut window.root, row, true);
            }
            self.hovered_row = over;
        }
    }

    pub(super) fn wheel(&mut self, x: i32, y: i32, steps: i32) {
        let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
        if window.scroll_at(x, y, -steps * WHEEL_STEP) {
            view::sync_list_scroller(&mut window.root);
            self.scroll = window.root.find(LIST).map_or(0, |l| l.scroll);
        }
    }

    pub(super) fn submit(&mut self, ctx: &mut Ctx, focus: &Focus) {
        match focus.field {
            FILTER_FIELD => {
                self.filter = focus.text.to_lowercase();
                ctx.state.focus = Some(focus.clone());
            }
            QUERY_FIELD => {
                self.query.text = focus.text.chars().take(QUERY_LIMIT).collect();
                self.search_avatar(ctx);
            }
            INVITE_FIELD => {
                let Some(index) = self.dialogs.iter().position(|d| matches!(d.kind, DialogKind::Invite { .. })) else { return };
                let DialogKind::Invite { ids, .. } = self.dialogs[index].kind.clone() else { return };
                if self.send_invite(ctx, &ids, &focus.text) {
                    self.dialogs.remove(index);
                    ctx.state.focus = None;
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    pub(super) fn sync_fields(&mut self, ctx: &mut Ctx) {
        let focus = ctx.state.focus.as_mut().filter(|f| f.owner == NAME);
        let field = focus.as_ref().map(|f| f.field);
        if let Some(focus) = focus
            && focus.field == QUERY_FIELD
            && focus.text.chars().count() > QUERY_LIMIT
        {
            focus.text = focus.text.chars().take(QUERY_LIMIT).collect();
        }
        let typed = ctx.state.focus.as_ref().filter(|f| f.owner == NAME).map(|f| f.text.clone()).unwrap_or_default();
        let mut changed = false;
        if let Some(filter) = self.filter_field.as_mut() {
            let focused = field == Some(FILTER_FIELD);
            let text = if focused { typed.clone() } else { filter.text.clone() };
            changed |= filter.text != text || filter.focused != focused;
            *filter = Field { text, focused };
        }
        let focused = field == Some(QUERY_FIELD);
        let text = if focused { typed.clone() } else { self.query.text.clone() };
        changed |= self.query.text != text || self.query.focused != focused;
        self.query = Field { text, focused };
        let invite_focused = field == Some(INVITE_FIELD);
        for dialog in &mut self.dialogs {
            if let DialogKind::Invite { message, .. } = &dialog.kind {
                let text = if invite_focused { typed.clone() } else { message.clone() };
                dialog.set_message(&text, invite_focused);
            }
        }
        if changed {
            self.dirty = true;
        }
    }
}
