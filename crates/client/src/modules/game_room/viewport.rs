use glam::DVec2;

use super::camera::{Camera, Following};
use super::planes::PlaneCache;
use super::{Room, RoomView, zoom};
use crate::scene::camera_move::CameraMove;
use crate::engine::options::Switch;
use crate::host::{Ctx, NORMAL_ROOM_LEVEL};
use crate::modules::game_avatar::own_unit;

const ALWAYS_CENTER: &str = "room.dragging.always_center";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Dragging {
    #[default]
    No,
    Held,
    Moved,
}

fn middle_of(at: DVec2, factor: f32) -> [f32; 2] {
    [-(at.x as f32 * factor).round(), -(at.y as f32 * factor).round()]
}

impl Room {
    pub(super) fn move_camera(&mut self, ctx: &mut Ctx, dt: f32) {
        let state = &mut *ctx.state;
        let Some(view) = state.room.as_ref().filter(|view| view.is_ready()) else { return };
        if state.cinematic.controls_camera() {
            return;
        }
        if let Some(middle) = view.fixed_camera() {
            state.screen.pan = [-middle.x.round() as f32, -middle.y.round() as f32];
            return;
        }
        if let Some(unit) = state.dressing.followed.and_then(|index| state.units.get(index)) {
            let at = view.geometry.screen_point(unit.motion.position());
            state.screen.pan = middle_of(at, state.screen.room_factor());
            self.manual = true;
            return;
        }
        if state.screen.mirrored {
            return;
        }
        let own = own_unit(state).and_then(|index| state.units.get(index)).map(|unit| unit.motion.position());
        let scene = own.and_then(|target| view.camera_scene(target, state.screen.size()));
        let Some(scene) = scene else {
            if !self.manual {
                let screen = &mut state.screen;
                let middle = view.framing((screen.width as f32 / screen.room_scale, screen.height as f32 / screen.room_scale));
                screen.pan = [-middle[0], -middle[1]];
            }
            return;
        };
        if self.dragging != Dragging::No || state.screen.room_scale != 1.0 {
            return;
        }
        let following = if state.is_on(Switch::CameraFollow) { Following::On } else { Following::Off };
        state.screen.pan = self.camera.follow(&scene, state.screen.pan, following, f64::from(dt) * 1000.0);
    }

    pub(super) fn camera_moved(&mut self, ctx: &mut Ctx, change: CameraMove) {
        let state = &mut *ctx.state;
        let Some(view) = state.room.as_ref().filter(|view| view.is_ready()) else { return };
        let pan = state.screen.pan;
        match change {
            CameraMove::By { dx, dy } => state.screen.pan = [pan[0] + dx, pan[1] + dy],
            CameraMove::To(at) => state.screen.pan = middle_of(view.geometry.screen_point(at), state.screen.room_factor()),
            CameraMove::Scale(scale) => return self.zoom.animate(scale, None),
            CameraMove::Reset => return self.reset_view(ctx),
        }
        self.manual = true;
        self.camera.released(state.screen.pan, state.screen.room_factor());
    }

    pub(super) fn release(&mut self, ctx: &Ctx) {
        if std::mem::take(&mut self.dragging) != Dragging::Moved {
            return;
        }
        self.camera.released(ctx.state.screen.pan, ctx.state.screen.room_factor());
        if ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(ALWAYS_CENTER)) {
            self.camera.reset();
        }
    }

    pub(super) fn reset_view(&mut self, ctx: &mut Ctx) {
        self.zoom_to(ctx, NORMAL_ROOM_LEVEL);
        ctx.state.screen.pan = [0.0, 0.0];
        ctx.state.screen.mirrored = false;
        self.manual = false;
        self.camera = Camera::default();
        self.dragging = Dragging::No;
        self.planes = PlaneCache::default();
    }

    fn zoom_to(&mut self, ctx: &mut Ctx, level: i32) {
        self.zoom.stop();
        ctx.state.screen.set_room_level(level);
    }

    pub(super) fn animate_zoom(&mut self, ctx: &mut Ctx, dt: f32) {
        if ctx.state.cinematic.zooming {
            self.zoom.stop();
        }
        let screen = &mut ctx.state.screen;
        let current = screen.room_scale;
        if let Some(step) = self.zoom.update(current, dt * 1000.0) {
            if ctx.state.room.as_ref().is_some_and(|v| v.is_ready()) {
                let center = [(screen.width / 2) as f32 + screen.pan[0], (screen.height / 2) as f32 + screen.pan[1]];
                let pivot = step.pivot.unwrap_or([(screen.width / 2) as f32, (screen.height / 2) as f32]);
                let shift = zoom::pan_shift(center, pivot, current, step.scale);
                screen.pan = [screen.pan[0] + shift[0], screen.pan[1] + shift[1]];
                if !screen.mirrored {
                    self.camera.place(screen.pan, step.scale);
                }
                self.manual |= step.pivot.is_some();
            }
            screen.set_room_scale(step.scale);
        }
        screen.room_level = zoom::level(zoom::nearest(self.zoom.controllable(screen.room_scale)));
    }

    pub(super) fn mirror(&mut self, ctx: &mut Ctx) {
        if ctx.state.cinematic.is_running() || !ctx.state.room.as_ref().is_some_and(RoomView::is_ready) {
            return;
        }
        ctx.state.cinematic.zoom_by_hand();
        let screen = &mut ctx.state.screen;
        screen.mirror();
        if !screen.mirrored {
            self.camera.place(screen.pan, screen.room_scale);
        }
    }
}
