mod category;
pub mod clothes;
mod desk;
mod effects;
mod images;
mod model;
mod parts;
mod view;
mod views;
mod wardrobe;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::FigureSetIds;
use proto::wire::Reader;

use self::desk::Desk;
use crate::host::{Client, Ctx, Event, Frame};
use crate::imaging::figure_container as figure;

const NAME: &str = "game_avatar_editor";
const LINK_ID: &str = "avatareditor";
const LINK_OPEN: &str = "open";

#[derive(Default)]
pub struct AvatarEditor {
    own: Desk,
    furni: Desk,
}

impl ModuleDef<Client> for AvatarEditor {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Avatar editor and wardrobe (clothes window)").autoload(41).layer(108).packets(&[
            "UserRights",
            "Wardrobe",
            "HotLooks",
            "FigureSetIds",
            "UserNftWardrobe",
            "UserNftWardrobeSelection",
            "AvatarEffectAdded",
            "AvatarEffectActivated",
            "AvatarEffectExpired",
            "AvatarEffectSelected",
            "AvatarEffect",
        ]);
}

impl Module<Client> for AvatarEditor {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "FigureSetIds" {
            let sets = FigureSetIds::parse(r).map(|f| f.set_ids).unwrap_or_default();
            self.furni.own_sets(sets.clone());
            return self.own.own_sets(sets);
        }
        self.own.packet(ctx, name, r);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::OpenAvatarEditor => self.own.open(ctx),
            Event::OpenAvatarEffects => self.own.open_effects(ctx),
            Event::ClientLink(link) if link.split('/').take(2).eq([LINK_ID, LINK_OPEN]) => self.own.open(ctx),
            Event::CollectiblesReloaded => self.own.load_collectibles_again(ctx),
            Event::EditFurniClothes(clothes) => self.furni.open_clothes(ctx, clothes),
            _ => {}
        }
        self.own.event(ctx, event);
        self.furni.event(ctx, event);
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.own.update(ctx, dt);
        self.furni.update(ctx, dt);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.own.draw(ctx, frame);
        self.furni.draw(ctx, frame);
    }
}
