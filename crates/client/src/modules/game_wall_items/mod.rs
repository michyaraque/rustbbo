use ahash::AHashMap;
use assets::gamedata::{base_class, color_index};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{WallItem, parse_wall_items};
use proto::wire::{Reader, WireResult};
use room::furni::{FurniState, Layer, Visualizer};
use room::scene::WallSpot;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, Placement};

struct Item {
    spot: WallSpot,
    class: Box<str>,
    state: FurniState,
}

#[derive(Default)]
pub struct WallItems {
    items: AHashMap<i32, Item>,
    visualizer: Visualizer,
    layers: Vec<Layer>,
}

impl ModuleDef<Client> for WallItems {
    const MANIFEST: Manifest = Manifest::new("game_wall_items")
        .describe("Furniture hung on walls")
        .deps(&["game_room"])
        .packets(&["Items", "ItemAdd", "ItemUpdate", "ItemRemove", "ItemStateUpdate", "ItemDataUpdate", "ItemsStateUpdate"])
        .layer(9);
}

impl WallItems {
    fn add(&mut self, ctx: &mut Ctx, item: WallItem) {
        let Some(spot) = WallSpot::parse(&item.location) else { return };
        let class: Box<str> = ctx
            .state
            .boot
            .as_ref()
            .and_then(|b| b.gamedata.furnidata.wall(item.type_id))
            .map_or_else(|| "".into(), |f| f.classname.clone());
        let state = FurniState::new(spot.direction(), item.data.trim().parse().unwrap_or(0), color_index(&class));
        let owner_name = match (item.owner_name.is_empty(), ctx.state.furni.wall.get(&item.id)) {
            (true, Some(old)) => old.owner_name.clone(),
            _ => item.owner_name,
        };
        let furni = crate::modules::game_furni::WallFurni {
            class: class.clone(),
            type_id: item.type_id,
            usage_policy: item.usage_policy,
            owner_id: item.owner_id,
            owner_name,
        };
        ctx.state.furni.wall.insert(item.id, furni);
        self.items.insert(item.id, Item { spot, class, state });
    }

    fn set_state(&mut self, id: i32, data: &str) {
        if let Some(item) = self.items.get_mut(&id) {
            item.state.state = data.trim().parse().unwrap_or(0);
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "Items" => {
                for item in parse_wall_items(r)? {
                    self.add(ctx, item);
                }
            }
            "ItemAdd" => self.add(ctx, WallItem::parse_added(r)?),
            "ItemUpdate" => self.add(ctx, WallItem::parse(r)?),
            "ItemRemove" => {
                let id = r.str()?.trim().parse().unwrap_or(-1);
                self.items.remove(&id);
                ctx.state.furni.wall.remove(&id);
            }
            "ItemStateUpdate" => {
                let id = r.int()?;
                self.set_state(id, &r.str()?);
            }
            "ItemDataUpdate" => {
                let id = r.str()?.trim().parse().unwrap_or(-1);
                self.set_state(id, &r.str()?);
            }
            "ItemsStateUpdate" => {
                for _ in 0..r.int()?.max(0) {
                    let id = r.int()?;
                    self.set_state(id, &r.str()?);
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
            Event::RoomEntered { .. } => {
                self.items.clear();
                ctx.state.furni.wall.clear();
            }
            Event::Click { x, y } if !ctx.state.over_ui(x, y) => {
                let (Some(Placement::MoveWall(id)), Some(spot)) = (ctx.state.placing, ctx.state.hover_wall) else { return };
                ctx.state.placing = None;
                ctx.send("MoveWallItem", |w| {
                    w.int(id).str(&spot.to_location_string());
                });
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        for item in self.items.values_mut() {
            if let Some(model) = ctx.state.assets.peek(base_class(&item.class)).and_then(|l| l.library.furni.as_ref()) {
                item.state.advance(model, dt as f64 * 1000.0);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref().filter(|v| v.is_ready()), state.boot.as_ref()) else { return };
        let center = state.screen.center();
        let scale = view.geometry.scale() as u16;
        for (&id, item) in &self.items {
            let key = base_class(&item.class);
            if key.is_empty() {
                continue;
            }
            let Some(lib) = state.assets.library(key, || boot.gamedata.furni_url(&item.class)) else { continue };
            let Some(sheet) = lib.sheet else { continue };
            let (spot, target) = match (state.placing, state.hover_wall) {
                (Some(Placement::MoveWall(moved)), Some(spot)) if moved == id => (spot, None),
                _ => (item.spot, Some(Target::WallItem(id))),
            };
            let mut look = item.state.clone();
            look.direction_degrees = spot.direction();
            let Some((sx, sy, depth)) = view.wall_location(&spot).and_then(|loc| view.wall_screen(loc)) else { continue };
            self.layers.clear();
            self.visualizer.layers(key, &lib.library, scale, &look, &mut self.layers);
            let filter = state.furni_filters.wall.get(&id).copied();
            frame.painter.filtered_layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers, target, filter);
        }
        let (Some(Placement::Inventory { type_id, wall: true, .. }), Some(spot)) = (state.placing, state.hover_wall) else { return };
        let Some(kind) = boot.gamedata.furnidata.wall(type_id) else { return };
        let key = base_class(&kind.classname);
        let Some(lib) = state.assets.library(key, || boot.gamedata.furni_url(&kind.classname)) else { return };
        let Some(sheet) = lib.sheet else { return };
        let Some((sx, sy, depth)) = view.wall_location(&spot).and_then(|loc| view.wall_screen(loc)) else { return };
        let look = FurniState::new(spot.direction(), 0, color_index(&kind.classname));
        self.layers.clear();
        self.visualizer.layers(key, &lib.library, scale, &look, &mut self.layers);
        crate::placement::fade(&mut self.layers);
        frame.painter.layers(sheet, [sx as f32 + center[0], sy as f32 + center[1]], depth, &self.layers, None);
    }
}
