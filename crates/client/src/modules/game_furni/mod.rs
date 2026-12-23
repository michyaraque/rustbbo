pub mod actions;
pub mod background_color;
mod billboard;
pub mod branding;
mod chest_icons;
mod clicks;
pub mod clothing_change;
mod composed;
pub mod context_menu;
pub mod crafting;
pub mod credit;
mod dialog;
pub mod dimmer;
mod drawing;
pub mod ecotron_box;
pub mod effect_box;
pub mod external_image;
mod field;
mod following;
pub mod friend_furni;
pub mod furni_labels;
mod halved;
mod hex_color;
pub mod high_score;
mod incoming;
pub mod label;
pub mod links;
pub mod mannequin;
pub mod moving;
pub mod mystery_box;
pub mod mystery_trophy;
pub mod pet_package;
mod pickup;
mod picture;
pub mod placeholder;
pub mod present;
pub mod recolor;
mod registry;
pub mod rent_confirmation;
pub mod rentable_space;
pub mod requirements;
mod slider;
pub mod stack_height;
mod step_on;
pub mod stickies;
pub mod teleport_relink;
#[cfg(test)]
mod tests;
pub mod trophy;
pub mod video;
pub mod wall_items;
pub mod widget;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::ObjectRemove;
use proto::wire::Reader;
use room::furni::{Layer, Visualizer};
use room::planes::FloorHole;

use crate::host::{Client, ConfirmAction, Ctx, Event, Frame};
use crate::imaging::furni_image::FurniImages;
use crate::imaging::mannequin_image::MannequinImages;
use crate::wired::effects::GlowScratch;
pub use registry::{ConfirmedMove, Furni, FurniRegistry, PhotoIcon, WallAnchor, WallFurni};

const SHOW_HIGH_SCORE_IN_STATE: i32 = 1;

const DIALOGS: &[&str] = &[
    "game_furni_present",
    "game_furni_ecotron_box",
    "game_furni_pet_package",
    "game_furni_credit",
    "game_furni_mystery_box",
    "game_furni_dimmer",
    "game_furni_background_color",
    "game_furni_stack_height",
    "game_furni_mannequin",
    "game_furni_trophy",
    "game_furni_mystery_trophy",
    "game_furni_recolor",
    "game_furni_requirements",
    "game_furni_friend_furni",
    "game_furni_effect_box",
    "game_furni_rentable_space",
    "game_furni_links",
    "game_furni_teleport_relink",
    "game_furni_video",
    "game_furni_placeholder",
    "game_furni_crafting",
    "game_furni_clothing_change",
    "game_furni_rent_confirmation",
];

#[derive(Default)]
pub struct FurniLayer {
    visualizer: Visualizer,
    layers: Vec<Layer>,
    removals: Vec<(f64, ObjectRemove)>,
    opening_presents: Vec<i32>,
    glow: GlowScratch,
    images: FurniImages,
    mover: Vec<render::Quad>,
    holes: Vec<FloorHole>,
    holes_revision: Option<(u64, Option<i32>)>,
    high_scores: Vec<(i32, bool)>,
    chest_icons: chest_icons::ChestIcons,
    mannequins: MannequinImages,
    screens: video::screens::Screens,
    halved: halved::Halved,
    composed: composed::ComposedImages,
    step_on: step_on::StepOn,
    guild_badges: Vec<Box<str>>,
    guilds_found: Option<(u64, usize)>,
}

impl ModuleDef<Client> for FurniLayer {
    const MANIFEST: Manifest = Manifest::new("game_furni")
        .describe("Floor furniture in rooms")
        .deps(&["game_room"])
        .later(DIALOGS)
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
            "OneWayDoorStatus",
            "DiceValue",
            "ObjectRemoveConfirm",
            "WiredMovements",
            "SlideObjectBundle",
            "FurnitureLabelsAndRegions",
            "FurnitureLabelsAndRegionsUpdate",
            "FurniRecolorUpdate",
        ])
        .layer(10);
}

impl Module<Client> for FurniLayer {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurnidataUpdated => Self::identify(ctx),
            Event::RoomEntered { .. } => {
                ctx.state.furni_labels.clear();
                ctx.state.furni.floor.clear();
                ctx.state.furni.moving = None;
                ctx.state.furni.placing = None;
                ctx.state.furni.revision += 1;
                self.removals.clear();
                self.opening_presents.clear();
            }
            Event::Click { x, y } if !ctx.state.over_ui(x, y) && ctx.state.placing.is_none() => clicks::single_click(ctx, x, y),
            Event::UseObject { target, from: actions::UseFrom::Room(tag) } => actions::double_click(ctx, target, tag),
            Event::UseObject { target, from: actions::UseFrom::Menu } => actions::use_object(ctx, target),
            Event::Confirmed(ConfirmAction::RemoveObject(object)) => ctx.post(&proto::messages::ConfirmedPickup(object)),
            Event::PresentOpening { furni_id } => self.opening_presents.push(furni_id),
            Event::Wheel { steps, x, y } if steps != 0 && ctx.state.modifiers.none() && !ctx.state.over_ui(x, y) => {
                Self::rotate_preview(ctx.state, steps > 0);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        while let Some(index) = self.removals.iter().position(|(due, _)| *due <= now) {
            let (_, removed) = self.removals.remove(index);
            self.remove_picked(ctx, &removed);
        }
        Self::sync_move(ctx.state);
        self.step_on.follow(ctx.state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_furni(ctx, frame);
    }
}
