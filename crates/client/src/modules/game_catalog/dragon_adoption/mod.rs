use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ClaimOutcome, ClaimProductOption, HasClaimedProduct, ProductClaimResult, ProductClaimState};
use proto::wire::Reader;
use render::Quad;
use ui::layout::Node;
use ui::skin::State as Look;

use crate::content::localization::fill;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};
use crate::imaging::pet_image::{LivePet, place};
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const VIEW: &str = "cursed_dragon_adoption";
const LINK: &str = "cursed_dragon_adoption/open";
const CLAIM_VARIABLE: &str = "cursed_dragon_adoption.claim_id";
const DEFAULT_CLAIM: &str = "cursed_dragon_adoption";
const HELP: &str = "header_button_help";
const PREVIEW: &str = "dragon_live_preview";
const PACKETS: [&str; 2] = ["HasClaimedProductResponse", "ClaimProductResult"];
const CYCLE_MS: f64 = 24_000.0;
const SCALE: i32 = 64;
const ZOOM: i32 = 2;
const PERCH: i32 = 18;
const DISABLED_BLEND: f32 = 0.5;

struct Dragon {
    adopt: &'static str,
    package: &'static str,
    name: &'static str,
    figure: &'static str,
    direction: i32,
    flames: (f64, f64),
    meal: (f64, f64),
}

const DRAGONS: [Dragon; 2] = [
    Dragon {
        adopt: "blue_adopt",
        package: "blue_package",
        name: "cursed_dragon_adoption.blue.name",
        figure: "37 0 ffffff",
        direction: 90,
        flames: (3_000.0, 7_000.0),
        meal: (11_000.0, 17_000.0),
    },
    Dragon {
        adopt: "purple_adopt",
        package: "purple_package",
        name: "cursed_dragon_adoption.purple.name",
        figure: "37 1 ffffff",
        direction: 180,
        flames: (5_000.0, 9_000.0),
        meal: (13_000.0, 19_000.0),
    },
];

impl Dragon {
    fn posture(&self, time_ms: f64) -> &'static str {
        let during = |(start, end): (f64, f64)| time_ms >= start && time_ms < end;
        if during(self.flames) {
            "flm"
        } else if during(self.meal) {
            "eat"
        } else {
            "std"
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Claim {
    #[default]
    Unknown,
    Fetching,
    Available,
    Claiming,
    Claimed,
    Unavailable,
}

impl Claim {
    fn after(outcome: ClaimOutcome) -> Self {
        match outcome {
            ClaimOutcome::Claimed | ClaimOutcome::AlreadyClaimed => Self::Claimed,
            ClaimOutcome::NotFound | ClaimOutcome::NotActive => Self::Unavailable,
            ClaimOutcome::Failed | ClaimOutcome::Other(_) => Self::Available,
        }
    }
}

struct Scene {
    panel: Panel,
    pets: Vec<Option<LivePet>>,
    opened: f64,
}

#[derive(Default)]
pub struct DragonAdoption {
    scene: Option<Scene>,
    claim: Claim,
    confirming: bool,
    quads: Vec<Quad>,
    layer: Vec<Quad>,
}

impl ModuleDef<Client> for DragonAdoption {
    const MANIFEST: Manifest = Manifest::new("game_catalog_dragon_adoption")
        .describe("Window to adopt one of the two dragons of the campaign")
        .deps(&["game_catalog"])
        .autoload(41)
        .layer(113)
        .packets(&PACKETS);
}

fn claim_id(ctx: &Ctx) -> String {
    let configured = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(CLAIM_VARIABLE));
    configured.filter(|claim| !claim.is_empty()).unwrap_or_else(|| DEFAULT_CLAIM.into())
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default()
}

fn dim(node: &mut Node, blend: f32) {
    node.blend = blend;
    node.children.iter_mut().for_each(|child| dim(child, blend));
}

impl DragonAdoption {
    fn open(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if !matches!(self.claim, Claim::Fetching | Claim::Claiming | Claim::Claimed) {
            self.claim = Claim::Fetching;
            ctx.post(&HasClaimedProduct(claim_id(ctx)));
        }
        if self.scene.is_none() {
            let Some(mut panel) = Panel::open(ctx, VIEW, Layer::Window).map(Panel::centred) else { return };
            panel.show(HELP, false);
            if let Some(preview) = panel.window.node_mut(PREVIEW) {
                preview.kind = "bitmap".into();
            }
            let pets = DRAGONS.iter().map(|dragon| LivePet::new(&boot.gamedata, dragon.figure, dragon.direction)).collect();
            self.scene = Some(Scene { panel, pets, opened: ctx.time() });
        }
        self.refresh(ctx);
    }

