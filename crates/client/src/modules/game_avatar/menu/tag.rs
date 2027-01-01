use proto::messages::UnitKind;
use ui::animation::Fading;

use super::blocked::DisplayName;
use super::subject::flag;
use super::{AvatarMenu, name};
use crate::engine::pick::Target;
use crate::host::{Ctx, Frame, State};
use crate::modules::game_avatar::own_unit;
use crate::scene::selection::select;
use crate::widgets::context_menu::locate;
use crate::windows::WindowPainter;

const SELECTS_FROM_THE_TOOLBAR: &str = "simple.memenu.enabled";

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
    let Some(boot) = state.boot.as_ref() else { return false };
    let Some((rect, location)) = locate::unit(state, tag.index).filter(|_| blend > 0.0) else { return false };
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

fn unit_under(state: &State, x: f32, y: f32) -> Option<i32> {
    let masks = state.assets.masks.as_ref().filter(|_| !state.over_ui(x, y) && !state.is_decorating())?;
    let (px, py) = state.screen.unzoom(x, y);
    let nearest =
        state.hits.first(|hit| matches!(hit.target, Target::Unit(_)) && masks.test(hit, px, py) && state.clickable(hit.target))?;
    if let Target::Unit(index) = nearest.target { Some(index) } else { None }
}

fn is_around(state: &State, index: i32, x: f32, y: f32) -> bool {
    let (px, py) = state.screen.unzoom(x, y);
    !state.over_ui(x, y) && state.hits.first(|hit| hit.target == Target::Unit(index) && hit.surrounds(px, py)).is_some()
}

impl AvatarMenu {
    pub(super) fn hover_unit(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        self.point_at(ctx, unit_under(ctx.state, x, y));
    }

    pub(super) fn follow_hovered(&mut self, ctx: &mut Ctx) {
        let (x, y) = (ctx.state.ui.mouse.0 as f32, ctx.state.ui.mouse.1 as f32);
        if self.hovered.is_some_and(|index| !is_around(ctx.state, index, x, y)) {
            self.hover_unit(ctx, x, y);
        }
    }

    pub(super) fn point_at(&mut self, ctx: &mut Ctx, picked: Option<i32>) {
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
        if !ctx.state.is_playing_game() && self.name_tag.as_ref().is_none_or(|t| t.index != index) {
            self.tag_unit(ctx, index, Fading::Stays);
        }
    }

    pub(super) fn show_bot_name(&mut self, ctx: &mut Ctx, index: i32) {
        self.window = None;
        self.unit = None;
        let waited = ctx.state.wired_environment.has_click_user_wired;
        self.tag_unit(ctx, index, if waited { Fading::Stays } else { Fading::Fades });
    }

    fn tag_unit(&mut self, ctx: &mut Ctx, index: i32, fading: Fading) {
        self.name_tag = None;
        let now = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let Some(unit) = state.units.get(index) else { return };
        let (user_id, kind) = (unit.info.web_id, unit.info.kind);
        let own = kind == UnitKind::User && state.me.as_ref().is_some_and(|m| m.id == user_id);
        let info = unit.info.clone();
        let name = DisplayName::of(state, &info);
        let fading = if own { Fading::Stays } else { fading };
        let shown = name::Shown { index, user_id, name, kind, fading, relationship: relationship(state, kind, user_id) };
        self.name_tag = build(state, shown, now);
    }

    pub(super) fn me_icon_clicked(&mut self, ctx: &mut Ctx) {
        let Some(index) = own_unit(ctx.state) else { return };
        if flag(ctx, SELECTS_FROM_THE_TOOLBAR) {
            select(ctx, Target::Unit(index));
        } else if self.is_user_menu_of(index) {
            self.dismiss();
        } else if !ctx.state.is_playing_game() && !ctx.state.is_decorating() {
            self.dismiss();
            self.tag_unit(ctx, index, Fading::Stays);
        }
    }

    pub(super) fn draw_name(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time() * 1000.0;
        let menu_open = self.window.is_some();
        let Some(tag) = self.name_tag.as_mut() else { return };
        if !menu_open && ctx.state.dressing.hides_hover_name(tag.index) {
            return;
        }
        if menu_open || !paint(tag, ctx.state, frame, now) {
            self.name_tag = None;
        }
    }
}
