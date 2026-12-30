use std::sync::Arc;

use ahash::AHashMap;
use assets::gamedata::{base_class, color_index};
use glam::DVec3;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ItemDataUpdate, ItemRemoveMultiple, WallItem, parse_wall_items, parse_wired_movements};
use proto::wire::{Reader, WireResult};
use render::{Caster, Shape, Surface};
use room::furni::{FurniState, FurniVisualization, Layer, Visualizer};
use room::motion::{Move, MovingObject};
use room::scene::{WallLocation, WallSpot};

use crate::engine::pick::Target;
use crate::engine::assets::{Loaded, PlacedPiece};
use crate::scene::lighting::{Footprint, before_wall, glows_of, is_lamp, is_lit, is_window};
use crate::scene::painter::UNDYED;
use crate::scene::placement::PurchaseSpot;
use crate::host::{Client, Ctx, Event, Frame, Placement, State};
use crate::imaging::furni_image::item_class;
use crate::imaging::photos::data::PhotoSource;
use crate::imaging::photos::thumbnails::Thumbnails;
use crate::modules::game_furni::PhotoIcon;
use crate::modules::game_furni::actions::{self, STICKIE_LOGIC};
use crate::modules::game_furni::pickup;
use crate::modules::game_room::openings::{Window, opening_area};
use crate::scene::arrival::Arrival;
use crate::scene::capture::PaintedPhoto;
use crate::wired::effects::{EffectTarget, GlowScratch, LayerSet, sprite_filter};

const LEFT_WALL: i32 = 90;
const EXTERNAL_IMAGE: &str = "external_image";
const SMALL_SIZE: i32 = 32;
const PLACED_ITEM: i32 = 0;
const WINDOW_LOGIC: &str = "furniture_window";

fn plane_mask(loaded: &Loaded) -> Option<Arc<str>> {
    let model = loaded.library.furni.as_ref().filter(|model| &*model.logic_type == WINDOW_LOGIC)?;
    model.plane_mask.as_deref().map(Arc::from)
}

struct Item {
    spot: WallLocation,
    class: Box<str>,
    visual: FurniVisualization,
    motion: Option<MovingObject>,
    mask: Option<Arc<str>>,
    is_lamp: bool,
    is_window: bool,
}

#[derive(Default)]
pub struct WallItems {
    items: AHashMap<i32, Item>,
    visualizer: Visualizer,
    layers: Vec<Layer>,
    pieces: Vec<PlacedPiece>,
    glow: GlowScratch,
    last_frame: i64,
    images: crate::imaging::furni_image::FurniImages,
    mover: Vec<render::Quad>,
    photos: Thumbnails,
    photo_source: Option<PhotoSource>,
    photos_revision: Option<u64>,
    windows: Vec<Window>,
}

impl ModuleDef<Client> for WallItems {
    const MANIFEST: Manifest = Manifest::new("game_furni_wall_items")
        .describe("Furniture hung on walls")
        .deps(&["game_room"])
        .packets(&["Items", "ItemAdd", "ItemUpdate", "ItemRemove", "ItemRemoveMultiple", "ItemStateUpdate", "ItemDataUpdate", "ItemsStateUpdate", "WiredMovements"])
        .layer(9);
}

impl WallItems {
    fn add(&mut self, ctx: &mut Ctx, item: WallItem) {
        let Some(spot) = WallLocation::parse(&item.location) else { return };
        let class: Box<str> = ctx
            .state
            .boot
            .as_ref()
            .and_then(|b| item_class(&b.gamedata.furnidata, true, item.type_id, item.data.trim()))
            .unwrap_or_default()
            .into();
        let owner_name = match (item.owner_name.is_empty(), ctx.state.furni.wall.get(&item.id)) {
            (true, Some(old)) => old.owner_name.clone(),
            _ => item.owner_name,
        };
        let ready = ctx.state.furni.wall.get(&item.id).is_some_and(|old| old.ready && old.class == class);
        let item_data = ctx.state.furni.wall.get(&item.id).map(|old| old.item_data.clone()).unwrap_or_default();
        let anchor = ctx.state.furni.wall.get(&item.id).and_then(|old| old.anchor);
        let furni = crate::modules::game_furni::WallFurni {
            ready,
            class: class.clone(),
            type_id: item.type_id,
            usage_policy: item.usage_policy,
            owner_id: item.owner_id,
            owner_name,
            data: item.data.clone(),
            item_data,
            anchor,
            front: None,
            location: spot,
            arrival: Arrival::default(),
        };
        ctx.state.furni.hang(item.id, furni);
        ctx.state.furni.revision += 1;
        if let Some(old) = self.items.get_mut(&item.id).filter(|old| old.class == class) {
            old.spot = spot;
            old.motion = None;
            old.visual.set_direction(spot.direction());
            old.visual.receive_item(&item.data);
            return;
        }
        let mut visual = FurniVisualization::new(FurniState::new(spot.direction(), 0, color_index(&class)), item.id as u64);
        visual.receive_item(&item.data);
        self.items.insert(item.id, Item { spot, class, visual, motion: None, mask: None, is_lamp: false, is_window: false });
    }

