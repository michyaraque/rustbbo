pub mod actions;
#[cfg(test)]
mod tests;

use ahash::AHashMap;
use assets::gamedata::{base_class, color_index};
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{FloorObject, FurnitureAliases, ObjectRemove, parse_object_data_update, parse_objects};
use proto::wire::{Reader, WireResult};
use room::furni::{FurniState, Layer, Visualizer};

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, Placement};

pub struct Furni {
    pub object: FloorObject,
    pub class: Box<str>,
    pub state: FurniState,
    applied: bool,
}

pub struct WallFurni {
    pub class: Box<str>,
    pub type_id: i32,
    pub usage_policy: i32,
    pub owner_id: i32,
    pub owner_name: String,
}

#[derive(Default)]
pub struct FurniRegistry {
    pub floor: AHashMap<i32, Furni>,
    pub wall: AHashMap<i32, WallFurni>,
}

#[derive(Default)]
pub struct FurniLayer {
    visualizer: Visualizer,
    layers: Vec<Layer>,
    removals: Vec<(f64, i32)>,
}

impl ModuleDef<Client> for FurniLayer {
    const MANIFEST: Manifest = Manifest::new("game_furni")
        .describe("Floor furniture in rooms")
        .deps(&["game_room"])
        .packets(&["FurnitureAliases", "Objects", "ObjectAdd", "ObjectUpdate", "ObjectRemove", "ObjectRemoveMultiple", "ObjectDataUpdate", "ObjectsDataUpdate"])
        .layer(10);
}

impl FurniLayer {
    fn add(ctx: &mut Ctx, object: FloorObject) {
        let class: Box<str> = match (&object.static_class, &ctx.state.boot) {
            (Some(c), _) => c.as_str().into(),
            (None, Some(b)) => b.gamedata.furnidata.floor(object.type_id).map_or_else(|| "".into(), |f| f.classname.clone()),
            (None, None) => "".into(),
        };
        let state = FurniState::new(object.direction, object.data.state_number(), color_index(&class));
        ctx.state.furni.floor.insert(object.id, Furni { object, class, state, applied: false });
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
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
                    self.removals.push((ctx.time() * 1000.0 + m.delay_ms as f64, m.id));
                } else {
                    ctx.state.furni.floor.remove(&m.id);
                }
            }
            "ObjectRemoveMultiple" => {
                for _ in 0..r.int()?.max(0) {
                    ctx.state.furni.floor.remove(&r.int()?);
                }
            }
            "ObjectDataUpdate" => {
                let (id, data) = parse_object_data_update(r)?;
                Self::set_state(ctx, id, data.state_number());
            }
            "ObjectsDataUpdate" => {
                for _ in 0..r.int()?.max(0) {
                    let id = r.int()?;
                    let data = proto::messages::StuffData::parse(r)?;
                    Self::set_state(ctx, id, data.state_number());
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn set_state(ctx: &mut Ctx, id: i32, state: i32) {
        let state_ref = &mut *ctx.state;
        let Some(f) = state_ref.furni.floor.get_mut(&id) else {
            return;
        };
        if let Some(model) = state_ref.assets.peek(base_class(&f.class)).and_then(|l| l.library.furni.as_ref()) {
            f.state.set_state(model, state);
        } else {
            f.state.state = state;
            f.applied = false;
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
            ctx.state.furni.floor.clear();
            self.removals.clear();
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let now = ctx.time() * 1000.0;
        let floor = &mut ctx.state.furni.floor;
        self.removals.retain(|&(due, id)| {
            if due <= now {
                floor.remove(&id);
            }
            due > now
        });
        let state = &mut *ctx.state;
        let store = &state.assets;
        for f in state.furni.floor.values_mut() {
            let Some(model) = store.peek(base_class(&f.class)).and_then(|l| l.library.furni.as_ref()) else {
                continue;
            };
            if !f.applied {
                let state = f.state.state;
                f.state.set_state(model, state);
                f.applied = true;
            }
            f.state.advance(model, dt as f64 * 1000.0);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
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
        for (&id, f) in &state.furni.floor {
            let key = base_class(&f.class);
            if key.is_empty() {
                continue;
            }
            let Some(content) = state.assets.furni(&f.class, &boot.gamedata) else {
                continue;
            };
            let Some(sheet) = content.loaded.sheet else { continue };
            let (loc, target) = match moving {
                Some((moved, tile)) if moved == id => (tile, None),
                _ => (DVec3::new(f.object.x as f64, f.object.y as f64, f.object.z), Some(Target::Furni(id))),
            };
            let Some((sx, sy, depth)) = view.screen(loc) else {
                continue;
            };
            self.layers.clear();
            self.visualizer.layers(content.kind, &content.loaded.library, scale, &f.state, &mut self.layers);
            let filter = state.furni_filters.floor.get(&id).copied();
            frame.painter.filtered_layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers, target, filter);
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
