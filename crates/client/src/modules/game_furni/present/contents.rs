use assets::gamedata::{FurniType, Gamedata};
use assets::products::Products;
use proto::messages::{PresentOpened, ProductKind};

use crate::imaging::furni_image::item_class;
use crate::imaging::pet_image::pet_figure;
use crate::modules::game_furni::picture::Picture;
use crate::modules::game_furni::widget::OwnedItem;

const FLOOR: &str = "floor";
const WALLPAPER: &str = "wallpaper";
const LANDSCAPE: &str = "landscape";
const POSTER: &str = "poster";
const HORSE: i32 = 15;
const HORSE_SCALE: i32 = 32;
const PET_SCALE: i32 = 64;
const CREDITS: &str = "Credits";
const DUCKETS: &str = "Duckets";
const BUILDERS_CLUB_CODES: [&str; 2] = ["builders_club", "loyalty_bc"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub item: Option<OwnedItem>,
    pub id: Option<i32>,
    pub in_room: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    pub kind: ProductKind,
    pub product_code: String,
    pub name: String,
    pub picture: Picture,
    pub space: bool,
    pub placed: Placed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices {
    pub keep_in_room: bool,
    pub place_in_room: bool,
    pub put_in_inventory: bool,
    pub close: bool,
}

fn text(gamedata: &Gamedata, key: &str) -> String {
    gamedata.texts.get(key).unwrap_or_default()
}

fn poster_number(product_code: &str) -> String {
    let digits: String = product_code.strip_prefix(POSTER).unwrap_or("").trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u32>().map_or_else(|_| String::new(), |n| n.to_string())
}

fn currency_name(gamedata: &Gamedata, product_code: &str) -> String {
    let key = match product_code {
        CREDITS => "purse_coins",
        DUCKETS => "achievements.activitypoint.0",
        _ => "widget.furni.present.title",
    };
    text(gamedata, key)
}

impl Placed {
    fn of(opened: &PresentOpened) -> Self {
        let id = (opened.placed_item_id > 0).then_some(opened.placed_item_id);
        let item = id.and_then(|id| match opened.placed_kind {
            ProductKind::Floor => Some(OwnedItem::Floor(id)),
            ProductKind::Wall => Some(OwnedItem::Wall(id)),
            ProductKind::Pet => Some(OwnedItem::Pet(id)),
            _ => None,
        });
        Self { item, id, in_room: opened.placed_in_room }
    }
}

impl Contents {
    pub fn of(opened: &PresentOpened, gamedata: &Gamedata, products: &Products) -> Option<Self> {
        let furnidata = &gamedata.furnidata;
        let furni = match opened.kind {
            ProductKind::Floor => furnidata.floor(opened.class_id),
            ProductKind::Wall => furnidata.wall(opened.class_id),
            _ => None,
        };
        let class = furni.map(|f| &*f.classname);
        let space = opened.kind == ProductKind::Wall && matches!(class, Some(FLOOR | WALLPAPER | LANDSCAPE));
        let named = || {
            let product = products.name(&opened.product_code);
            product.or_else(|| furni.map(|f: &FurniType| &*f.name)).unwrap_or_default().to_string()
        };
        let (picture, name) = match (&opened.kind, class) {
            (ProductKind::Club, _) => (Picture::Asset("packagecard_icon_hc".into()), text(gamedata, "widget.furni.present.hc")),
            (ProductKind::Wall, None) => return None,
            (ProductKind::Wall, Some(FLOOR)) => {
                (Picture::Asset("packagecard_icon_floor".into()), text(gamedata, "inventory.furni.item.floor.name"))
            }
            (ProductKind::Wall, Some(LANDSCAPE)) => {
                (Picture::Asset("packagecard_icon_landscape".into()), text(gamedata, "inventory.furni.item.landscape.name"))
            }
            (ProductKind::Wall, Some(WALLPAPER)) => {
                (Picture::Asset("packagecard_icon_wallpaper".into()), text(gamedata, "inventory.furni.item.wallpaper.name"))
            }
            (ProductKind::Wall, Some(POSTER)) => {
                (Picture::Icon(item_class(furnidata, true, opened.class_id, &poster_number(&opened.product_code))?), named())
            }
            (ProductKind::Wall, Some(class)) => (Picture::Icon(class.to_string()), furni.map(|f| f.name.to_string()).unwrap_or_default()),
            _ => (Self::product_picture(opened, gamedata), named()),
        };
        let name =
            if opened.kind == ProductKind::Currency && name.is_empty() { currency_name(gamedata, &opened.product_code) } else { name };
        Some(Self {
            kind: opened.kind.clone(),
            product_code: opened.product_code.clone(),
            name,
            picture,
            space,
            placed: Placed::of(opened),
        })
    }

    fn product_picture(opened: &PresentOpened, gamedata: &Gamedata) -> Picture {
        if opened.placed_kind == ProductKind::Pet && !opened.pet_figure.is_empty() {
            let figure = pet_figure(&opened.pet_figure);
            let scale = if figure.type_id == HORSE { HORSE_SCALE } else { PET_SCALE };
            return Picture::Pet { figure, scale };
        }
        gamedata.furnidata.floor(opened.class_id).map_or(Picture::Nothing, |f| Picture::Furni(f.classname.to_string()))
    }

    pub fn is_club(&self) -> bool {
        matches!(self.kind, ProductKind::Club | ProductKind::Currency)
    }

    pub fn choices(&self) -> Choices {
        let builders_club = self.placed.id.is_none() && BUILDERS_CLUB_CODES.iter().any(|code| self.product_code.starts_with(code));
        let placeable = self.placed.id.is_some() || matches!(self.kind, ProductKind::Floor | ProductKind::Wall | ProductKind::Pet);
        let movable = placeable && !self.space && !self.is_club() && !builders_club;
        Choices {
            keep_in_room: movable && self.placed.in_room,
            place_in_room: movable && !self.placed.in_room,
            put_in_inventory: movable,
            close: builders_club,
        }
    }
}

#[cfg(test)]
mod tests {
    use assets::gamedata::{Furnidata, Variables};
    use assets::pets::PetTypes;

    use super::*;

    const FURNI: &[u8] = br#"{"roomitemtypes":{"furnitype":[{"id":26,"classname":"chair","name":"Chair"}]},
        "wallitemtypes":{"furnitype":[{"id":1,"classname":"wallpaper","name":"Wallpaper"},{"id":2,"classname":"poster","name":"Poster"},
        {"id":3,"classname":"mirror","name":"Mirror"}]}}"#;

    fn gamedata() -> Gamedata {
        let texts = "widget.furni.present.hc=A subscription\npurse_coins=Credits\ninventory.furni.item.wallpaper.name=Paper\nwidget.furni.present.title=Gift";
        Gamedata {
            variables: Variables::default(),
            texts: Variables::parse(texts),
            furnidata: Furnidata::parse(FURNI).unwrap(),
            resources: Default::default(),
            pets: PetTypes::default(),
        }
    }

    fn products() -> Products {
        Products::parse(br#"{"productdata":{"product":[{"code":"a0 chair","name":"Soft chair"},{"code":"poster 12","name":"Map"}]}}"#)
            .unwrap()
    }

    fn opened(kind: ProductKind, class_id: i32, code: &str) -> PresentOpened {
        PresentOpened {
            placed_kind: kind.clone(),
            kind,
            class_id,
            product_code: code.into(),
            placed_item_id: 0,
            placed_in_room: false,
            pet_figure: String::new(),
        }
    }

    fn contents(opened: &PresentOpened) -> Contents {
        Contents::of(opened, &gamedata(), &products()).unwrap()
    }

    #[test]
    fn floor_items_take_the_product_name_and_show_the_furni() {
        let chair = contents(&opened(ProductKind::Floor, 26, "a0 chair"));
        assert_eq!((chair.name.as_str(), &chair.picture), ("Soft chair", &Picture::Furni("chair".into())));
        assert_eq!(contents(&opened(ProductKind::Floor, 26, "unknown")).name, "Chair");
    }

    #[test]
    fn wall_items_show_their_icon_or_the_room_surface() {
        let mirror = contents(&opened(ProductKind::Wall, 3, "a0 mirror"));
        assert_eq!((mirror.name.as_str(), &mirror.picture), ("Mirror", &Picture::Icon("mirror".into())));
        let paper = contents(&opened(ProductKind::Wall, 1, "a0 wallpaper"));
        assert_eq!(
            (paper.name.as_str(), &paper.picture, paper.space),
            ("Paper", &Picture::Asset("packagecard_icon_wallpaper".into()), true)
        );
        let poster = contents(&opened(ProductKind::Wall, 2, "poster 012"));
        assert_eq!(poster.picture, Picture::Icon("poster12".into()));
        assert_eq!(Contents::of(&opened(ProductKind::Wall, 99, ""), &gamedata(), &products()), None);
    }

    #[test]
    fn currencies_and_clubs_have_their_own_texts_and_no_buttons() {
        let credits = contents(&opened(ProductKind::Currency, 0, "Credits"));
        assert_eq!((credits.name.as_str(), &credits.picture), ("Credits", &Picture::Nothing));
        assert_eq!(contents(&opened(ProductKind::Currency, 0, "Shells")).name, "Gift");
        let club = contents(&opened(ProductKind::Club, 0, "hc"));
        assert_eq!(club.name, "A subscription");
        let none = Choices { keep_in_room: false, place_in_room: false, put_in_inventory: false, close: false };
        assert_eq!((credits.choices(), club.choices()), (none, none));
    }

    #[test]
    fn placed_items_can_stay_or_go_to_the_inventory() {
        let mut chair = opened(ProductKind::Floor, 26, "a0 chair");
        chair.placed_item_id = 40;
        chair.placed_in_room = true;
        let mut inside = contents(&chair);
        assert_eq!(inside.placed, Placed { item: Some(OwnedItem::Floor(40)), id: Some(40), in_room: true });
        assert_eq!(inside.choices(), Choices { keep_in_room: true, place_in_room: false, put_in_inventory: true, close: false });
        inside.placed.in_room = false;
        assert_eq!(inside.choices(), Choices { keep_in_room: false, place_in_room: true, put_in_inventory: true, close: false });
    }

    #[test]
    fn builders_club_gifts_only_close() {
        let days = contents(&opened(ProductKind::Other("x".into()), 0, "builders_club_30_days"));
        assert_eq!(days.choices(), Choices { keep_in_room: false, place_in_room: false, put_in_inventory: false, close: true });
    }

    #[test]
    fn horses_are_drawn_at_half_scale() {
        let mut pet = opened(ProductKind::Pet, 0, "a0 pet15");
        pet.pet_figure = "15 2 FFFFFF 0".into();
        assert!(matches!(contents(&pet).picture, Picture::Pet { scale: HORSE_SCALE, .. }));
        pet.pet_figure = "1 2 FFFFFF 0".into();
        assert!(matches!(contents(&pet).picture, Picture::Pet { scale: PET_SCALE, .. }));
    }
}