    fn refresh(&mut self, ctx: &Ctx) {
        let Some(scene) = self.scene.as_mut() else { return };
        let key = if self.claim == Claim::Claimed { "cursed_dragon_adoption.adopted" } else { "cursed_dragon_adoption.adopt" };
        let enabled = self.claim == Claim::Available && !self.confirming;
        for dragon in &DRAGONS {
            if let Some(button) = scene.panel.window.node_mut(dragon.adopt) {
                button.set_caption(&text(ctx, key));
                button.state = if enabled { Look::Default } else { Look::Disabled };
                dim(button, if enabled { 1.0 } else { DISABLED_BLEND });
            }
        }
        scene.panel.resettle();
    }

    fn ask(&mut self, ctx: &mut Ctx, index: usize) {
        if self.claim != Claim::Available || self.confirming {
            return;
        }
        self.confirming = true;
        let summary = fill(&text(ctx, "cursed_dragon_adoption.confirm.desc"), "colour", &text(ctx, DRAGONS[index].name));
        let kind = AlertKind::ConfirmThen(ConfirmAction::AdoptDragon(index as i32));
        ctx.emit(Event::Alert(Alert { kind, title: "${cursed_dragon_adoption.confirm.title}".into(), summary }));
        self.refresh(ctx);
    }

    fn answered(&mut self, ctx: &mut Ctx, adopted: Option<i32>) {
        if !std::mem::take(&mut self.confirming) {
            return;
        }
        if let Some(option) = adopted.filter(|_| self.claim == Claim::Available && self.scene.is_some()) {
            self.claim = Claim::Claiming;
            ctx.post(&ClaimProductOption { claim: claim_id(ctx), option });
        }
        self.refresh(ctx);
    }

    fn paint(&mut self, ctx: &mut Ctx) {
        let (Some(scene), Some(boot)) = (self.scene.as_mut(), ctx.state.boot.clone()) else { return };
        let elapsed_ms = (ctx.time() - scene.opened) * 1000.0;
        self.quads.clear();
        let window = &scene.panel.window;
        let Some(area) = window.rect_of(PREVIEW) else { return };
        for (dragon, pet) in DRAGONS.iter().zip(&mut scene.pets) {
            let (Some(pet), Some(package)) = (pet.as_mut(), window.rect_of(dragon.package)) else { continue };
            pet.set_posture(dragon.posture(elapsed_ms % CYCLE_MS));
            self.layer.clear();
            if pet.paint(&mut ctx.state.assets, &boot.gamedata, SCALE, elapsed_ms, &mut self.layer).is_none() {
                self.quads.clear();
                return;
            }
            let (x, y) = (package.x - area.x + package.w / 2, package.y - area.y + PERCH * ZOOM);
            place(&mut self.layer, x as f32, y as f32, ZOOM as f32);
            self.quads.append(&mut self.layer);
        }
    }
}

impl Module<Client> for DragonAdoption {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == PACKETS[0] {
            let Ok(answer) = ProductClaimState::parse(r) else { return };
            if self.claim != Claim::Fetching || answer.claim != claim_id(ctx) {
                return;
            }
            self.claim = if answer.claimed { Claim::Claimed } else { Claim::Available };
        } else {
            let Ok(answer) = ProductClaimResult::parse(r) else { return };
            if self.claim != Claim::Claiming || answer.claim != claim_id(ctx) {
                return;
            }
            self.claim = Claim::after(answer.outcome);
        }
        self.refresh(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) if link == LINK || link.starts_with(&format!("{LINK}/")) => return self.open(ctx),
            &Event::Confirmed(ConfirmAction::AdoptDragon(option)) => return self.answered(ctx, Some(option)),
            Event::Dismissed(ConfirmAction::AdoptDragon(_)) => return self.answered(ctx, None),
            _ => {}
        }
        let Some(path) = self.scene.as_mut().and_then(|scene| scene.panel.clicked(&ctx.state.ui, event)) else { return };
        if is_close(&path) {
            self.scene = None;
        } else if let Some(index) = DRAGONS.iter().position(|dragon| has(&path, dragon.adopt)) {
            self.ask(ctx, index);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.scene.is_none() {
            return;
        }
        self.paint(ctx);
        if let Some(scene) = self.scene.as_mut() {
            scene.panel.draw(ctx, frame, &[(PREVIEW, &self.quads)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_dragon_breathes_fire_and_eats_in_its_turn() {
        let postures = |time: f64| [DRAGONS[0].posture(time), DRAGONS[1].posture(time)];
        assert_eq!(postures(0.0), ["std", "std"]);
        assert_eq!(postures(4_000.0), ["flm", "std"]);
        assert_eq!(postures(8_000.0), ["std", "flm"]);
        assert_eq!(postures(14_000.0), ["eat", "eat"]);
        assert_eq!(postures(18_000.0), ["std", "eat"]);
    }

    #[test]
    fn a_failed_claim_can_be_tried_again() {
        assert_eq!(Claim::after(ClaimOutcome::AlreadyClaimed), Claim::Claimed);
        assert_eq!(Claim::after(ClaimOutcome::NotActive), Claim::Unavailable);
        assert_eq!(Claim::after(ClaimOutcome::Failed), Claim::Available);
    }
}
