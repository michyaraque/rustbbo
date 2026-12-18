use proto::messages::UnitKind;

use super::{AvatarMenu, locate, name};
use crate::engine::pick::Target;
use crate::host::{Ctx, Frame};
use crate::windows::WindowPainter;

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
        let (Some(unit), Some(boot)) = (state.units.get(index), state.boot.as_ref()) else { return };
        let own = unit.info.kind == UnitKind::User && state.me.as_ref().is_some_and(|m| m.id == unit.info.web_id);
        let relationship = match unit.info.kind {
            UnitKind::User => state.friends.get(&unit.info.web_id).map_or(0, |f| i32::from(f.relationship_status)),
            _ => 0,
        };
        let shown = name::Shown { index, name: &unit.info.name, kind: unit.info.kind, own, relationship };
        let mut tag = name::NameTag::new(&boot.content.ui.avatar_info.root, shown, now);
        let before = name::name_width(&tag.window);
        crate::windows::autosize(&mut tag.window, &boot.content.ui, &mut state.text);
        name::fit(&mut tag.window, before);
        tag.window.arrange();
        self.name_tag = Some(tag);
    }

    pub(super) fn draw_name(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else {
            self.name_tag = None;
            return;
        };
        let Some(tag) = self.name_tag.as_mut() else { return };
        let blend = tag.blend(now);
        let Some((rect, location)) = locate(state, view, tag.index).filter(|_| blend > 0.0 && self.window.is_none()) else {
            self.name_tag = None;
            return;
        };
        let b = tag.window.root.rect;
        let (x, y) = tag.anchor.place(rect, location, (b.w, b.h), tag.clearance);
        tag.window.origin = (x - b.x, y - b.y);
        let start = frame.overlay.quads.len();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).passive(&tag.window, &mut state.ui);
        for q in &mut frame.overlay.quads[start..] {
            q.opacity *= blend as f32;
        }
    }
}
