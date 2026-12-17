pub mod actions;
pub mod branding;
#[cfg(test)]
mod tests;

use ahash::AHashMap;
use assets::gamedata::{base_class, color_index};
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{
    ConfigurationItemStates, FloorObject, FurnitureAliases, MovePoint, ObjectRemove, StuffData, parse_object_data_update, parse_objects,
    parse_furniture_labels_and_regions, parse_furniture_labels_and_regions_update, parse_wired_movements,
};
use proto::wire::{Reader, WireResult};
use room::furni::{FurniState, FurniVisualization, Layer, Visualizer};
use room::motion::{Move, MovingObject};

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, Placement};
use crate::furni_labels::LabelLogic;
use crate::wired_effects::{EffectTarget, GlowScratch, LayerSet, sprite_filter};

pub struct Furni {
    pub object: FloorObject,
    pub class: Box<str>,
    pub visual: FurniVisualization,
    pub ready: bool,
    pub motion: MovingObject,
    pub label_logic: LabelLogic,
}

fn object_location(o: &FloorObject) -> DVec3 {
    DVec3::new(o.x as f64, o.y as f64, o.z)
}

pub struct WallFurni {
    pub ready: bool,
    pub class: Box<str>,
    pub type_id: i32,
    pub usage_policy: i32,
    pub owner_id: i32,
    pub owner_name: String,
    pub data: String,
}

#[derive(Default)]
pub struct FurniRegistry {
    pub floor: AHashMap<i32, Furni>,
    pub wall: AHashMap<i32, WallFurni>,
    pub invisible_hidden: bool,
    pub revision: u64,
}

#[derive(Default)]
pub struct FurniLayer {
    visualizer: Visualizer,
    layers: Vec<Layer>,
    removals: Vec<(f64, i32, bool)>,
    glow: GlowScratch,
}

impl ModuleDef<Client> for FurniLayer {
    const MANIFEST: Manifest = Manifest::new("game_furni")
        .describe("Floor furniture in rooms")
        .deps(&["game_room"])
        .packets(&[
            "FurnitureAliases",
            "ConfigurationItemStates",
            "Objects",
            "ObjectAdd",
            "ObjectUpdate",
            "ObjectRemove",
            "ObjectRemoveMultiple",
            "ObjectDataUpdate",
            "ObjectsDataUpdate",
            "WiredMovements",
            "FurnitureLabelsAndRegions",
            "FurnitureLabelsAndRegionsUpdate",
        ])
        .layer(10);
}

impl FurniLayer {
    fn add(ctx: &mut Ctx, object: FloorObject) {
        let class: Box<str> = match (&object.static_class, &ctx.state.boot) {
            (Some(c), _) => c.as_str().into(),
            (None, Some(b)) => b.gamedata.furnidata.floor(object.type_id).map_or_else(|| "".into(), |f| f.classname.clone()),
            (None, None) => "".into(),
        };
        ctx.state.furni.revision += 1;
        let floor = &mut ctx.state.furni.floor;
        let (state, values) = (object.data.state_number(), object.data.values.clone());
        if let Some(f) = floor.get_mut(&object.id).filter(|f| f.class == class) {
            f.visual.set_direction(object.direction);
            f.visual.receive(state, values);
            f.motion.set_location(object_location(&object));
            f.object = object;
            return;
        }
        let mut visual = FurniVisualization::new(FurniState::new(object.direction, 0, color_index(&class)), object.id as u64);
        visual.receive(state, values);
        let motion = MovingObject::at(object_location(&object));
        floor.insert(object.id, Furni { object, class, visual, ready: false, motion, label_logic: LabelLogic::Other });
    }

