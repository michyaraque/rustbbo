use framework::{Manifest, Module, ModuleDef};
use proto::messages::{parse_wired_highlight, parse_wired_transparency, parse_wired_visualization_state};
use proto::wire::{Reader, WireResult};

use crate::host::{Client, Ctx, Event, State};
use crate::wired::effects::{Change, EffectTarget};

#[derive(Default)]
pub struct WiredEffectsModule;

impl ModuleDef<Client> for WiredEffectsModule {
    const MANIFEST: Manifest = Manifest::new("game_wired_effects")
        .describe("Wired transparency and highlight effects on furni and users")
        .deps(&["game_furni", "game_furni_wall_items", "game_avatar"])
        .packets(&[
            "WiredFurniTransparency",
            "WiredFurniHighlight",
            "WiredFurniVisualizationState",
            "WiredUserTransparency",
            "WiredUserHighlight",
            "WiredUserVisualizationState",
        ]);
}

fn ready(state: &State, target: EffectTarget) -> bool {
    match target {
        EffectTarget::Floor(id) => state.furni.floor.get(&id).is_some_and(|f| f.ready),
        EffectTarget::Wall(id) => state.furni.wall.get(&id).is_some_and(|w| w.ready),
        EffectTarget::Unit(index) => state.units.map.contains_key(&index),
        EffectTarget::Ghost(_) => false,
    }
}

fn apply(state: &mut State, target: EffectTarget, change: Change, initialize: bool, now: i32) {
    let ready = ready(state, target);
    state.wired_effects.apply(target, change, initialize, ready, now);
}

fn handle(ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
    let now = (ctx.time() * 1000.0) as i32;
    let user = name.starts_with("WiredUser");
    let target = |id: i32| if user { EffectTarget::Unit(id) } else { EffectTarget::furni(id) };
    let state = &mut *ctx.state;
    match name {
        "WiredFurniTransparency" | "WiredUserTransparency" => {
            let m = parse_wired_transparency(r)?;
            for id in m.targets {
                apply(state, target(id), Change::Transparency(m.transparency), false, now);
            }
        }
        "WiredFurniHighlight" | "WiredUserHighlight" => {
            let m = parse_wired_highlight(r)?;
            for id in m.targets {
                apply(state, target(id), Change::Highlight(m.highlight), false, now);
            }
        }
        "WiredFurniVisualizationState" | "WiredUserVisualizationState" => {
            let m = parse_wired_visualization_state(r)?;
            for (id, t) in m.transparencies {
                apply(state, target(id), Change::Transparency(t), true, now);
            }
            for (id, h) in m.highlights {
                apply(state, target(id), Change::Highlight(h), true, now);
            }
        }
        _ => {}
    }
    Ok(())
}

impl Module<Client> for WiredEffectsModule {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomEntered { .. } = event {
            ctx.state.wired_effects.clear();
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = (ctx.time() * 1000.0) as i32;
        ctx.state.wired_effects.tick(now);
    }
}
