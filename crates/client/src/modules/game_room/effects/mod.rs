mod disco;
mod turning;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RoomUnit, SpecialRoomEffect, UnitKind, parse_units};
use proto::wire::Reader;

use self::disco::Disco;
use self::turning::{Timed, Turning};
use crate::host::{Client, Ctx, Event};
use crate::scene::room_tint::DimmerEvent;

const STEP_SECONDS: f32 = 1.0 / 60.0;
const MOST_STEPS: u32 = 6;
const SHAKING_BOT: &str = "Macklebee";
const NO_OWNER: i32 = -1;

#[derive(Default)]
pub struct RoomEffects {
    rotation: Timed,
    shaking: Timed,
    turning: Turning,
    disco: Option<Disco>,
    elapsed: f32,
}

impl ModuleDef<Client> for RoomEffects {
    const MANIFEST: Manifest = Manifest::new("game_room_effects")
        .describe("Special room effects: rotation, shaking and disco lights")
        .deps(&["game_room"])
        .packets(&["SpecialRoomEffect", "Users"]);
}

fn shakes_the_room(unit: &RoomUnit) -> bool {
    unit.kind == UnitKind::RentableBot && unit.name == SHAKING_BOT && unit.rentable.as_ref().is_some_and(|bot| bot.owner_id == NO_OWNER)
}

impl RoomEffects {
    fn start(&mut self, effect: SpecialRoomEffect, now_ms: f64) {
        match effect {
            SpecialRoomEffect::Rotate => self.rotation.start(now_ms),
            SpecialRoomEffect::Shake => self.shaking.start(now_ms),
            SpecialRoomEffect::Disco => self.disco = Some(Disco::new(now_ms)),
            // The reference sends this one to a dispatcher nobody listens to, so only the chat commands mirror the room.
            SpecialRoomEffect::Flip => {}
        }
    }

    fn turn(&mut self, ctx: &mut Ctx, now_ms: f64, dt: f32) {
        let (shake, rotate) = (self.shaking.is_on(now_ms), self.rotation.is_on(now_ms));
        if !shake && !rotate && self.turning.is_idle() {
            self.elapsed = 0.0;
            return;
        }
        let Some(view) = ctx.state.room.as_mut().filter(|view| view.is_ready()) else { return };
        self.elapsed += dt;
        let steps = ((self.elapsed / STEP_SECONDS) as u32).min(MOST_STEPS);
        if steps == 0 {
            return;
        }
        self.elapsed = (self.elapsed - steps as f32 * STEP_SECONDS).min(STEP_SECONDS);
        let mut angles = self.turning.step(shake, rotate);
        for _ in 1..steps {
            angles = self.turning.step(shake, rotate);
        }
        view.turn(angles.direction, angles.depth);
    }
}

impl Module<Client> for RoomEffects {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now_ms = ctx.time() * 1000.0;
        if name == "Users" {
            if parse_units(r).is_ok_and(|units| units.iter().any(shakes_the_room)) {
                self.start(SpecialRoomEffect::Shake, now_ms);
            }
            return;
        }
        match SpecialRoomEffect::parse(r) {
            Ok(Some(effect)) => self.start(effect, now_ms),
            Ok(None) => {}
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomEntered { .. } => self.turning = Turning::default(),
            Event::ShakeRoom => self.start(SpecialRoomEffect::Shake, ctx.time() * 1000.0),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let now_ms = ctx.time() * 1000.0;
        self.turn(ctx, now_ms, dt);
        let Some(disco) = self.disco.as_mut() else { return };
        if let Some(tint) = disco.tick(now_ms) {
            ctx.emit(Event::Dimmer(DimmerEvent::Preview(tint)));
        }
        self.disco = self.disco.filter(|disco| !disco.is_over());
    }
}
