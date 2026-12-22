use std::hash::{Hash, Hasher};

use ahash::AHasher;
use assets::aliases::ObjectAliases;
use assets::gamedata::{Furnidata, Gamedata};
use avatar::compose::{Composer, Expression, Gesture, Pose};
use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::{PetFigure, CatalogOffer, CatalogProduct, PrizeProduct};
use render::{ComposeKind, Quad};
use ui::window::Window;

use super::product::{
    BADGE, BOT, CHAT_STYLE, CLUB, EFFECT, FLOOR, HABBICON, BundledExtra, Pricing, WALL, bundled_extra, catalogue_url, is_badge, main_product, pricing, product_furni,
};
use super::view::ProductExtra;
use crate::content::{ChatSkins, UiContent};
use crate::engine::compose::ImageKey;
use crate::habbicons::library::ImageKey as HabbiconKey;
use crate::host::{Boot, State};
use crate::imaging::furni_image::item_class;
use crate::imaging::image_box;
use crate::imaging::pet_image::PetImages;
use crate::imaging::portrait::Faces;
use crate::imaging::product_icon::{PetCanvas, draw_pet};
use crate::modules::game_inventory::badges_view::badge_url;

const DEAL: &str = "ctlg_pic_deal_icon_narrow";
const CLUB_ICON: &str = "icon_hc";
const HABBICON_SIZE: f32 = 40.0;
const HABBICON_PLACEHOLDER: u32 = 0x8F_8F_8F;
const BOT_DIRECTION: u8 = 4;
const BOT_HEAD_DIRECTION: u8 = 3;
const WAVING_DIRECTION: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    Smiling,
    Waving,
}

