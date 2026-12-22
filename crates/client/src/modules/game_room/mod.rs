mod camera;
pub mod chooser;
pub mod click;
pub mod color;
pub mod doorbell;
pub mod effects;
pub mod event;
pub mod help_bubble;
pub mod openings;
mod planes;
pub mod poll;
pub mod queue;
pub mod raid_protection;
pub mod settings;
pub mod spectator;
mod stacking;
mod state;
#[cfg(test)]
mod tests;
pub mod tools;
pub mod word_filter;
pub mod word_quiz;
mod zoom;

use framework::{Manifest, Module, ModuleDef};
use glam::{DVec2, DVec3};
use proto::messages::{AreaHide, ConfigurationItemStates, FloorHeightMap, HeightMap, RoomEntryTile, RoomProperty, RoomReady, RoomVisualizationSettings};
use proto::wire::{Reader, WireResult};
use room::heightmap::FloorMap;
use room::scene::WallItemSize;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, NORMAL_ROOM_LEVEL, Placement, State, ToolbarIcon};
use crate::modules::game_avatar::{moving, own_unit};
use crate::modules::game_furni::actions;
use crate::modules::game_snowwar::SnowWarEvent;
use camera::{Camera, Following};
use click::{ClickInput, ObjectHit, Operation, RoomAction, Surface};
pub use planes::{PlaneCache, PlanePainter};
use stacking::StackingBits;
pub use state::RoomView;

const ALWAYS_CENTER: &str = "room.dragging.always_center";
const CURSOR: &str = "TileCursor";
const CURSOR_HEIGHT_STATE: i32 = 6;
const CURSOR_ENABLED_STATE: i32 = 0;
const CURSOR_HEIGHT_SHOWN: f64 = 0.8;
const CURSOR_HEIGHT_LAYER: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
struct TileCursor {
    location: DVec3,
    height: f64,
}

#[derive(Default)]
pub struct Room {
    camera: Camera,
    dragging: Dragging,
    manual: bool,
    planes: planes::PlaneCache,
    hover: Option<(i32, i32)>,
    tile_cursor: Option<TileCursor>,
    cursor: room::furni::Visualizer,
    cursor_layers: Vec<room::furni::Layer>,
    zoom: zoom::ZoomAnimation,
    openings: openings::Openings,
}

impl ModuleDef<Client> for Room {
    const MANIFEST: Manifest = Manifest::new("game_room")
        .describe("Room model, planes, camera and tile picking")
        .later(&["game_furni", "game_furni_wall_items", "game_avatar", "game_wired_effects", "game_furni_label", "game_furni_high_score", "game_room_effects", "game_avatar_decorating", "game_area_hide", "game_avatar_menu", "game_infostand", "game_walk", "game_room_color", "game_furni_stickies"])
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
            "ConfigurationItemStates",
            "CloseConnection",
            "YouArePlayingGame",
        ])
        .layer(0);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Dragging {
    #[default]
    No,
    Held,
    Moved,
}

impl Room {
    fn move_camera(&mut self, ctx: &mut Ctx, dt: f32) {
        let state = &mut *ctx.state;
        let Some(view) = state.room.as_ref().filter(|view| view.is_ready()) else { return };
        if state.cinematic.controls_camera() {
            return;
        }
        if let Some(middle) = view.fixed_camera() {
            state.screen.pan = [-middle.x.round() as f32, -middle.y.round() as f32];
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
        let following = if state.preferences.camera_follow_disabled { Following::Off } else { Following::On };
        state.screen.pan = self.camera.follow(&scene, state.screen.pan, following, f64::from(dt) * 1000.0);
    }

    fn release(&mut self, ctx: &Ctx) {
        if std::mem::take(&mut self.dragging) != Dragging::Moved {
            return;
        }
        self.camera.released(ctx.state.screen.pan, ctx.state.screen.room_factor());
        if ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(ALWAYS_CENTER)) {
            self.camera.reset();
        }
    }

