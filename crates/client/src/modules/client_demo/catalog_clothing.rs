use assets::gamedata::Furnidata;
use proto::messages::{CatalogNode, CatalogOffer, CatalogPage, CatalogProduct};

const CATALOG_TYPE: &str = "NORMAL";
const HEADER: &str = "catalog_header_roombuilder";
const TAB_ICON: i32 = 69;
const PAGE: i32 = 950;
const PAGE_NAME: &str = "clothing";
const TITLE: &str = "Clothing";
const FURNI: &str = "s";
const WALL_ITEM: &str = "i";
const EFFECT: &str = "e";
const CREDITS: i32 = 5;
const CLOTHING_CLASSES: [&str; 4] = ["clothing_r20_bunnyoutfit", "clothing_r19_demonwings", "clothing_meowtfit", "clothing_fishhat"];
const EFFECTS: [i32; 6] = [4, 13, 5, 14, 38, 101];
const PLAIN_FURNI: &str = "chair_norja";
const PLAIN_WALL_ITEM: &str = "window_double_default";

pub struct ClothingShop {
    pub tab: CatalogNode,
    pub page_id: i32,
    pub page: CatalogPage,
}

fn offer(id: i32, localization: &str, kind: &str, class_id: i32) -> CatalogOffer {
    CatalogOffer {
        id,
        localization: localization.into(),
        rent: false,
        credits: CREDITS,
        points: 0,
        points_type: 0,
        silver: 0,
        giftable: true,
        products: vec![CatalogProduct { kind: kind.into(), class_id, extra: String::new(), count: 1, limited: None }],
        club_level: 0,
        bundle_allowed: false,
        preview_image: String::new(),
    }
}

impl ClothingShop {
    pub fn new(furnidata: &Furnidata) -> Self {
        let own_ids = PAGE * 100..;
        let floor = |class: &&str| furnidata.find_floor(class).map(|furni| (class.to_string(), FURNI, furni.id));
        let clothes = CLOTHING_CLASSES.iter().filter_map(floor);
        let effects = EFFECTS.iter().map(|&effect| (format!("fx_{effect}"), EFFECT, effect));
        let wall_item = furnidata.find_wall(PLAIN_WALL_ITEM).map(|furni| (PLAIN_WALL_ITEM.to_string(), WALL_ITEM, furni.id));
        let products = clothes.chain(effects).chain(floor(&PLAIN_FURNI)).chain(wall_item);
        let offers: Vec<CatalogOffer> = own_ids
            .zip(products)
            .map(|(own_id, (name, kind, class_id))| {
                let listed = furnidata.floor(class_id).filter(|_| kind == FURNI && name != PLAIN_FURNI).map(|furni| furni.offer_id);
                offer(listed.filter(|id| *id > 0).unwrap_or(own_id), &name, kind, class_id)
            })
            .collect();
        let tab = CatalogNode {
            visible: true,
            icon: TAB_ICON,
            page_id: PAGE,
            page_name: PAGE_NAME.into(),
            localization: TITLE.into(),
            offer_ids: offers.iter().map(|offer| offer.id).collect(),
            children: Vec::new(),
        };
        let page = CatalogPage {
            page_id: PAGE,
            catalog_type: CATALOG_TYPE.into(),
            layout: "default_3x3".into(),
            images: vec![HEADER.into()],
            texts: vec!["Try the clothes on before you buy them.".into()],
            offers,
            offer_id: -1,
            season_currency_as_credits: false,
            front_page: Vec::new(),
        };
        Self { tab, page_id: PAGE, page }
    }
}