    fn identify(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref() else { return };
        for (id, item) in self.items.iter_mut().filter(|(_, item)| item.class.is_empty()) {
            let Some(furni) = state.furni.wall.get_mut(id) else { continue };
            let Some(class) = item_class(&boot.gamedata.furnidata, true, furni.type_id, furni.data.trim()) else { continue };
            item.class = class.into();
            item.visual = FurniVisualization::new(FurniState::new(item.spot.direction(), 0, color_index(&item.class)), *id as u64);
            item.visual.receive_item(&furni.data);
            furni.class.clone_from(&item.class);
            furni.ready = false;
        }
        state.furni.revision += 1;
    }

    fn set_state(&mut self, ctx: &mut Ctx, id: i32, data: &str) {
        if let Some(furni) = ctx.state.furni.wall.get_mut(&id) {
            data.clone_into(&mut furni.data);
            ctx.state.furni.revision += 1;
        }
        if let Some(item) = self.items.get_mut(&id) {
            item.visual.receive_item(data);
        }
    }

    fn remove(&mut self, ctx: &mut Ctx, id: i32, picker_id: i32, capture: bool) {
        pickup::wall_item(ctx, &mut self.images, id, picker_id);
        self.items.remove(&id);
        let ready = ctx.state.furni.wall.remove(&id).is_some_and(|w| w.ready);
        if ready || !capture {
            ctx.state.wired_effects.dispose(EffectTarget::Wall(id), capture);
        }
        ctx.state.furni.revision += 1;
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "Items" => {
                for item in parse_wall_items(r)? {
                    self.add(ctx, item);
                }
            }
            "ItemAdd" => self.add(ctx, WallItem::parse_added(r)?),
            "ItemUpdate" => {
                let item = WallItem::parse(r)?;
                if self.items.contains_key(&item.id) {
                    self.add(ctx, item);
                }
            }
            "ItemRemove" => {
                let id = r.str()?.trim().parse().unwrap_or(-1);
                let picker_id = r.int()?;
                let capture = r.bool()?;
                self.remove(ctx, id, picker_id, capture);
            }
            "ItemRemoveMultiple" => {
                let removed = ItemRemoveMultiple::parse(r)?;
                for id in removed.ids {
                    self.remove(ctx, id, removed.picker_id, removed.by_invisible_furni_manager);
                }
            }
            "WiredMovements" => {
                let m = parse_wired_movements(r)?;
                let now = (ctx.time() * 1000.0) as i64;
                let Some(view) = ctx.state.room.as_ref() else { return Ok(()) };
                for mv in &m.wall_item_moves {
                    let Some(item) = self.items.get_mut(&mv.item_id) else { continue };
                    let spot = |(wall_x, wall_y): (i32, i32), (local_x, local_y): (i32, i32)| {
                        WallLocation::Spot(WallSpot { wall_x, wall_y, local_x, local_y, right: mv.direction_right })
                    };
                    let arrival = spot(mv.new_wall, mv.new_offset);
                    if let Some(furni) = ctx.state.furni.wall.get_mut(&mv.item_id) {
                        furni.location = arrival;
                    }
                    let (Some(from), Some(to)) = (view.wall_location(&spot(mv.old_wall, mv.old_offset)), view.wall_location(&arrival))
                    else {
                        continue;
                    };
                    let (from, to) = (view.round_location(from), view.round_location(to));
                    let step = Move { target: Some(to), animation_time: Some(i64::from(mv.animation_time)), overshoot: None, curve: None };
                    let motion = item.motion.get_or_insert_with(|| MovingObject::at(from).updated_at(self.last_frame));
                    motion.move_to(from, step, now);
                }
            }
            "ItemStateUpdate" => {
                let id = r.int()?;
                self.set_state(ctx, id, &r.str()?);
            }
            "ItemDataUpdate" => {
                let update = ItemDataUpdate::parse(r)?;
                let Some(furni) = ctx.state.furni.wall.get_mut(&update.id) else { return Ok(()) };
                furni.item_data = update.item_data;
                let logic = ctx.state.assets.peek(base_class(&furni.class)).and_then(|l| l.library.furni.as_ref()).map(|m| &*m.logic_type);
                if logic == Some(STICKIE_LOGIC) {
                    ctx.emit(Event::StickieDataReceived { id: update.id });
                }
            }
            "ItemsStateUpdate" => {
                for _ in 0..r.int()?.max(0) {
                    let id = r.int()?;
                    self.set_state(ctx, id, &r.str()?);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl Module<Client> for WallItems {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurnidataUpdated => self.identify(ctx.state),
            Event::RoomEntered { .. } => {
                self.items.clear();
                ctx.state.furni.wall.clear();
            }
            Event::Click { x, y } if !ctx.state.over_ui(x, y) => {
                let Some(Placement::MoveWall(id)) = ctx.state.placing else { return };
                if ctx.state.pointer_captured || !ctx.state.may_modify_objects() {
                    return;
                }
                ctx.state.placing = None;
                let Some(item) = self.items.get_mut(&id) else { return };
                let current = || ctx.state.room.as_ref()?.spot_of(&item.spot);
                let Some(spot) = ctx.state.hover_wall.or_else(current) else { return };
                item.spot = WallLocation::Spot(spot);
                item.motion = None;
                item.visual.set_direction(spot.direction());
                actions::move_on_wall(ctx, id, spot);
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time() * 1000.0;
        self.last_frame = now as i64;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref().filter(|v| v.is_ready()), state.boot.as_ref()) else { return };
        let center = state.screen.center();
        let scale = view.geometry.scale() as u16;
        let hidden = state.furni.invisible_hidden;
        let source = self.photo_source.get_or_insert_with(|| PhotoSource::configured(&boot.gamedata.variables));
        let items = &self.items;
        self.photos.update(&state.assets.http, source, now, |id| items.get(&id).map(|item| item.class.clone()));
        if self.photos_revision.replace(state.furni.revision) != Some(state.furni.revision) {
            self.photos.retain(&mut state.assets, |id| items.contains_key(&id));
        }
        let mut photo_icon = None;
        self.windows.clear();
        for (&id, item) in self.items.iter_mut() {
            let key = base_class(&item.class);
            if key.is_empty() {
                continue;
            }
            self.pieces.clear();
            let photo = item.class.contains(EXTERNAL_IMAGE).then(|| state.furni.wall.get(&id).map(|w| &*w.data)).flatten();
            let image = match photo {
                Some(data) => {
                    let slot = item.visual.thumbnail_slot();
                    let shown = self.photos.show(id, (&item.class, data), slot, source, &mut state.assets);
                    item.visual.set_thumbnail(shown.size);
                    shown.tex
                }
                None => crate::modules::game_furni::branding::branded_image(&mut state.assets, &mut item.visual, &mut self.pieces),
            };
            let facing = if item.spot.direction() == LEFT_WALL { DVec3::X } else { DVec3::Y };
            let mask = item.mask.as_deref().filter(|_| frame.painter.room_lights.is_on());
            let hole = mask.and_then(|mask| opening_area(&boot.content, &mut state.assets, &view.geometry, mask, facing));
            let Some(content) = state.assets.furni(&item.class, &boot.gamedata) else { continue };
            let Some(sheet) = content.loaded.sheet else { continue };
            if let Some(furni) = state.furni.wall.get_mut(&id).filter(|w| !w.ready) {
                furni.ready = true;
                item.mask = plane_mask(content.loaded);
                item.is_window = item.mask.is_some() || {
                    let category = boot.gamedata.furnidata.wall(furni.type_id).map_or("", |kind| &*kind.category);
                    is_window(category, &item.class)
                };
                item.is_lamp = boot.gamedata.furnidata.wall(furni.type_id).is_some_and(is_lamp);
                state.wired_effects.restore(EffectTarget::Wall(id), now as i32);
            }
            if state.dressing.hides(Target::WallItem(id)) {
                continue;
            }
            item.visual.set_wired_look(state.dressing.look(Target::WallItem(id), state.wired_effects.look(EffectTarget::Wall(id))));
            item.visual.pretend_state(state.dressing.of(Target::WallItem(id)).and_then(|dress| dress.state));
            let (spot, target, faded) = match (state.placing, state.hover_wall) {
                (Some(Placement::MoveWall(moved)), hover) if moved == id => match hover {
                    Some(spot) => (WallLocation::Spot(spot), None, true),
                    None => {
                        let mouse = [state.ui.mouse.0 as f32, state.ui.mouse.1 as f32];
                        self.mover.clear();
                        self.images.icon(&mut state.assets, &boot.gamedata, &item.class, color_index(&item.class), mouse, &mut self.mover);
                        let start = frame.overlay.quads.len();
                        frame.overlay.quads.extend_from_slice(&self.mover);
                        state.ui.float(start..frame.overlay.quads.len());
                        continue;
                    }
                },
                _ => (item.spot, Some(Target::WallItem(id)), false),
            };
            item.visual.set_direction(spot.direction());
            item.visual.set_invisible_hidden(hidden);
            let location = match (item.motion.as_mut(), target) {
                (Some(m), Some(_)) => {
                    m.update(now as i64);
                    Some(m.position())
                }
                _ => view.wall_location(&spot),
            };
            if let (Some(mask), Some(location)) = (&item.mask, location) {
                self.windows.push(Window { item: id, mask: mask.clone(), location });
            }
            let Some((sx, sy, depth)) = location.and_then(|loc| view.wall_screen(loc)) else { continue };
            let depth = state.furni.wall.get(&id).map_or(depth, |furni| furni.arrival.behind_earlier(depth));
            item.visual.update(content.kind, &content.loaded.library, scale as i32, now);
            if let Some(furni) = state.furni.wall.get_mut(&id) {
                let layers = item.visual.layers();
                let left = layers.iter().map(|l| l.x).min().unwrap_or(0);
                let right = layers.iter().map(|l| l.x + l.frame.w as i32).max().unwrap_or(0);
                let top = layers.iter().map(|l| l.y).min().unwrap_or(0);
                let bottom = layers.iter().map(|l| l.y + l.frame.h as i32).max().unwrap_or(0);
                furni.front = location.map(|location| before_wall(location, spot.direction()));
                furni.anchor = Some(crate::modules::game_furni::WallAnchor { x: sx, y: sy, left, right, top, bottom });
            }
            let filter = sprite_filter(state.furni_filters.wall.get(&id).copied(), &item.visual.wired_look().highlight);
            let filter = if state.holder_highlights.wall.contains(&id) { Some(crate::scene::holder_highlight::after_existing(filter)) } else { filter };
            let filter = state.chooser.over_object(Target::WallItem(id), filter);
            frame.painter.set_dye(state.dressing.dye(Target::WallItem(id)));
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            frame.painter.set_light(state.cinematic.light(Target::WallItem(id), [sx, sy]));
            if let Some(location) = location.filter(|_| frame.painter.room_lights.is_on()) {
                let footprint = Footprint::hanging(location, spot.direction(), scale);
                let state = item.visual.look().state;
                let is_lamp = item.is_lamp && content.loaded.library.furni.as_ref().is_some_and(|model| is_lit(model, state));
                let mut shines = false;
                for source in glows_of(item.visual.layers(), &content.loaded.library.emissions, is_lamp, footprint, Target::WallItem(id)) {
                    frame.painter.room_lights.add(source);
                    shines = true;
                }
                let mut pane = 0;
                let floor = |x, y| view.floor_z(x, y);
                let cut = hole.and_then(|area| footprint.opened(area, floor)).map(|cut| (cut, Some(Shape::Frame)));
                let drawn = || {
                    let window = item.is_window.then(|| footprint.window(item.visual.layers(), floor)).flatten()?;
                    let has_glass = Footprint::has_glass(item.visual.layers(), &content.loaded.library.emissions);
                    Some((window, has_glass.then_some(Shape::Pane)))
                };
                if let Some(((middle, opening), shape)) = cut.or_else(drawn) {
                    if let Some(shape) = shape {
                        let at = middle.to_array().map(|value| value as f32);
                        pane = frame.painter.room_lights.cast(Target::WallItem(id), Caster { at, half_width: 0.0, shape });
                    }
                    frame.painter.room_lights.open_window(middle, opening, pane);
                }
                let surface = footprint.surface(&[]);
                frame.painter.stand(if shines { surface.shining() } else { surface });
                frame.painter.cast(pane);
            }
            if faded || state.area_selection.look_through() {
                self.layers.clear();
                self.layers.extend_from_slice(item.visual.layers());
                if faded {
                    crate::scene::placement::fade(&mut self.layers);
                } else {
                    crate::scene::placement::look_through(&mut self.layers);
                }
                frame.painter.draw_layers(sheet, image, at, depth, &self.layers, target, filter.as_ref());
                frame.painter.draw_pieces(&self.pieces, at, depth, &self.layers, target, filter.as_ref());
                frame.painter.stand(Surface::UNLIT);
                continue;
            }
            if state.selected == Some(Target::WallItem(id)) && item.class.contains(EXTERNAL_IMAGE) {
                let slot = state.assets.peek(key).and_then(|l| room::furni::thumbnail_slot(key, &l.library, SMALL_SIZE, item.visual.look().direction_degrees));
                let tex = slot.and_then(|slot| self.photos.small(id, slot, &mut state.assets));
                photo_icon = tex.map(|tex| PhotoIcon { item: id, tex });
            }
            if let (Some(painted), Some(url)) = (state.capture.recording(), self.photos.url(id)) {
                painted.photos.push(PaintedPhoto {
                    url: url.to_string(),
                    at,
                    depth,
                    direction: item.visual.thumbnail_slot().map_or(0, |slot| slot.direction),
                    average: self.photos.average(id),
                    layers: item.visual.layers().to_vec(),
                });
            }
            frame.painter.draw_layers(sheet, image, at, depth, item.visual.layers(), target, filter.as_ref());
            frame.painter.draw_pieces(&self.pieces, at, depth, item.visual.layers(), target, filter.as_ref());
            frame.painter.stand(Surface::UNLIT);
            let set = LayerSet { layers: item.visual.body_layers(), sheet, image, at, depth };
            self.glow.draw(&mut frame.painter, &mut state.compositions, EffectTarget::Wall(id), item.visual.wired_look(), set);
        }
        frame.painter.set_light(0);
        frame.painter.set_dye(UNDYED);
        state.furni.photo_icon = photo_icon;
        self.draw_placing(state, frame);
        self.windows.sort_unstable_by_key(|window| window.item);
        if let Some(view) = state.room.as_mut() {
            view.set_windows(&self.windows);
        }
    }
}

impl WallItems {
    fn draw_placing(&mut self, state: &mut State, frame: &mut Frame) {
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let (center, scale) = (state.screen.center(), view.geometry.scale() as u16);
        let placed = state.purchase_ghost.as_ref().and_then(|ghost| match ghost.spot {
            PurchaseSpot::Wall(spot) => Some((ghost.class.as_str(), spot)),
            PurchaseSpot::Floor { .. } | PurchaseSpot::Surface => None,
        });
        let carried = || {
            let insert = state.placing.and_then(Placement::insert).filter(|insert| insert.wall)?;
            let class = match state.placing {
                Some(Placement::Purchase { .. } | Placement::Inventory { .. }) => state.placing_class.as_str(),
                _ => &*boot.gamedata.furnidata.wall(insert.type_id)?.classname,
            };
            Some((class, state.hover_wall?))
        };
        let Some((class, spot)) = placed.or_else(carried) else { return };
        let Some(content) = state.assets.furni(class, &boot.gamedata) else { return };
        let Some(sheet) = content.loaded.sheet else { return };
        let Some(location) = view.wall_location(&WallLocation::Spot(spot)) else { return };
        if let Some(mask) = plane_mask(content.loaded) {
            self.windows.push(Window { item: PLACED_ITEM, mask, location });
        }
        let Some((sx, sy, depth)) = view.wall_screen(location) else { return };
        let look = FurniState::new(spot.direction(), 0, color_index(class));
        self.layers.clear();
        self.visualizer.layers(content.kind, &content.loaded.library, scale, &look, &mut self.layers);
        crate::scene::placement::fade(&mut self.layers);
        frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers, None);
    }
}