impl Stance {
    fn pose(self) -> Pose {
        let smiling = Pose { gesture: Some(Gesture::Smile), ..Pose::default() };
        match self {
            Self::Smiling => Pose { body: BOT_DIRECTION, head: BOT_HEAD_DIRECTION, ..smiling },
            Self::Waving => Pose { body: WAVING_DIRECTION, head: WAVING_DIRECTION, expression: Some(Expression::Wave), ..smiling },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawing {
    Head(Vec<FigureEntry>),
    Body(Vec<FigureEntry>, Stance),
    Habbicon(i32),
    Pet { figure: PetFigure, canvas: PetCanvas },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    Empty,
    Asset(String),
    Drawn(Drawing),
}

impl Picture {
    fn of_asset(asset: Option<String>) -> Self {
        asset.map_or(Self::Empty, Self::Asset)
    }

    pub fn asset(&self) -> Option<&str> {
        match self {
            Self::Asset(asset) => Some(asset),
            Self::Empty | Self::Drawn(_) => None,
        }
    }
}

fn surface_thumbnail(furnidata: &Furnidata, product: &CatalogProduct) -> Option<String> {
    let furni = product_furni(furnidata, product).filter(|_| product.kind == WALL)?;
    let extra = &product.extra;
    match &*furni.classname {
        "floor" => Some(format!("th_floor_{extra}")),
        "wallpaper" => Some(format!("th_wall_{extra}")),
        "landscape" => Some(format!("th_landscape_{}_001", extra.replacen('.', "_", 1))),
        _ => None,
    }
}

pub struct Pictures<'a> {
    gamedata: &'a Gamedata,
    ui: &'a UiContent,
    chat: &'a ChatSkins,
    aliases: &'a ObjectAliases,
}

impl<'a> Pictures<'a> {
    pub fn new(boot: &'a Boot, aliases: &'a ObjectAliases) -> Self {
        Self { gamedata: &boot.gamedata, ui: &boot.content.ui, chat: &boot.content.chat, aliases }
    }

    pub fn furnidata(&self) -> &Furnidata {
        &self.gamedata.furnidata
    }

    fn furni(&self, wall: bool, class_id: i32, extra: &str) -> Picture {
        let class = item_class(&self.gamedata.furnidata, wall, class_id, extra);
        Picture::of_asset(class.and_then(|class| self.gamedata.furni_icon_url(&class, self.aliases)))
    }

    fn bundled(&self, name: String) -> Picture {
        Picture::of_asset(self.ui.url(&name).map(|_| name))
    }

    pub fn product(&self, product: &CatalogProduct) -> Picture {
        match product.kind.as_str() {
            FLOOR => self.furni(false, product.class_id, ""),
            WALL => self.furni(true, product.class_id, &product.extra),
            EFFECT => self.bundled(format!("fx_icon_{}_png", product.class_id)),
            CLUB => self.bundled(CLUB_ICON.into()),
            BADGE => Picture::Asset(badge_url(&product.extra)),
            BOT => Picture::Drawn(Drawing::Head(parse_figure(&product.extra))),
            CHAT_STYLE => {
                let preview = product.extra.trim().parse().ok().and_then(|style| self.chat.selector_preview(style));
                Picture::of_asset(preview.and_then(|name| self.chat.bundle.url(&name)))
            }
            HABBICON => Picture::Drawn(Drawing::Habbicon(product.extra.trim().parse().unwrap_or_default())),
            _ => Picture::Empty,
        }
    }

    pub fn extra(&self, offer: &CatalogOffer) -> Option<ProductExtra> {
        Some(match bundled_extra(offer)? {
            BundledExtra::Product(badge) if is_badge(badge) => ProductExtra::Badge(badge_url(&badge.extra)),
            BundledExtra::Product(style) => ProductExtra::ChatStyle(self.product(style).asset().map(str::to_string)),
            BundledExtra::NinjaEffect => ProductExtra::NinjaEffect,
        })
    }

    pub fn offer(&self, offer: &CatalogOffer) -> Picture {
        match (pricing(offer), main_product(offer)) {
            (Pricing::Bundle, _) => self.bundled(DEAL.into()),
            (Pricing::Single | Pricing::Multi, Some(product)) => match surface_thumbnail(&self.gamedata.furnidata, product) {
                Some(name) => Picture::Asset(format!("{}{name}.png", catalogue_url(self.gamedata))),
                None => self.product(product),
            },
            _ => Picture::Empty,
        }
    }

    pub fn prize(&self, product: &PrizeProduct) -> Picture {
        self.product(&CatalogProduct {
            kind: product.kind.clone(),
            class_id: product.type_id,
            extra: if product.kind == CHAT_STYLE { product.type_id.to_string() } else { String::new() },
            count: 1,
            limited: None,
        })
    }

    pub fn deal(&self) -> Picture {
        self.bundled(DEAL.into())
    }

    pub fn search_result(&self, offer: &CatalogOffer) -> Picture {
        main_product(offer).map_or(Picture::Empty, |product| self.furni(product.kind == WALL, product.class_id, ""))
    }

    pub fn preview(&self, offer: &CatalogOffer, stance: Stance) -> Picture {
        match main_product(offer) {
            Some(product) if product.kind == BOT => Picture::Drawn(Drawing::Body(parse_figure(&product.extra), stance)),
            Some(product) => self.product(product),
            None => Picture::Empty,
        }
    }
}

#[derive(Debug)]
struct Canvas {
    slot: String,
    drawing: Drawing,
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct Drawings {
    canvases: Vec<Canvas>,
    composer: Composer,
    pets: PetImages,
}

fn halved_head(
    faces: &mut Faces,
    composer: &mut Composer,
    figure: &[FigureEntry],
    quads: &mut Vec<Quad>,
) -> Option<(ImageKey, (u32, u32))> {
    let (width, height) = faces.head(composer, figure, quads);
    if quads.is_empty() {
        return None;
    }
    let mut hasher = AHasher::default();
    BOT.hash(&mut hasher);
    for entry in figure {
        (entry.kind, entry.set, &entry.colors).hash(&mut hasher);
    }
    Some((ImageKey(hasher.finish()), ((width as u32).div_ceil(2), (height as u32).div_ceil(2))))
}

impl Drawings {
    pub fn clear(&mut self) {
        self.canvases.clear();
    }

    pub fn remove(&mut self, prefix: &str) {
        self.canvases.retain(|canvas| !canvas.slot.starts_with(prefix));
    }

    pub fn show(&mut self, slot: String, picture: Picture) {
        self.canvases.retain(|canvas| canvas.slot != slot);
        if let Picture::Drawn(drawing) = picture {
            self.canvases.push(Canvas { slot, drawing, quads: Vec::new() });
        }
    }

    pub fn draw(&mut self, boot: &Boot, state: &mut State, window: &Window) {
        for Canvas { slot, drawing, quads } in &mut self.canvases {
            quads.clear();
            let Some(area) = window.rect_of(slot) else { continue };
            match drawing {
                Drawing::Head(figure) => {
                    let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                    let Some((key, size)) = halved_head(&mut faces, &mut self.composer, figure, quads) else { continue };
                    let image = state.compositions.request_image(key, size, ComposeKind::Half, quads);
                    quads.clear();
                    quads.push(Quad::sprite(image, 0.0, 0.0, false));
                }
                Drawing::Body(figure, stance) => {
                    let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                    faces.posed(&mut self.composer, figure, stance.pose(), quads);
                }
                Drawing::Pet { figure, canvas } => {
                    let canvas = PetCanvas { area: (area.w, area.h), ..*canvas };
                    draw_pet(&mut self.pets, figure, canvas, &boot.gamedata, &mut state.assets, &mut state.compositions, quads);
                    continue;
                }
                Drawing::Habbicon(id) => {
                    let image = state.habbicons.library.image(&mut state.assets, HabbiconKey::preview(*id));
                    quads.push(match image {
                        Some(image) => Quad::sprite(image, 0.0, 0.0, false),
                        None => Quad::sprite(state.screen.white, 0.0, 0.0, false)
                            .scaled(HABBICON_SIZE, HABBICON_SIZE)
                            .tint(HABBICON_PLACEHOLDER, u8::MAX),
                    });
                }
            }
            image_box::centre(quads, (area.w, area.h));
        }
    }

    pub fn slots(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        self.canvases.iter().map(|canvas| (canvas.slot.as_str(), canvas.quads.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn furnidata() -> Furnidata {
        Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":1,"classname":"floor"}]},"wallitemtypes":{"furnitype":[
                {"id":1,"classname":"floor"},{"id":2,"classname":"wallpaper"},{"id":3,"classname":"landscape"},{"id":4,"classname":"poster"}]}}"#,
        )
        .unwrap()
    }

    #[test]
    fn surfaces_use_the_thumbnail_of_their_pattern() {
        let thumbnail = |kind: &str, class_id: i32, extra: &str| {
            surface_thumbnail(&furnidata(), &CatalogProduct { kind: kind.into(), class_id, extra: extra.into(), count: 1, limited: None })
        };
        assert_eq!(thumbnail(WALL, 1, "101").as_deref(), Some("th_floor_101"));
        assert_eq!(thumbnail(WALL, 2, "1902").as_deref(), Some("th_wall_1902"));
        assert_eq!(thumbnail(WALL, 3, "1.12").as_deref(), Some("th_landscape_1_12_001"));
        assert_eq!((thumbnail(WALL, 4, "5"), thumbnail(FLOOR, 1, "5")), (None, None));
    }

    #[test]
    fn a_slot_holds_one_drawing_and_assets_need_none() {
        let mut drawings = Drawings::default();
        drawings.show("a".into(), Picture::Drawn(Drawing::Habbicon(5)));
        drawings.show("a".into(), Picture::Drawn(Drawing::Habbicon(1)));
        drawings.show("b".into(), Picture::Asset("icon".into()));
        assert_eq!(drawings.slots().map(|(slot, _)| slot).collect::<Vec<_>>(), ["a"]);
        drawings.show("a".into(), Picture::Empty);
        assert_eq!(drawings.slots().count(), 0);
    }
}
