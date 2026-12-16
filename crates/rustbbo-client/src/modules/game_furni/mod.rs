use ahash::AHashMap;
use glam::DVec3;
use rustbbo_assets::gamedata::{base_class, color_index};
use rustbbo_core::{Manifest, Module, ModuleDef};
use rustbbo_proto::messages::{FloorObject, parse_object_data_update, parse_object_remove, parse_objects};
use rustbbo_proto::wire::{Reader, WireResult};
use rustbbo_room::furni::{FurniState, Layer, Visualizer};

use crate::host::{Client, Ctx, Event, Frame};

struct Furni {
    object: FloorObject,
    class: Box<str>,
    state: FurniState,
    applied: bool,
}

#[derive(Default)]
pub struct FurniLayer {
    items: AHashMap<i32, Furni>,
    visualizer: Visualizer,
    layers: Vec<Layer>,
}

impl ModuleDef<Client> for FurniLayer {
    const MANIFEST: Manifest = Manifest::new("game_furni")
        .describe("Floor furniture in rooms")
        .deps(&["game_room"])
        .packets(&["Objects", "ObjectAdd", "ObjectUpdate", "ObjectRemove", "ObjectRemoveMultiple", "ObjectDataUpdate", "ObjectsDataUpdate"])
        .layer(10);
}

impl FurniLayer {
    fn add(&mut self, ctx: &Ctx, object: FloorObject) {
        let class: Box<str> = match (&object.static_class, &ctx.state.boot) {
            (Some(c), _) => c.as_str().into(),
            (None, Some(b)) => b.gamedata.furnidata.floor(object.type_id).map_or_else(|| "".into(), |f| f.classname.clone()),
            (None, None) => "".into(),
        };
        let state = FurniState::new(object.direction, object.data.state_number(), color_index(&class));
        self.items.insert(object.id, Furni { object, class, state, applied: false });
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "Objects" => {
                self.items.clear();
                for o in parse_objects(r)? {
                    self.add(ctx, o);
                }
                log::info!("{} floor items", self.items.len());
            }
            "ObjectAdd" | "ObjectUpdate" => self.add(ctx, FloorObject::parse(r)?),
            "ObjectRemove" => {
                self.items.remove(&parse_object_remove(r)?);
            }
            "ObjectRemoveMultiple" => {
                for _ in 0..r.int()?.max(0) {
                    self.items.remove(&r.int()?);
                }
            }
            "ObjectDataUpdate" => {
                let (id, data) = parse_object_data_update(r)?;
                self.set_state(ctx, id, data.state_number());
            }
            "ObjectsDataUpdate" => {
                for _ in 0..r.int()?.max(0) {
                    let id = r.int()?;
                    let data = rustbbo_proto::messages::StuffData::parse(r)?;
                    self.set_state(ctx, id, data.state_number());
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn set_state(&mut self, ctx: &Ctx, id: i32, state: i32) {
        let Some(f) = self.items.get_mut(&id) else {
            return;
        };
        if let Some(model) = ctx.state.assets.peek(base_class(&f.class)).and_then(|l| l.library.furni.as_ref()) {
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

    fn event(&mut self, _ctx: &mut Ctx, event: &Event) {
        if let Event::RoomEntered { .. } = event {
            self.items.clear();
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let store = &ctx.state.assets;
        for f in self.items.values_mut() {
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
        for f in self.items.values() {
            let key = base_class(&f.class);
            if key.is_empty() {
                continue;
            }
            let Some(lib) = state.assets.library(key, || boot.gamedata.furni_url(&f.class)) else {
                continue;
            };
            let Some(sheet) = lib.sheet else { continue };
            let loc = DVec3::new(f.object.x as f64, f.object.y as f64, f.object.z);
            let Some((sx, sy, depth)) = view.screen(loc) else {
                continue;
            };
            self.layers.clear();
            self.visualizer.layers(key, &lib.library, scale, &f.state, &mut self.layers);
            frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers);
        }
    }
}
