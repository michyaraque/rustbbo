use framework::{Manifest, Module, ModuleDef};
use render::Quad;

use crate::host::{Client, Ctx, Event, Flight, Frame, ToolbarIcon};
use ui::animation::motion::{drop_bounce, flight_ms, jump};

const JUMP_HEIGHT: f32 = 100.0;
const JUMP_OVERSHOOT_X: f32 = 20.0;
const BOUNCE_MS: f32 = 400.0;
const BOUNCE_HEIGHT: f32 = 12.0;
const BOUNCE_DELAY_MS: f32 = 8.0;
const FLIGHT_MS: f32 = 500.0;

struct Flying {
    image: Vec<Quad>,
    from: (f32, f32),
    delta: (f32, f32),
    duration: f32,
    elapsed: f32,
}

struct Bounce {
    icon: ToolbarIcon,
    delay: f32,
    elapsed: f32,
}

#[derive(Default)]
pub struct Motions {
    flights: Vec<Flying>,
    bounces: Vec<Bounce>,
}

impl ModuleDef<Client> for Motions {
    const MANIFEST: Manifest =
        Manifest::new("client_motion").describe("Window motions such as items flying to the toolbar").autoload(16).layer(240);
}

impl Motions {
    fn launch(&mut self, ctx: &Ctx, flight: &Flight) {
        let Some(target) = ctx.state.hud.icons[flight.icon.index()] else { return };
        let from = (flight.from.0 as f32, flight.from.1 as f32);
        let delta = (target.x as f32 - from.0 + JUMP_OVERSHOOT_X, target.y as f32 - from.1);
        let duration = flight_ms(from.0 - target.x as f32, from.1 - target.y as f32, FLIGHT_MS);
        if !self.bounces.iter().any(|b| b.icon == flight.icon) {
            self.bounces.push(Bounce { icon: flight.icon, delay: duration + BOUNCE_DELAY_MS, elapsed: 0.0 });
        }
        self.flights.push(Flying { image: flight.image.clone(), from, delta, duration, elapsed: 0.0 });
    }
}

impl Module<Client> for Motions {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::FlyToIcon(flight) = event {
            self.launch(ctx, flight);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let ms = dt * 1000.0;
        for f in &mut self.flights {
            f.elapsed += ms;
        }
        self.flights.retain(|f| f.elapsed < f.duration);
        for b in &mut self.bounces {
            b.elapsed += ms;
        }
        self.bounces.retain(|b| b.elapsed < b.delay + BOUNCE_MS);
        ctx.state.hud.bounce = self.bounces.iter().find(|b| b.elapsed >= b.delay).map(|b| {
            let t = ((b.elapsed - b.delay) / BOUNCE_MS).clamp(0.0, 1.0);
            (b.icon, drop_bounce(BOUNCE_HEIGHT, t).round() as i32)
        });
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let start = frame.overlay.quads.len();
        for f in &self.flights {
            let t = if f.duration > 0.0 { (f.elapsed / f.duration).min(1.0) } else { 1.0 };
            let (dx, dy) = jump(f.delta, JUMP_HEIGHT, 1.0, t);
            let (x, y) = ((f.from.0 + dx).round(), (f.from.1 + dy).round());
            frame.overlay.quads.extend(f.image.iter().map(|q| q.translated(x, y)));
        }
        ctx.state.ui.float(start..frame.overlay.quads.len());
    }
}
