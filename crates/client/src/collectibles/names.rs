use assets::gamedata::Gamedata;
use proto::messages::CollectibleItem;

use crate::session::badges::badge_name;

pub const UNKNOWN: i16 = -1;
pub const WALL_ITEM: i16 = 0;
pub const FLOOR_ITEM: i16 = 1;
pub const AVATAR_EFFECT: i16 = 2;
pub const BADGE: i16 = 4;
pub const CHAT_STYLE: i16 = 9;
pub const PET: i16 = 10;
pub const CLOTHING: i16 = 11;
const RARITY_COLOR: u32 = 0x88_88_88;
const CHAT_STYLE_KEY: &str = "product.type.chatstyle";

pub fn type_key(product_type: i16) -> Option<&'static str> {
    Some(match product_type {
        FLOOR_ITEM => "product.type.room",
        WALL_ITEM => "product.type.wall",
        CLOTHING => "product.type.clothing",
        CHAT_STYLE => CHAT_STYLE_KEY,
        BADGE => "product.type.badge",
        AVATAR_EFFECT => "product.type.effect",
        PET => "product.type.pets",
        _ => return None,
    })
}

pub fn product_type(gamedata: &Gamedata, product_type: i16) -> String {
    match type_key(product_type) {
        Some(key) => gamedata.texts.get(key).unwrap_or_default(),
        None => "Unknown".into(),
    }
}

pub fn product_name(gamedata: &Gamedata, product_type: i16, item: &str) -> String {
    let text = |key: &str| gamedata.texts.get(key);
    let id = item.trim().parse().ok();
    match product_type {
        UNKNOWN => "unknown".into(),
        CLOTHING | FLOOR_ITEM => {
            let furni = id.and_then(|id| gamedata.furnidata.floor(id));
            furni.map_or_else(|| "(missing floor item)".into(), |furni| furni.name.to_string())
        }
        WALL_ITEM => {
            let furni = id.and_then(|id| gamedata.furnidata.wall(id));
            furni.map_or_else(|| "(missing wall item)".into(), |furni| furni.name.to_string())
        }
        AVATAR_EFFECT => text(&format!("fx_{item}")).unwrap_or_default(),
        BADGE => badge_name(text, item),
        PET => text(&format!("pet.type.{item}")).unwrap_or_default(),
        CHAT_STYLE => text(CHAT_STYLE_KEY).unwrap_or_default(),
        _ => "(missing)".into(),
    }
}

pub fn item_name(gamedata: &Gamedata, item: &CollectibleItem) -> String {
    product_name(gamedata, item.product_type, &item.item_type_id)
}

pub fn rarity_color(_rarity: &str) -> u32 {
    RARITY_COLOR
}

#[cfg(test)]
mod tests {
    use assets::gamedata::Furnidata;

    use super::*;

    fn gamedata() -> Gamedata {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":1,"classname":"chair","name":"Demo chair"}]},
                "wallitemtypes":{"furnitype":[{"id":1,"classname":"poster","name":"Demo poster"}]}}"#,
        )
        .unwrap();
        let mut gamedata = Gamedata {
            variables: Default::default(),
            texts: Default::default(),
            furnidata,
            resources: Default::default(),
            pets: Default::default(),
        };
        gamedata.texts.extend("fx_4=Demo effect\npet.type.2=Demo pet\nproduct.type.pets=Pets\nproduct.type.chatstyle=Bubble");
        gamedata
    }

    #[test]
    fn products_are_named_by_their_kind() {
        let gamedata = gamedata();
        let name = |kind, item| product_name(&gamedata, kind, item);
        assert_eq!(
            (name(FLOOR_ITEM, "1"), name(CLOTHING, "1"), name(WALL_ITEM, "1")),
            ("Demo chair".into(), "Demo chair".into(), "Demo poster".into())
        );
        assert_eq!((name(FLOOR_ITEM, "9"), name(WALL_ITEM, "x")), ("(missing floor item)".into(), "(missing wall item)".into()));
        assert_eq!(
            (name(AVATAR_EFFECT, "4"), name(PET, "2"), name(CHAT_STYLE, "7")),
            ("Demo effect".into(), "Demo pet".into(), "Bubble".into())
        );
        assert_eq!((name(UNKNOWN, ""), name(6, "1")), ("unknown".into(), "(missing)".into()));
        assert_eq!((product_type(&gamedata, PET), product_type(&gamedata, 6)), ("Pets".into(), "Unknown".into()));
    }
}
