use super::Room;
use super::click_outcome::{click, touch};
use super::pointing::{hit_at, picked_at};
use super::viewport::Dragging;
use super::zoom;
use crate::engine::pick::{Hit, Target};
use crate::host::{Ctx, Event, State, ToolbarIcon};
use crate::modules::game_avatar::moving;
use crate::modules::game_furni::actions;
use crate::modules::game_snowwar::SnowWarEvent;
use crate::scene::area_selection::Phase;

impl Room {
    pub(super) fn event_received(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Drag { .. } | Event::Click { .. } if ctx.state.pointer_captured => {}
            Event::Drag { .. } if ctx.state.area_selection.phase() == Phase::Selecting => {}
            Event::Drag { .. } if ctx.state.cinematic.controls_camera() || ctx.state.is_decorating() => {}
            Event::Drag { dx, dy } => {
                let pan = &mut ctx.state.screen.pan;
                *pan = [pan[0] + dx, pan[1] + dy];
                self.manual = true;
                self.dragging = Dragging::Moved;
            }
            Event::Release { .. } => self.release(ctx),
            Event::Toolbar(ToolbarIcon::MeMenu) => self.camera.reset(),
            Event::Wheel { x, y, .. } if ctx.state.over_ui(x, y) => {}
            Event::Wheel { .. } | Event::Zoom { .. } if !ctx.state.cinematic.allows_zoom() => {}
            Event::Wheel { steps, x, y } if ctx.state.modifiers.only_ctrl() => {
                ctx.state.cinematic.zoom_by_hand();
                self.zoom.zoom_by(ctx.state.screen.room_scale, steps, Some([x, y]));
            }
            Event::Zoom { level } => {
                ctx.state.cinematic.zoom_by_hand();
                self.zoom.animate(zoom::scale_of_level(level), None);
            }
            Event::MirrorRoom => self.mirror(ctx),
            Event::MoveCamera(change) => self.camera_moved(ctx, change),
            Event::Hover { x, y } if ctx.state.over_ui(x, y) => {
                self.hover = None;
                self.tile_cursor = None;
            }
            Event::Click { x, y } if ctx.state.over_ui(x, y) => {}
            Event::Hover { x, y } => self.hover(ctx, x, y),
            Event::RoomEntered { .. } => {
                ctx.state.assets.enter_room();
                self.hover = None;
                self.tile_cursor = None;
            }
            Event::RoomSessionStarted { .. } => ctx.state.room = None,
            Event::SnowWar(SnowWarEvent::StageLoad) => {
                self.reset_view(ctx);
                self.hover = None;
                self.tile_cursor = None;
            }
            Event::Press { x, y } if !ctx.state.over_ui(x, y) && moves_with_a_press(ctx.state) => {
                if let Some(target @ (Target::Furni(_) | Target::WallItem(_))) = picked_at(ctx.state, x, y)
                    && ctx.state.placing.is_none()
                    && actions::can_manipulate(ctx.state, target)
                {
                    actions::start_move(ctx, target);
                }
                if let Some(Target::Unit(index)) = picked_at(ctx.state, x, y)
                    && ctx.state.placing.is_none()
                    && moving::can_manipulate(ctx.state)
                {
                    moving::start_move(ctx, index);
                }
            }
            Event::DoubleClick { x, y } if !ctx.state.over_ui(x, y) && ctx.state.placing.is_none() => {
                if let Some(&Hit { target: target @ (Target::Furni(_) | Target::WallItem(_)), tag, .. }) = hit_at(ctx.state, x, y) {
                    ctx.emit(Event::UseObject { target, from: actions::UseFrom::Room(tag) });
                }
            }
            Event::Press { x, y } if !ctx.state.over_ui(x, y) && ctx.state.area_selection.look_through() => {
                let shift = ctx.state.modifiers.shift;
                if let Some(tile) = self.hover {
                    ctx.state.area_selection.mouse_down(tile, shift);
                }
            }
            Event::Press { x, y } if !ctx.state.over_ui(x, y) && ctx.state.modifiers.none() && !ctx.state.pointer_captured => {
                self.dragging = Dragging::Held;
            }
            Event::Click { x, y } if !ctx.state.over_ui(x, y) && ctx.state.area_selection.finish() => {}
            Event::Click { x, y } => click(ctx, x, y),
            Event::Touch(touched) => touch(ctx, touched),
            _ => {}
        }
    }
}

fn moves_with_a_press(state: &State) -> bool {
    let modifiers = state.modifiers;
    modifiers.only_alt() || (state.is_decorating() && !modifiers.ctrl && !modifiers.shift)
}
