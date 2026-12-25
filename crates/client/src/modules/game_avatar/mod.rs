mod actions;
mod additions;
mod ahead;
pub mod avatar_effects;
mod blocking;
mod cadence;
pub mod bot_skills;
pub mod carry;
pub mod decorating;
mod drawing;
pub mod editor;
pub mod effects;
mod events;
mod experience;
pub mod game;
mod habbicon;
mod incoming;
mod look;
pub mod menu;
mod movements;
pub mod moving;
mod overhead;
mod pet;
mod placing;
pub mod render;
mod rotation;
mod small;
mod stage;
#[cfg(test)]
mod tests;
mod unit;
pub mod unit_effect;

use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;

pub use self::carry::CarriedItem;
pub use self::render::SpriteBounds;
use self::rotation::DragRotation;
use self::unit::tile_of;
pub use self::unit::{Unit, Units, WayAhead, own_unit};
pub use self::unit_effect::UnitEffect;
use crate::host::{Client, Ctx, Event, Frame, HudPart};
use crate::imaging::effect_library::EffectLibrary;
use crate::wired::effects::GlowScratch;

pub const POSTURE_DEFAULT: &str = "std";
const MUTED_BUBBLES: &str = "avatar.ignored.bubble.enabled";
pub const POSTURE_WALK: &str = "mv";

#[derive(Default)]
pub struct Avatars {
    composer: Composer,
    placeholder: Vec<FigureEntry>,
    rotation: Option<(i32, DragRotation)>,
    pet_key: String,
    glow: GlowScratch,
    image: Vec<::render::Quad>,
    effects: EffectLibrary,
    preview: placing::Preview,
    icon: crate::scene::painter::Painter,
    guides: overhead::Guides,
    scratch: ::render::DrawList,
}

impl ModuleDef<Client> for Avatars {
    const MANIFEST: Manifest = Manifest::new("game_avatar")
        .describe("Users, pets and bots in the room")
        .deps(&["game_room"])
        .packets(&[
            "Users",
            "UserUpdate",
            "UserRemove",
            "UserChange",
            "Expression",
            "Sleep",
            "UserTyping",
            "GamePlayerValue",
            "Chat",
            "Shout",
            "Whisper",
            "Dance",
            "AvatarEffect",
            "CarryObject",
            "UseObject",
            "PetFigureUpdate",
            "PetStatusUpdate",
            "PetLevelUpdate",
            "PetExperience",
            "WiredMovements",
            "SlideObjectBundle",
            "GuideSessionStarted",
            "GuideSessionEnded",
            "GuideSessionError",
            "FavoriteMembershipUpdate",
            "BlockUserUpdate",
        ])
        .layer(20);
}

impl Module<Client> for Avatars {
    fn unload(&mut self, ctx: &mut Ctx) {
        ctx.state.units.map.clear();
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        self.packet_received(ctx, name, r);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.event_received(ctx, event);
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now_ms = ctx.time() * 1000.0;
        if !placing::is_placing_unit(ctx.state.placing) {
            ctx.state.placing_unit = None;
        }
        moving::sync(ctx.state);
        for u in ctx.state.units.map.values_mut() {
            u.motion.update(now_ms as i64);
            u.walk_on(now_ms);
            u.effect.tick(now_ms);
            u.carry.take_if(|c| c.is_over(now_ms));
            u.habbicon.tick(now_ms);
            if let Some(pet) = &mut u.pet {
                pet.object.update(now_ms);
            }
        }
        let state = &mut *ctx.state;
        let context = overhead::Context {
            scale: state.room.as_ref().map_or(64, |v| v.geometry.scale() as i32),
            me: state.me.as_ref().map_or(-1, |m| m.id),
            muted_bubbles: !state.hidden_parts.contains(HudPart::IgnoredMark)
                && state.boot.as_ref().and_then(|b| b.gamedata.variables.raw(MUTED_BUBBLES)).is_some_and(|v| matches!(&*v, "true" | "1")),
            guides: self.guides,
        };
        let social = &state.social;
        overhead::frame(&mut state.units, &context, |id| social.is_ignored(id), now_ms);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_units(ctx, frame);
    }
}
