use proto::messages::UnitKind;

use super::{AvatarMenu, locate, name};
use crate::engine::pick::Target;
use crate::host::{Ctx, Frame, State};
use crate::windows::WindowPainter;

pub(super) fn build(state: &mut State, shown: name::Shown, now_ms: f64) -> Option<name::NameTag> {
    let boot = state.boot.as_ref()?;
    let mut tag = name::NameTag::new(&boot.content.ui.avatar_info.root, shown, now_ms);
    crate::windows::autosize(&mut tag.window, &boot.content.ui, &mut state.text);
    tag.window.arrange();
    Some(tag)
}

pub(super) fn relationship(state: &State, kind: UnitKind, user_id: i32) -> i32 {
    match kind {
        UnitKind::User => state.friends.get(&user_id).map_or(0, |f| i32::from(f.relationship_status)),
        _ => 0,
    }
}

pub(super) fn paint(tag: &mut name::NameTag, state: &mut State, frame: &mut Frame, now_ms: f64) -> bool {
    let blend = tag.blend(now_ms);
    let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return false };
    let Some((rect, location)) = locate(state, view, tag.index).filter(|_| blend > 0.0) else { return false };
    let b = tag.window.root.rect;
    let (x, y) = tag.anchor.place(rect, location, (b.w, b.h), tag.clearance);
    tag.window.origin = (x - b.x, y - b.y);
    let start = frame.overlay.quads.len();
    WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).passive(&tag.window, &mut state.ui);
    for q in &mut frame.overlay.quads[start..] {
        q.opacity *= blend as f32;
    }
    true
}

impl AvatarMenu {
    pub(super) fn hover_unit(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        let picked = match ctx.state.over_ui(x, y) {
            true => None,
            false => match crate::modules::game_room::picked_at(ctx.state, x, y) {
                Some(Target::Unit(index)) => Some(index),
                _ => None,
            },
        };
        if picked == self.hovered {
            return;
        }
        if self.window.is_none() && self.name_tag.as_ref().is_some_and(|t| Some(t.index) == self.hovered) {
            self.name_tag = None;
        }
        self.hovered = picked;
        if let Some(index) = picked.filter(|_| self.window.is_none()) {
            self.show_name(ctx, index);
        }
    }

    pub(super) fn show_name(&mut self, ctx: &mut Ctx, index: i32) {
        if self.name_tag.as_ref().is_some_and(|t| t.index == index) {
            return;
        }
        self.name_tag = None;
        let now = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let Some(unit) = state.units.get(index) else { return };
        let (user_id, kind) = (unit.info.web_id, unit.info.kind);
        let own = kind == UnitKind::User && state.me.as_ref().is_some_and(|m| m.id == user_id);
        let name = unit.info.name.clone();
        let shown = name::Shown { index, user_id, name: &name, kind, own, relationship: relationship(state, kind, user_id) };
        self.name_tag = build(state, shown, now);
    }

    pub(super) fn draw_name(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time() * 1000.0;
        let menu_open = self.window.is_some();
        let Some(tag) = self.name_tag.as_mut() else { return };
        if menu_open || !paint(tag, ctx.state, frame, now) {
            self.name_tag = None;
        }
    }
}
