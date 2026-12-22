use super::rotation::DragRotation;
use super::{Avatars, own_unit, tile_of};
use crate::engine::pick::Target;
use crate::host::{Ctx, Event};
use crate::modules::game_room::picked_at;

impl Avatars {
    pub(super) fn event_received(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } => ctx.state.units.map.clear(),
            Event::UseHabbicon { room_index, habbicon_id } => {
                let now = ctx.time() * 1000.0;
                let state = &mut *ctx.state;
                if !state.habbicons.enabled || room_index < 0 || habbicon_id <= 0 || state.room.is_none() {
                    return;
                }
                let name = state.habbicons.library.name_key(habbicon_id);
                if let Some(unit) = state.units.map.get_mut(&room_index) {
                    unit.habbicon.trigger(habbicon_id, now, name);
                }
            }
            Event::Selected(Some(Target::Unit(index)))
                if Some(index) != own_unit(ctx.state) && !ctx.state.wired_environment.has_click_user_wired =>
            {
                if let Some(unit) = ctx.state.units.get(index) {
                    let (x, y) = tile_of(unit);
                    ctx.send("LookTo", |w| {
                        w.int(x).int(y);
                    });
                }
            }
            Event::Press { x, y } if ctx.state.modifiers.none() && !ctx.state.over_ui(x, y) => {
                self.rotation = None;
                if ctx.state.spectator.is_watching() {
                    return;
                }
                let own = own_unit(ctx.state);
                let picked = picked_at(ctx.state, x, y);
                if let (Some(index), Some(Target::Unit(hit))) = (own, picked)
                    && index == hit
                    && let Some(unit) = ctx.state.units.get(index)
                {
                    let posture = unit.posture.as_deref();
                    if posture.is_none() || posture == Some("std") || (posture == Some("sit") && unit.can_stand_up) {
                        self.rotation = Some((index, DragRotation::new((x, y), ctx.time() * 1000.0, unit.body)));
                    }
                }
            }
            Event::Hover { x, y } => {
                let now = ctx.time() * 1000.0;
                let Some((index, rotation)) = self.rotation.as_mut() else { return };
                let direction = rotation.moved((x, y), now);
                if rotation.cancelled {
                    self.rotation = None;
                    return;
                }
                if let (Some(direction), Some(unit)) = (direction, ctx.state.units.map.get_mut(index)) {
                    unit.body = direction * 45;
                    unit.head = direction * 45;
                    ctx.state.pointer_captured = true;
                }
            }
            Event::Release { .. } => {
                let Some((index, rotation)) = self.rotation.take() else { return };
                let (Some(direction), Some(unit)) = (rotation.direction, ctx.state.units.get(index)) else { return };
                let (x, y) = DragRotation::look_at(direction, tile_of(unit));
                ctx.send("DragRotateAvatar", |w| {
                    w.int(x).int(y);
                });
            }
            _ => {}
        }
    }
}
