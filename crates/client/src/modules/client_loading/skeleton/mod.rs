use framework::{Manifest, Module, ModuleDef};
use ui::placeholder::Pulse;

use crate::host::{Client, Ctx};

const ENABLED: &str = "client.loading_skeleton.enabled";
const PERIOD: f64 = 1.44;
const DELAY: f64 = 0.15;
const FADE: f64 = 0.2;
const REVEAL: f64 = 0.25;
const COLOR: u32 = 0x808080;
const LEVELS: [u8; 5] = [16, 26, 36, 46, 56];
const PRUNE_EVERY: f64 = 1.0;

#[derive(Default)]
pub struct LoadingSkeleton {
    pruned: f64,
}

impl ModuleDef<Client> for LoadingSkeleton {
    const MANIFEST: Manifest =
        Manifest::new("client_loading_skeleton").describe("Pulsing placeholders where window images are still loading").autoload(2);
}

pub fn pulse_at(time: f64) -> Pulse {
    let phase = (time / PERIOD).fract();
    let level = ((phase * 2.0 - 1.0).abs() * (LEVELS.len() - 1) as f64).round() as usize;
    Pulse { color: COLOR, alpha: LEVELS[level.min(LEVELS.len() - 1)] }
}

fn enabled(ctx: &Ctx) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(ENABLED)).is_none_or(|v| v != "false")
}

impl Module<Client> for LoadingSkeleton {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let on = enabled(ctx);
        let ui = &mut ctx.state.ui;
        ui.placeholder.delay = DELAY;
        ui.placeholder.fade = FADE;
        ui.placeholder.reveal = REVEAL;
        ui.placeholder.pulse = on.then(|| pulse_at(ui.time));
        if ui.time - self.pruned >= PRUNE_EVERY {
            self.pruned = ui.time;
            ui.placeholder.prune(ui.time);
        }
    }

    fn unload(&mut self, ctx: &mut Ctx) {
        ctx.state.ui.placeholder.pulse = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_steps_through_the_levels_and_back() {
        let alphas: Vec<u8> = (0..8).map(|i| pulse_at(i as f64 * PERIOD / 8.0).alpha).collect();
        assert_eq!(alphas, [56, 46, 36, 26, 16, 26, 36, 46]);
        assert_eq!(pulse_at(PERIOD).alpha, pulse_at(0.0).alpha);
        assert_eq!(pulse_at(0.3).color, COLOR);
    }
}
