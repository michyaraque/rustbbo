mod camera;
mod fitting_room;
mod model;
mod stance;

use std::hash::Hash;

use self::camera::{Framing, Zoom};
pub use self::fitting_room::FittingRoom;
use self::model::Model;
pub use self::model::Outfit;
use self::stance::Stance;
pub use self::stance::Turn;
use super::Catalog;
use super::view::Preview;
use crate::host::{Boot, Ctx, Me};
use crate::imaging::still::subject;
use crate::modules::game_avatar::render::pose;

#[derive(Default)]
pub struct AvatarPreview {
    model: Option<Model>,
    stance: Stance,
    zoom: Zoom,
    framing: Framing,
}

impl AvatarPreview {
    pub fn redress(&mut self) {
        self.model = None;
    }

    pub fn reset(&mut self) {
        if self.model.is_some() {
            *self = Self::default();
        }
    }

    fn wear(&mut self, outfit: Outfit, boot: &Boot, me: &Me, now_ms: f64) {
        if !self.model.as_ref().is_some_and(|model| model.wears(outfit, me)) {
            self.model = Some(Model::dress(outfit, boot, me, self.stance, now_ms));
            self.framing = Framing::default();
        }
    }

    fn update(&mut self, now_ms: f64) {
        self.zoom.update(now_ms);
        if let Some(model) = self.model.as_mut() {
            model.tick(now_ms);
        }
    }

    fn picture(&self, now_ms: f64) -> Option<impl Hash + use<>> {
        let model = self.model.as_ref()?;
        let unit = &model.unit;
        let mut pose = pose(unit, now_ms);
        if unit.look.rests(pose) {
            pose.counter = 0;
        }
        Some((model.appearance, pose, self.zoom.view()))
    }

    fn turn(&mut self, turn: Turn) {
        self.stance.turn(turn);
        if let Some(model) = self.model.as_mut() {
            model.face(self.stance);
        }
    }

    fn change_action(&mut self, now_ms: f64) {
        self.stance.change_action();
        if let Some(model) = self.model.as_mut() {
            model.act(self.stance, now_ms);
        }
    }
}

impl Catalog {
    pub(super) fn draw_avatar(&mut self, ctx: &mut Ctx, boot: &Boot, outfit: Outfit) -> Option<()> {
        let rect = self.view.as_ref()?.canvas_rect()?;
        let canvas = (rect.w, rect.h);
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let preview = &mut self.widgets.avatar;
        preview.wear(outfit, boot, state.me.as_ref()?, now_ms);
        preview.update(now_ms);
        let subject = subject((Preview::Avatar(outfit), preview.picture(now_ms), canvas));
        if self.canvas.shows(subject, &state.assets) {
            return Some(());
        }
        self.room.set_surfaces(None, None);
        let outcome = self.fitting_room.paint(&mut self.room, preview, (boot, state), (canvas, now_ms), self.canvas.begin());
        self.canvas.finish(subject, outcome, &state.assets);
        Some(())
    }

    fn shows_avatar(&self) -> bool {
        matches!(self.preview, Some(Preview::Avatar(_)))
    }

    pub(super) fn turn_avatar(&mut self, turn: Turn) -> bool {
        let shown = self.shows_avatar();
        if shown {
            self.widgets.avatar.turn(turn);
        }
        shown
    }

    pub(super) fn change_avatar_action(&mut self, ctx: &Ctx) {
        if self.shows_avatar() {
            self.widgets.avatar.change_action(ctx.time() * 1000.0);
        }
    }

    pub(super) fn toggle_avatar_zoom(&mut self) {
        if self.shows_avatar() {
            self.widgets.avatar.zoom.toggle();
        }
    }
}
