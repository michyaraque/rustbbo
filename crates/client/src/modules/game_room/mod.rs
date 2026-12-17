mod planes;
mod state;
#[cfg(test)]
mod tests;
mod zoom;

use framework::{Manifest, Module, ModuleDef};
use glam::DVec2;
use proto::messages::{AreaHide, FloorHeightMap, HeightMap, RoomEntryTile, RoomProperty, RoomReady, RoomVisualizationSettings};
use proto::wire::{Reader, WireResult};
use room::heightmap::FloorMap;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, NORMAL_ROOM_LEVEL};
use crate::modules::game_furni::actions;
pub use planes::PlanePainter;
pub use state::RoomView;

const CURSOR: &str = "TileCursor";

#[derive(Default)]
pub struct Room {
    pan: [f32; 2],
    layers: Vec<room::materials::PlaneLayer>,
    hover: Option<(i32, i32)>,
    cursor: room::furni::Visualizer,
    cursor_layers: Vec<room::furni::Layer>,
    zoom: zoom::ZoomAnimation,
}

impl ModuleDef<Client> for Room {
    const MANIFEST: Manifest = Manifest::new("game_room")
        .describe("Room model, planes, camera and tile picking")
        .later(&["game_furni", "game_wall_items", "game_avatar", "game_wired_effects", "game_furni_label", "game_area_hide", "game_avatar_menu", "game_infostand", "game_walk", "game_room_color"])
        .packets(&[
            "RoomReady",
            "RoomProperty",
            "FloorHeightMap",
            "AreaHide",
            "HeightMap",
            "HeightMapUpdate",
            "RoomVisualizationSettings",
            "RoomEntryTile",
            "YouAreOwner",
            "YouAreController",
            "YouAreNotController",
            "CloseConnection",
        ])
        .layer(0);
}

impl Room {
    fn zoom_to(&mut self, ctx: &mut Ctx, level: i32) {
        self.zoom.stop();
        ctx.state.screen.set_room_level(level);
    }

    fn animate_zoom(&mut self, ctx: &mut Ctx, dt: f32) {
        let screen = &mut ctx.state.screen;
        let current = screen.room_scale;
        if let Some(step) = self.zoom.update(current, dt * 1000.0) {
            if let Some(o) = ctx.state.room.as_ref().filter(|v| v.is_ready()).map(|v| v.center_offset()) {
                let center = [(screen.width / 2) as f32 + o[0] + self.pan[0], (screen.height / 2) as f32 + o[1] + self.pan[1]];
                let pivot = step.pivot.unwrap_or([(screen.width / 2) as f32, (screen.height / 2) as f32]);
                let shift = zoom::pan_shift(center, pivot, current, step.scale);
                self.pan = [self.pan[0] + shift[0], self.pan[1] + shift[1]];
            }
            screen.set_room_scale(step.scale);
        }
        screen.room_level = zoom::level(zoom::nearest(self.zoom.controllable(screen.room_scale)));
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        if name == "RoomReady" {
            let m = RoomReady::parse(r)?;
            if ctx.state.room.as_ref().is_some_and(|v| v.room_id == m.room_id) {
                return Ok(());
            }
            log::info!("entering room {} ({})", m.room_id, m.model);
            ctx.state.room = Some(RoomView::new(m.room_id, m.model));
            self.zoom_to(ctx, NORMAL_ROOM_LEVEL);
            self.pan = [0.0, 0.0];
            ctx.emit(Event::RoomEntered { room_id: m.room_id });
            return Ok(());
        }
        if name == "CloseConnection" {
            ctx.state.room = None;
            ctx.emit(Event::RoomLeft);
            return Ok(());
        }
        let Some(view) = ctx.state.room.as_mut() else {
            return Ok(());
        };
        match name {
            "RoomProperty" => {
                let p = RoomProperty::parse(r)?;
                match p.key.as_str() {
                    "floor" => view.floor_type = p.value,
                    "wallpaper" => view.wall_type = p.value,
                    _ => {}
                }
            }
            "FloorHeightMap" => {
                let m = FloorHeightMap::parse(r)?;
                view.set_floor(FloorMap::parse(&m.map, m.small, m.fixed_walls_height));
                view.set_area_hides(&m.area_hides);
            }
            "AreaHide" => view.update_area_hide(AreaHide::parse(r)?),
            "HeightMap" => view.set_stack(HeightMap::parse(r)?),
            "HeightMapUpdate" => {
                for _ in 0..(r.byte()? as u8) {
                    let (x, y, v) = (r.byte()? as u8 as i32, r.byte()? as u8 as i32, r.short()?);
                    view.update_stack(x, y, v);
                }
            }
            "RoomVisualizationSettings" => {
                let s = RoomVisualizationSettings::parse(r)?;
                view.set_settings(s.walls_hidden, s.wall_thickness, s.floor_thickness);
            }
            "RoomEntryTile" => {
                let t = RoomEntryTile::parse(r)?;
                view.set_entry(t.x, t.y);
            }
            "YouAreOwner" => view.rights.owner = true,
            "YouAreController" => {
                r.int()?;
                view.rights.controller = r.int()?;
            }
            "YouAreNotController" => view.rights.controller = 0,
            _ => {}
        }
        Ok(())
    }
}