    fn remove(state: &mut crate::host::State, id: i32, capture: bool) {
        if let Some(f) = state.furni.floor.remove(&id) {
            if f.ready {
                state.wired_effects.dispose(EffectTarget::Floor(id), capture);
                state.furni_labels.dispose(id, capture);
            }
        } else if !capture {
            state.wired_effects.dispose(EffectTarget::Floor(id), false);
            state.furni_labels.dispose(id, false);
        }
        state.furni.revision += 1;
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "ConfigurationItemStates" => {
                let items = ConfigurationItemStates::parse(r)?;
                ctx.state.furni.invisible_hidden = items.invisible_furni;
            }
            "FurnitureAliases" => {
                for (name, alias) in FurnitureAliases::parse(r)?.aliases {
                    ctx.state.assets.aliases.set(&name, &alias);
                }
            }
            "Objects" => {
                for o in parse_objects(r)? {
                    Self::add(ctx, o);
                }
                log::info!("{} floor items", ctx.state.furni.floor.len());
            }
            "ObjectAdd" => Self::add(ctx, FloorObject::parse_added(r)?),
            "ObjectUpdate" => {
                let mut object = FloorObject::parse(r)?;
                if let Some(old) = ctx.state.furni.floor.get(&object.id) {
                    object.owner_name = old.object.owner_name.clone();
                }
                Self::add(ctx, object);
            }
            "ObjectRemove" => {
                let m = ObjectRemove::parse(r)?;
                if m.delay_ms > 0 {
                    self.removals.push((ctx.time() * 1000.0 + m.delay_ms as f64, m.id, m.by_invisible_furni_manager));
                } else {
                    Self::remove(ctx.state, m.id, m.by_invisible_furni_manager);
                }
            }
            "ObjectRemoveMultiple" => {
                let ids: Vec<i32> = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
                let _picker = r.int()?;
                let capture = r.bool()?;
                for id in ids {
                    Self::remove(ctx.state, id, capture);
                }
            }
            "FurnitureLabelsAndRegions" => {
                let entries = parse_furniture_labels_and_regions(r)?;
                let state = &mut *ctx.state;
                let floor = &state.furni.floor;
                let ready = |id: i32| floor.get(&id).filter(|f| f.ready).map(|f| f.label_logic);
                state.furni_labels.replace(&entries, ready, floor.iter().filter(|(_, f)| f.ready).map(|(&id, _)| id));
            }
            "FurnitureLabelsAndRegionsUpdate" => {
                let m = parse_furniture_labels_and_regions_update(r)?;
                let state = &mut *ctx.state;
                let floor = &state.furni.floor;
                state.furni_labels.update(&m.added_or_updated, &m.removed, |id| floor.get(&id).filter(|f| f.ready).map(|f| f.label_logic));
            }
            "WiredMovements" => {
                let m = parse_wired_movements(r)?;
                let now = (ctx.time() * 1000.0) as i64;
                let state = &mut *ctx.state;
                let Some(view) = state.room.as_ref() else { return Ok(()) };
                let point = |p: MovePoint| view.round_location(DVec3::new(p.x as f64, p.y as f64, p.z));
                for mv in &m.furni_moves {
                    let Some(f) = state.furni.floor.get_mut(&mv.furni_id) else { continue };
                    f.visual.set_direction((mv.rotation % 8) * 45);
                    let step = Move {
                        target: Some(point(mv.target)),
                        animation_time: Some(i64::from(mv.animation_time)),
                        overshoot: mv.overshooting_distance.map(i64::from),
                        curve: mv.curve_strength.map(f64::from),
                    };
                    f.motion.move_to(point(mv.source), step, now);
                }
            }
            "ObjectDataUpdate" => {
                let (id, data) = parse_object_data_update(r)?;
                Self::receive(ctx, id, data);
            }
            "ObjectsDataUpdate" => {
                for _ in 0..r.int()?.max(0) {
                    let id = r.int()?;
                    let data = proto::messages::StuffData::parse(r)?;
                    Self::receive(ctx, id, data);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn receive(ctx: &mut Ctx, id: i32, data: StuffData) {
        ctx.state.furni.revision += 1;
        if let Some(f) = ctx.state.furni.floor.get_mut(&id) {
            f.visual.receive(data.state_number(), data.values.clone());
            f.object.data = data;
        }
    }
}

impl Module<Client> for FurniLayer {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomEntered { .. } = event {
            ctx.state.furni_labels.clear();
            ctx.state.furni.floor.clear();
            ctx.state.furni.revision += 1;
            self.removals.clear();
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        self.removals.retain(|&(due, id, capture)| {
            if due <= now {
                Self::remove(state, id, capture);
            }
            due > now
        });
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let ctx_time_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else {
            return;
        };
        if !view.is_ready() {
            return;
        }
        let center = state.screen.center();
        let scale = view.geometry.scale() as u16;
        let ghost_tile = state.hover_tile.map(|(x, y)| DVec3::new(x as f64, y as f64, view.floor_z(x, y)));
        let moving = match state.placing {
            Some(Placement::Move(id)) => ghost_tile.map(|t| (id, t)),
            _ => None,
        };
        let now = ctx_time_ms;
        let hidden = state.furni.invisible_hidden;
        for (&id, f) in state.furni.floor.iter_mut() {
            let key = base_class(&f.class);
            if key.is_empty() {
                continue;
            }
            let image = branding::branded_image(&mut state.assets, &mut f.visual);
            let Some(content) = state.assets.furni(&f.class, &boot.gamedata) else {
                continue;
            };
            let Some(sheet) = content.loaded.sheet else { continue };
            if !f.ready {
                f.ready = true;
                f.label_logic = content.loaded.library.furni.as_ref().map_or(LabelLogic::Other, |m| LabelLogic::of(&m.logic_type));
                state.wired_effects.restore(EffectTarget::Floor(id), now as i32);
                state.furni_labels.restore(id, f.label_logic);
            }
            let wired = state.wired_effects.look(EffectTarget::Floor(id)).unwrap_or_default();
            f.visual.set_wired_look(wired);
            f.motion.update(now as i64);
            let (loc, target) = match moving {
                Some((moved, tile)) if moved == id => (tile, None),
                _ => (f.motion.position(), Some(Target::Furni(id))),
            };
            let Some((sx, sy, depth)) = view.screen(loc) else {
                continue;
            };
            f.visual.set_invisible_hidden(hidden);
            f.visual.update(content.kind, &content.loaded.library, scale as i32, now);
            let filter = sprite_filter(state.furni_filters.floor.get(&id).copied(), &f.visual.wired_look().highlight);
            let filter = if state.holder_highlights.floor.contains(&id) { Some(crate::holder_highlight::after_existing(filter)) } else { filter };
            let at = [sx as f32 + center[0], sy as f32 + center[1]];
            frame.painter.draw_layers(sheet, image, at, depth, f.visual.layers(), target, filter.as_ref());
            let set = LayerSet { layers: f.visual.body_layers(), sheet, image, at, depth };
            self.glow.draw(&mut frame.painter, &mut state.compositions, EffectTarget::Floor(id), f.visual.wired_look(), set);
        }
        if let Some(Placement::Inventory { type_id, wall: false, .. }) = state.placing
            && let Some(ghost) = crate::placement::floor_ghost(state, &boot.gamedata, type_id)
            && let Some(kind) = boot.gamedata.furnidata.floor(type_id)
        {
            let tile = DVec3::new(ghost.x as f64, ghost.y as f64, view.floor_z(ghost.x, ghost.y));
            if let Some(content) = state.assets.furni(&kind.classname, &boot.gamedata)
                && let (Some(sheet), Some((sx, sy, depth))) = (content.loaded.sheet, view.screen(tile))
            {
                let look = FurniState::new(ghost.direction, 0, color_index(&kind.classname));
                self.layers.clear();
                self.visualizer.layers(content.kind, &content.loaded.library, scale, &look, &mut self.layers);
                crate::placement::fade(&mut self.layers);
                frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers, None);
            }
        }
    }
}
