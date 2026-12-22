use std::sync::Arc;

use assets::gamedata::{FurniType, Furnidata, NO_OFFER};
use proto::messages::{
    BuilderSpot, BuildersClubFurniCount, BuildersClubSubscriptionStatus, CatalogIndex, CatalogNode, CatalogOffer, CatalogPage,
    CatalogProduct, parse_builder_place_room_item, parse_builder_place_wall_item,
};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 3] = ["BuildersClubQueryFurniCount", "BuildersClubPlaceRoomItem", "BuildersClubPlaceWallItem"];
pub const CATALOG_TYPE: &str = "BUILDERS_CLUB";
pub const TRY_PAGE: &str = "builders_club.try_page";
const SECONDS_LEFT: i32 = 12 * 24 * 60 * 60;
const GRACE: i32 = 3 * 24 * 60 * 60;
const FURNI_LIMIT: i32 = 50;
const MAX_FURNI_LIMIT: i32 = 100;
const FIRST_FURNI_COUNT: i32 = 4;
const MIN_CLUB_FURNI_ID: i32 = i32::MAX - 65535;
const FIRST_WALL_ID: i32 = MIN_CLUB_FURNI_ID + 30000;
const FLOOR_OFFERS: usize = 12;
const WALL_OFFERS: usize = 6;
const FRONT_PAGE: i32 = 9001;
const TRY: i32 = 9002;
const FLOOR_PAGE: i32 = 9003;
const WALL_PAGE: i32 = 9004;
const ADDONS: i32 = 9005;
const LOYALTY: i32 = 9006;
const ICON: i32 = 193;
const FRONT_TEXT: &str =
    "<b>Build without limits!</b><br><br>Borrow furni from the warehouse and place it in your own rooms while your membership lasts.";
const PAGE_TEXT: &str = "Drag furni straight into your room or use the buttons below.";
const ADDON_TEXT: &str = "Raise your furni limit with an add-on.";
const LOYALTY_TEXT: &str = "Spend loyalty points on extra building time.";
const ADDON_OFFERS: [(i32, &str, i32, i32); 2] = [(9101, "builders_club_addon_250furnis", 25, 0), (9102, "builders_club_addon_600furnis", 75, 10)];
const LOYALTY_OFFERS: [(i32, &str, i32, i32); 1] = [(9201, "loyalty_bc_31_days", 0, 30)];
const LOYALTY_POINTS: i32 = 5;

fn node(page_id: i32, name: &str, title: &str, offer_ids: Vec<i32>, children: Vec<CatalogNode>) -> CatalogNode {
    CatalogNode { visible: true, icon: ICON, page_id, page_name: name.into(), localization: title.into(), offer_ids, children }
}

fn page(page_id: i32, layout: &str, text: &str, offers: Vec<CatalogOffer>) -> CatalogPage {
    CatalogPage {
        page_id,
        catalog_type: CATALOG_TYPE.into(),
        layout: layout.into(),
        images: vec![String::new()],
        texts: vec![text.into(), text.into()],
        offers,
        offer_id: -1,
        season_currency_as_credits: false,
        front_page: Vec::new(),
    }
}

fn furni_offer(kind: &FurniType, wall: bool) -> CatalogOffer {
    CatalogOffer {
        id: kind.bc_offer_id,
        localization: kind.classname.to_string(),
        rent: false,
        credits: 0,
        points: 0,
        points_type: 0,
        silver: 0,
        giftable: false,
        products: vec![CatalogProduct {
            kind: if wall { "i" } else { "s" }.into(),
            class_id: kind.id,
            extra: String::new(),
            count: 1,
            limited: None,
        }],
        club_level: 0,
        bundle_allowed: false,
        preview_image: String::new(),
    }
}

pub(super) fn loyalty_offers() -> Vec<CatalogOffer> {
    LOYALTY_OFFERS.iter().map(priced_offer).collect()
}

pub(super) fn addon_offers() -> Vec<CatalogOffer> {
    ADDON_OFFERS.iter().map(priced_offer).collect()
}

fn priced_offer(&(id, name, credits, points): &(i32, &str, i32, i32)) -> CatalogOffer {
    CatalogOffer {
        id,
        localization: name.into(),
        rent: false,
        credits,
        points,
        points_type: if points > 0 { LOYALTY_POINTS } else { 0 },
        silver: 0,
        giftable: false,
        products: Vec::new(),
        club_level: 0,
        bundle_allowed: false,
        preview_image: String::new(),
    }
}

#[derive(Clone)]
pub struct DemoBuildersClub {
    index: Arc<CatalogIndex>,
    pages: Arc<Vec<CatalogPage>>,
    heights: Arc<Vec<(i32, f64)>>,
    furni_count: i32,
    placed: i32,
}