    fn reset_view(&mut self, ctx: &mut Ctx) {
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

    fn animate_zoom(&mut self, ctx: &mut Ctx, dt: f32) {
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

    fn mirror(&mut self, ctx: &mut Ctx) {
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

    fn hover(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        let (lx, ly) = ctx.state.screen.room_point(x, y);
        let local = DVec2::new(lx, ly);
        let floor = ctx.state.room.as_ref().and_then(|v| v.pick_floor(local));
        self.hover = floor.map(|(tx, ty, _)| (tx, ty));
        if let Some(tile) = self.hover {
            ctx.state.area_selection.mouse_move(tile);
        }
        let surface = match object_at(ctx.state, x, y, false) {
            Some(Target::Furni(id)) if !ctx.state.area_selection.look_through() => {
                let z = ctx.state.furni.floor.get(&id).map_or(0.0, |f| f.motion.position().z);
                active_surface(ctx.state, id, local).map(|s| TileCursor { location: DVec3::new(s.x, s.y, z), height: s.z })
            }
            _ => None,
        };
        self.tile_cursor = surface.or_else(|| {
            floor.map(|(tx, ty, tz)| TileCursor { location: DVec3::new(tx as f64, ty as f64, (tz + 0.499).trunc()), height: 0.0 })
        });
        let size = placed_wall_item(ctx.state);
        ctx.state.hover_wall = size.and_then(|size| ctx.state.room.as_ref()?.wall_item_spot(local, size));
    }

    fn click(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        let (lx, ly) = ctx.state.screen.room_point(x, y);
        let local = DVec2::new(lx, ly);
        let target = object_at(ctx.state, x, y, true);
        let object = target.map(|target| {
            let surface = match target {
                Target::Furni(id) => active_surface(ctx.state, id, local).map(|s| (s.x as i32, s.y as i32)),
                _ => None,
            };
            ObjectHit { target, surface }
        });
        let view = ctx.state.room.as_ref();
        let floor = view.and_then(|v| v.pick(local));
        let wall = view.is_some_and(|v| v.wall_spot(local).is_some());
        let plan = click::plan(ClickInput {
            operation: operation(ctx.state.placing),
            modifiers: ctx.state.modifiers,
            object,
            movable_unit: matches!(target, Some(Target::Unit(index)) if ctx.state.may_modify_objects() && moving::is_movable(ctx.state, index)),
            room_hit: object.is_none() || floor.is_some() || wall,
            floor,
            area_selection: ctx.state.area_selection.look_through(),
            playing_game: view.is_some_and(|v| v.playing_game),
        });
        match plan.notify {
            Some(Target::Furni(id)) => ctx.send("ClickFurni", |w| {
                w.int(id).int(0);
            }),
            Some(Target::WallItem(id)) => ctx.send("ClickFurni", |w| {
                w.int(-id).int(0);
            }),
            Some(Target::Unit(index)) => ctx.send("ClickCharacter", |w| {
                w.int(index);
            }),
            None => {}
        }
        if let Some(tile) = plan.walk {
            walk_to(ctx, tile);
        }
        if let Some(target) = plan.select {
            ctx.state.selected = Some(target);
            ctx.emit(Event::Selected(Some(target)));
        }
        if plan.deselect && ctx.state.selected.is_some() {
            ctx.state.selected = None;
            ctx.emit(Event::Selected(None));
        }
        match plan.rotate {
            Some(target @ Target::Furni(id)) if actions::can_manipulate(ctx.state, target) => actions::rotate(ctx, id),
            Some(Target::Unit(index)) => moving::rotate(ctx, index),
            _ => {}
        }
        match plan.pickup {
            Some(Target::Unit(index)) => moving::pick_up(ctx, index),
            Some(target) => actions::pickup(ctx, target),
            None => {}
        }
        match plan.room {
            RoomAction::Walk(tile) => walk_to(ctx, tile),
            RoomAction::Place if matches!(ctx.state.placing, Some(Placement::Purchase { .. } | Placement::PurchaseSurface(_))) => {
                match crate::scene::placement::purchase_spot(ctx.state, floor, wall) {
                    Some(spot) => ctx.emit(Event::PurchasePlaced(spot)),
                    None => ctx.state.placing = None,
                }
            }
            RoomAction::Place => {
                let wall = matches!(
                    ctx.state.placing,
                    Some(Placement::Inventory { wall: true, .. } | Placement::Builder { wall: true, .. })
                );
                let ghost = |(tx, ty): (i32, i32)| crate::scene::placement::floor_ghost(ctx.state).is_some_and(|g| (g.x, g.y) == (tx, ty));
                let placeable = match ctx.state.placing {
                    _ if wall => ctx.state.hover_wall.is_some(),
                    Some(Placement::Pet(_) | Placement::Bot(_)) => floor.is_some(),
                    _ => floor.is_some_and(ghost),
                };
                if let (false, Some((tx, ty))) = (wall, floor) {
                    ctx.emit(Event::TileClicked { x: tx, y: ty });
                }
                if !placeable {
                    ctx.state.placing = None;
                    ctx.state.builders_club.insert = None;
                }
            }
            RoomAction::MoveTo if matches!(ctx.state.placing, Some(Placement::Move(_))) => actions::confirm_move(ctx),
            RoomAction::MoveTo if matches!(ctx.state.placing, Some(Placement::MoveUnit(_))) => moving::confirm_move(ctx),
            RoomAction::MoveTo | RoomAction::Nothing => {}
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        if name == "RoomReady" {
            let m = RoomReady::parse(r)?;
            if ctx.state.room.as_ref().is_some_and(|v| v.room_id == m.room_id) {
                return Ok(());
            }
            log::info!("entering room {} ({})", m.room_id, m.model);
            let mut view = RoomView::new(m.room_id, m.model);
            view.stacking = ctx.state.boot.as_ref().map_or_else(StackingBits::default, |b| StackingBits::of(&b.gamedata.variables));
            ctx.state.room = Some(view);
            self.reset_view(ctx);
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
                    "landscape" => view.landscape_type = p.value,
                    _ => {}
                }
            }
            "FloorHeightMap" => {
                let m = FloorHeightMap::parse(r)?;
                view.set_floor(FloorMap::parse(&m.map, m.small, m.fixed_walls_height));
                view.camera_init = m.camera_init.map(|(x, y, z)| DVec3::new(f64::from(x), f64::from(y), z));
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
                view.rights.granted_level = r.int()?;
            }
            "YouArePlayingGame" => view.playing_game = r.bool()?,
            "YouAreNotController" => view.rights.granted_level = 0,
            "ConfigurationItemStates" => {
                let items = ConfigurationItemStates::parse(r)?;
                (view.free_furni_movements, view.chooser_disabled) = (items.free_furni_movements, items.chooser_disabled);
            }
            _ => {}
        }
        Ok(())
    }
}

fn moves_with_a_press(state: &State) -> bool {
    let modifiers = state.modifiers;
    modifiers.only_alt() || (state.is_decorating() && !modifiers.ctrl && !modifiers.shift)
}

fn walk_to(ctx: &mut Ctx, (x, y): (i32, i32)) {
    if !ctx.state.is_decorating() {
        ctx.emit(Event::TileClicked { x, y });
    }
}

fn placed_wall_item(state: &State) -> Option<WallItemSize> {
    let class = match state.placing? {
        Placement::MoveWall(id) => &*state.furni.wall.get(&id)?.class,
        placement => {
            placement.insert().filter(|insert| insert.wall)?;
            crate::scene::placement::insert_class(state)?
        }
    };
    let library = state.assets.peek(assets::gamedata::base_class(class));
    let model = library.and_then(|loaded| loaded.library.furni.as_ref());
    Some(model.map_or_else(WallItemSize::default, |model| {
        let [width, _, height] = model.dimensions.map(f64::from);
        WallItemSize { width, height, center: f64::from(model.center_z) }
    }))
}

pub fn hit_at(state: &crate::host::State, x: f32, y: f32) -> Option<&crate::engine::pick::Hit> {
    let (px, py) = state.screen.unzoom(x, y);
    let masks = state.assets.masks.as_ref()?;
    state.hits.first(|h| masks.test(h, px, py) && state.clickable(h.target))
}

pub fn picked_at(state: &crate::host::State, x: f32, y: f32) -> Option<Target> {
    hit_at(state, x, y).map(|h| h.target)
}

pub fn operation(placing: Option<Placement>) -> Operation {
    match placing {
        Some(Placement::Move(_) | Placement::MoveWall(_) | Placement::MoveUnit(_)) => Operation::Move,
        Some(_) => Operation::Place,
        None => Operation::Idle,
    }
}

pub fn object_at(state: &State, x: f32, y: f32, click: bool) -> Option<Target> {
    let (px, py) = state.screen.unzoom(x, y);
    let masks = state.assets.masks.as_ref()?;
    let op = operation(state.placing);
    let users_through = click && state.modifiers.none() && state.options.click_through_avatars && op == Operation::Idle && !state.is_playing_game();
    let reachable = |target| match target {
        Target::Unit(index) => {
            op == Operation::Idle && !(users_through && state.units.get(index).is_some_and(|u| u.info.kind == proto::messages::UnitKind::User))
        }
        _ => true,
    };
    state.hits.first(|h| masks.test(h, px, py) && state.clickable(h.target) && reachable(h.target)).map(|h| h.target)
}

pub fn active_surface(state: &State, id: i32, local: DVec2) -> Option<DVec3> {
    let view = state.room.as_ref()?;
    let f = state.furni.floor.get(&id)?;
    let kind = state.boot.as_ref()?.gamedata.furnidata.floor(f.object.type_id)?;
    if !(kind.canstandon || kind.cansiton || kind.canlayon) {
        return None;
    }
    let model = state.assets.peek(assets::gamedata::base_class(&f.class))?.library.furni.as_ref()?;
    let location = f.motion.position();
    let (sx, sy, _) = view.screen(location)?;
    let surface = Surface {
        location,
        size: (model.dimensions[0] as i32, model.dimensions[1] as i32),
        height: f.object.size_z,
        direction: f.object.direction,
        can_sit: kind.cansiton,
    };
    click::active_surface(surface, view.geometry.scale(), (local.x - sx, local.y - sy))
}

const BUTTON_LOGICS: [&str; 2] = ["furniture_multistate", "furniture_present"];

fn pointer_wanted(state: &crate::host::State) -> bool {
    let (x, y) = state.ui.mouse;
    let (px, py) = state.screen.unzoom(x as f32, y as f32);
    let Some(masks) = state.assets.masks.as_ref() else { return false };
    match state.hits.first(|h| masks.test(h, px, py) && state.clickable(h.target)).map(|h| h.target) {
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
        if let Some(view) = ctx.state.room.as_mut() {
            view.set_highlight(ctx.state.area_selection.highlight());
        }
        self.animate_zoom(ctx, dt);
        self.move_camera(ctx, dt);
        ctx.state.screen.place_camera([0.0, 0.0]);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Drag { .. } | Event::Click { .. } if ctx.state.pointer_captured => {}
            Event::Drag { .. } if ctx.state.area_selection.phase() == crate::scene::area_selection::Phase::Selecting => {}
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
            Event::Hover { x, y } if ctx.state.over_ui(x, y) => {
                self.hover = None;
                self.tile_cursor = None;
            }
            Event::Click { x, y } if ctx.state.over_ui(x, y) => {}
            Event::Hover { x, y } => self.hover(ctx, x, y),
            Event::RoomEntered { .. } => {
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
            Event::Press { x, y } if !ctx.state.over_ui(x, y) && ctx.state.modifiers.none() && !ctx.state.pointer_captured => {
                self.dragging = Dragging::Held;
            }
            Event::Click { x, y } if !ctx.state.over_ui(x, y) && ctx.state.area_selection.finish() => {}
            Event::Click { x, y } => self.click(ctx, x, y),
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
        self.openings.update(&mut openings::Sources {
            view,
            content: &boot.content,
            assets: &mut state.assets,
            compositions: &mut state.compositions,
            white: state.screen.white,
        });
        self.openings.draw(&mut frame.painter, state.screen.center());
        planes::PlanePainter {
            view,
            openings: Some(&self.openings),
            content: &boot.content,
            assets: &mut state.assets,
            painter: &mut frame.painter,
            white: state.screen.white,
            center: state.screen.center(),
        }
        .paint(&mut self.planes);
        if let (Some(tile), Some(cursor)) = (self.tile_cursor.filter(|_| !state.screen.mouse_hidden), state.assets.peek(CURSOR)) {
            let center = state.screen.center();
            if let (Some(sheet), Some((sx, sy, depth))) = (cursor.sheet, view.screen(tile.location)) {
                self.cursor_layers.clear();
                let shown = if tile.height > CURSOR_HEIGHT_SHOWN { CURSOR_HEIGHT_STATE } else { CURSOR_ENABLED_STATE };
                let look = room::furni::FurniState::new(0, shown, 0);
                let scale = view.geometry.scale();
                self.cursor.layers("tile_cursor", &cursor.library, scale as u16, &look, &mut self.cursor_layers);
                if let Some(layer) = self.cursor_layers.get_mut(CURSOR_HEIGHT_LAYER) {
                    layer.y -= (tile.height * scale / 2.0).round() as i32;
                }
                frame.painter.set_owner(Some(crate::scene::painter::Owner::ScreenOnly));
                frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.cursor_layers, None);
                frame.painter.set_owner(None);
            }
        }
    }
}