pub fn hit_at(state: &crate::host::State, x: f32, y: f32) -> Option<&crate::engine::pick::Hit> {
    let (px, py) = state.screen.unzoom(x, y);
    let masks = state.assets.masks.as_ref()?;
    state.hits.iter().find(|h| masks.test(h, px, py))
}

pub fn picked_at(state: &crate::host::State, x: f32, y: f32) -> Option<Target> {
    hit_at(state, x, y).map(|h| h.target)
}

const BUTTON_LOGICS: [&str; 2] = ["furniture_multistate", "furniture_present"];

fn pointer_wanted(state: &crate::host::State) -> bool {
    let (x, y) = state.ui.mouse;
    let (px, py) = state.screen.unzoom(x as f32, y as f32);
    let Some(masks) = state.assets.masks.as_ref() else { return false };
    match state.hits.iter().find(|h| masks.test(h, px, py)).map(|h| h.target) {
        Some(Target::Unit(_)) => true,
        Some(Target::Furni(id)) => state.furni.floor.get(&id).is_some_and(|f| {
            let library = state.assets.peek(assets::gamedata::base_class(&f.class));
            library.and_then(|l| l.library.furni.as_ref()).is_some_and(|m| BUTTON_LOGICS.contains(&&*m.logic_type))
        }),
        _ => false,
    }
}