impl DemoBuildersClub {
    pub fn new(furnidata: &Furnidata, try_page: &str) -> Self {
        let mut kinds: Vec<(&FurniType, bool)> =
            furnidata.types().filter(|(f, _)| f.builders_club && f.bc_offer_id != NO_OFFER && !f.classname.starts_with("bc_")).collect();
        kinds.sort_by_key(|(f, wall)| (*wall, f.id));
        let floor: Vec<CatalogOffer> = kinds.iter().filter(|(_, w)| !w).take(FLOOR_OFFERS).map(|(f, w)| furni_offer(f, *w)).collect();
        let wall: Vec<CatalogOffer> = kinds.iter().filter(|(_, w)| *w).take(WALL_OFFERS).map(|(f, w)| furni_offer(f, *w)).collect();
        let heights = kinds.iter().map(|(f, _)| (f.id, f.height)).collect::<Vec<_>>();
        let try_offers: Vec<CatalogOffer> = floor.iter().take(3).cloned().collect();
        let purchase = |o: &CatalogOffer| {
            let class = o.products.first().map(|p| p.class_id);
            kinds.iter().find(|(f, _)| Some(f.id) == class).map(|(f, _)| f.offer_id).filter(|&id| id != NO_OFFER)
        };
        let ids = |offers: &[CatalogOffer]| offers.iter().flat_map(|o| std::iter::once(o.id).chain(purchase(o))).collect::<Vec<_>>();
        let addons: Vec<CatalogOffer> = addon_offers();
        let loyalty: Vec<CatalogOffer> = loyalty_offers();
        let tab = node(
            -1,
            "builders_club",
            "Builders Club",
            Vec::new(),
            vec![
                node(FRONT_PAGE, "builders_club_frontpage", "Builders Club", Vec::new(), Vec::new()),
                node(TRY, try_page, "Try it out", ids(&try_offers), Vec::new()),
                node(FLOOR_PAGE, "bc_floor", "Floor furni", ids(&floor), Vec::new()),
                node(WALL_PAGE, "bc_wall", "Wall furni", ids(&wall), Vec::new()),
                node(ADDONS, "builders_club_addons", "Add-ons", ids(&addons), Vec::new()),
                node(LOYALTY, "builders_club_loyalty", "Loyalty", ids(&loyalty), Vec::new()),
            ],
        );
        let index =
            CatalogIndex { root: node(-1, "root", "", Vec::new(), vec![tab]), new_additions: false, catalog_type: CATALOG_TYPE.into() };
        let pages = vec![
            page(FRONT_PAGE, "builders_club_frontpage", FRONT_TEXT, Vec::new()),
            page(TRY, "default_3x3", PAGE_TEXT, try_offers),
            page(FLOOR_PAGE, "default_3x3", PAGE_TEXT, floor),
            page(WALL_PAGE, "default_3x3", PAGE_TEXT, wall),
            page(ADDONS, "builders_club_addons", ADDON_TEXT, addons),
            page(LOYALTY, "builders_club_loyalty", LOYALTY_TEXT, loyalty),
        ];
        Self { index: index.into(), pages: pages.into(), heights: heights.into(), furni_count: FIRST_FURNI_COUNT, placed: 0 }
    }

    pub fn send_login(&self, out: &mut impl Sink) -> Result<(), String> {
        let status = BuildersClubSubscriptionStatus {
            seconds_left: SECONDS_LEFT,
            furni_limit: FURNI_LIMIT,
            max_furni_limit: MAX_FURNI_LIMIT,
            seconds_left_with_grace: SECONDS_LEFT + GRACE,
        };
        out.send("BuildersClubSubscriptionStatus", |w| status.write(w))?;
        self.send_count(out)
    }

    fn send_count(&self, out: &mut impl Sink) -> Result<(), String> {
        let count = BuildersClubFurniCount { furni_count: self.furni_count };
        out.send("BuildersClubFurniCount", |w| count.write(w))
    }

    pub fn send_index(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("CatalogIndex", |w| self.index.write(w))
    }

    pub fn send_page(&self, out: &mut impl Sink, page_id: i32, offer_id: i32) -> Result<(), String> {
        let Some(page) = self.pages.iter().find(|p| p.page_id == page_id) else { return Ok(()) };
        out.send("CatalogPage", |w| CatalogPage { offer_id, ..page.clone() }.write(w))
    }

    fn class_of(&self, offer_id: i32) -> Option<i32> {
        self.pages.iter().flat_map(|p| &p.offers).find(|o| o.id == offer_id).and_then(|o| o.products.first()).map(|p| p.class_id)
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let placement = match name {
            "BuildersClubQueryFurniCount" => return self.send_count(out),
            "BuildersClubPlaceRoomItem" => parse_builder_place_room_item(r).map(|m| m.placement),
            "BuildersClubPlaceWallItem" => parse_builder_place_wall_item(r).map(|m| m.placement),
            _ => return Ok(()),
        };
        let Ok(placement) = placement else { return Ok(()) };
        if self.furni_count >= FURNI_LIMIT {
            return self.send_count(out);
        }
        let Some(type_id) = self.class_of(placement.offer_id) else { return Ok(()) };
        self.placed += 1;
        match placement.spot {
            BuilderSpot::Floor { x, y, direction } => {
                let height = self.heights.iter().find(|(id, _)| *id == type_id).map_or(0.0, |h| h.1);
                let id = MIN_CLUB_FURNI_ID + self.placed;
                out.send("ObjectAdd", |w| {
                    w.int(id).int(type_id).int(x).int(y).int(direction).str("0.0").str(&height.to_string()).int(0);
                    w.int(0).str("0");
                    w.int(-1).int(2).int(1).str("Demo");
                })?;
            }
            BuilderSpot::Wall(location) => {
                let id = FIRST_WALL_ID + self.placed;
                out.send("ItemAdd", |w| {
                    w.str(&id.to_string()).int(type_id).str(&location).str("0").int(-1).int(2).int(1).str("Demo");
                })?;
            }
        }
        self.furni_count += 1;
        self.send_count(out)
    }
}