impl Module<Client> for Room {
    fn unload(&mut self, ctx: &mut Ctx) {
        ctx.state.room = None;
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        ctx.state.hover_tile = self.hover;
        self.animate_zoom(ctx, dt);
        if let Some(view) = ctx.state.room.as_ref().filter(|v| v.is_ready()) {
            let o = view.center_offset();
            ctx.state.screen.camera = [(o[0] + self.pan[0]).round(), (o[1] + self.pan[1]).round()];
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Drag { .. } | Event::Click { .. } if ctx.state.pointer_captured => {}
            Event::Drag { .. } if ctx.state.area_selection.phase() == crate::area_selection::Phase::Selecting => {}
            Event::Drag { dx, dy } => {
                self.pan[0] += dx;
                self.pan[1] += dy;
            }
            Event::Wheel { x, y, .. } if ctx.state.over_ui(x, y) => {}
            Event::Wheel { steps, x, y } if ctx.state.modifiers.only_ctrl() => {
                self.zoom.zoom_by(ctx.state.screen.room_scale, steps, Some([x, y]));
            }
            Event::Zoom { level } => self.zoom.animate(zoom::scale_of_level(level), None),
            Event::Hover { x, y } if ctx.state.over_ui(x, y) => self.hover = None,
            Event::Click { x, y } if ctx.state.over_ui(x, y) => {}
            Event::Hover { x, y } => {
                let (lx, ly) = ctx.state.screen.room_point(x, y);
                let local = DVec2::new(lx, ly);
                self.hover = ctx.state.room.as_ref().and_then(|v| v.pick(local));
                if let Some(tile) = self.hover {
                    ctx.state.area_selection.mouse_move(tile);
                }
                let placing_wall = matches!(
                    ctx.state.placing,
                    Some(crate::host::Placement::Inventory { wall: true, .. } | crate::host::Placement::MoveWall(_))
                );
                ctx.state.hover_wall = if placing_wall { ctx.state.room.as_ref().and_then(|v| v.wall_spot(local)) } else { None };
            }
            Event::RoomEntered { .. } => self.hover = None,
            Event::RoomSessionStarted { .. } => ctx.state.room = None,
            Event::Press { x, y } if !ctx.state.over_ui(x, y) && ctx.state.modifiers.only_alt() => {
                if let Some(target @ (Target::Furni(_) | Target::WallItem(_))) = picked_at(ctx.state, x, y) {
                    actions::start_move(ctx, target);
                }
            }
            Event::DoubleClick { x, y } if !ctx.state.over_ui(x, y) && ctx.state.placing.is_none() => {
                if let Some(&crate::engine::pick::Hit { target: target @ (Target::Furni(_) | Target::WallItem(_)), tag, .. }) =
                    hit_at(ctx.state, x, y)
                {
                    actions::double_click(ctx, target, tag);
                }
            }
            Event::Press { x, y } if !ctx.state.over_ui(x, y) && ctx.state.area_selection.look_through() => {
                let shift = ctx.state.modifiers.shift;
                if let Some(tile) = self.hover {
                    ctx.state.area_selection.mouse_down(tile, shift);
                }
            }
            Event::Click { x, y } if !ctx.state.over_ui(x, y) && ctx.state.area_selection.finish() => {}
            Event::Click { x, y } if matches!(ctx.state.placing, Some(crate::host::Placement::Move(_))) => {
                if let Some(picked) = picked_at(ctx.state, x, y) {
                    ctx.state.selected = Some(picked);
                    ctx.emit(Event::Selected(Some(picked)));
                    return;
                }
                let (lx, ly) = ctx.state.screen.room_point(x, y);
                let local = DVec2::new(lx, ly);
                if ctx.state.room.as_ref().is_some_and(|v| v.pick(local).is_some() || v.wall_spot(local).is_some()) {
                    actions::confirm_move(ctx);
                }
            }
            Event::Click { x, y } => {
                let picked = if ctx.state.placing.is_some() { None } else { picked_at(ctx.state, x, y) };
                let modifiers = ctx.state.modifiers;
                match picked {
                    Some(Target::Furni(id)) if modifiers.only_shift() => return actions::rotate(ctx, id),
                    Some(target @ (Target::Furni(_) | Target::WallItem(_))) if modifiers.only_ctrl() => {
                        return actions::pickup(ctx, target);
                    }
                    _ => {}
                }
                if picked.is_some() || ctx.state.selected.is_some() {
                    ctx.state.selected = picked;
                    ctx.emit(Event::Selected(picked));
                }
                if picked.is_some() {
                    return;
                }
                let (lx, ly) = ctx.state.screen.room_point(x, y);
                let local = DVec2::new(lx, ly);
                if let Some((tx, ty)) = ctx.state.room.as_ref().and_then(|v| v.pick(local)) {
                    ctx.emit(Event::TileClicked { x: tx, y: ty });
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if pointer_wanted(state) {
            state.ui.pointer = ui::window::Pointer::Hand;
        }
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else {
            return;
        };
        planes::PlanePainter {
            view,
            content: &boot.content,
            assets: &mut state.assets,
            painter: &mut frame.painter,
            white: state.screen.white,
            center: state.screen.center(),
        }
        .paint(&mut self.layers);
        if let (Some((x, y)), Some(cursor)) = (self.hover, state.assets.peek(CURSOR)) {
            let center = state.screen.center();
            let loc = glam::DVec3::new(x as f64, y as f64, view.floor_z(x, y));
            if let (Some(sheet), Some((sx, sy, depth))) = (cursor.sheet, view.screen(loc)) {
                self.cursor_layers.clear();
                let state = room::furni::FurniState::new(0, 0, 0);
                self.cursor.layers("tile_cursor", &cursor.library, view.geometry.scale() as u16, &state, &mut self.cursor_layers);
                frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.cursor_layers, None);
            }
        }
    }
}
