use std::sync::Arc;

use assets::gamedata::{FurniType, Furnidata, NO_OFFER};
use proto::messages::{
    BundleDiscountRuleset, CatalogIndex, CatalogNode, CatalogOffer, CatalogPage, CatalogProduct, FrontPageItem, FrontPageTarget,
    GiftPurchase, GiftWrappingConfiguration, NotEnoughBalance,
};

use super::room::{DemoRoom, Sink};

const LAYOUT: &str = "default_3x3";
const HEADER: &str = "catalog_header_roombuilder";
const CATALOG_TYPE: &str = "NORMAL";
const FRONT_PAGE_ID: i32 = 1;
const SEARCH_PAGE: i32 = -12345678;
const VOUCHER: &str = "DEMO";
const VOUCHER_CREDITS: i32 = 100;
const VOUCHER_UNKNOWN: &str = "1";
const FRONT_LAYOUT: &str = "frontpage4";
const WRAPPING_PRICE: i32 = 1;
const WRAPPINGS: [&str; 10] = [
    "present_wrap*1",
    "present_wrap*2",
    "present_wrap*3",
    "present_wrap*4",
    "present_wrap*5",
    "present_wrap*6",
    "present_wrap*7",
    "present_wrap*8",
    "present_wrap*9",
    "present_wrap*10",
];
const DEFAULT_WRAPPINGS: [&str; 6] = ["present_gen1", "present_gen2", "present_gen3", "present_gen4", "present_gen5", "present_gen6"];
const BOXES: [i32; 8] = [0, 1, 2, 3, 4, 5, 6, 8];
const RIBBONS: [i32; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
const RULESET: (i32, i32, i32, i32) = (100, 6, 1, 2);
const RULESET_THRESHOLDS: [i32; 2] = [40, 99];
const FRONT_ITEMS: [(&str, &str, &str); 4] = [
    ("Norja is back!", "catalogue/catalog_monkey_teaser.gif", "norja"),
    ("Sweet dreams", "catalogue/frontpage_teaser.gif", "beds"),
    ("Grow your own garden", "catalogue/ctlg_furnimatic_image.gif", "plants"),
    ("Light up your room", "catalogue/hc_catalog_teaser.gif", "lighting"),
];

fn front_page() -> (CatalogNode, CatalogPage) {
    let items = FRONT_ITEMS
        .iter()
        .enumerate()
        .map(|(i, &(name, image, page))| FrontPageItem {
            position: i as i32,
            name: name.into(),
            image: image.into(),
            target: FrontPageTarget::Page(page.into()),
            expires_in: -1,
        })
        .collect();
    let page = CatalogPage {
        page_id: FRONT_PAGE_ID,
        catalog_type: CATALOG_TYPE.into(),
        layout: FRONT_LAYOUT.into(),
        images: vec![HEADER.into(), String::new()],
        texts: vec![String::new(), "Got a voucher code? Redeem it here.".into()],
        offers: Vec::new(),
        offer_id: -1,
        season_currency_as_credits: false,
        front_page: items,
    };
    (node(true, 1, FRONT_PAGE_ID, "frontpage", "Front Page", Vec::new(), Vec::new()), page)
}

struct PageDef {
    id: i32,
    name: &'static str,
    title: &'static str,
    icon: i32,
    description: &'static str,
    offers: &'static [(&'static str, i32, i32)],
}

struct TabDef {
    name: &'static str,
    title: &'static str,
    icon: i32,
    pages: &'static [PageDef],
}

const TABS: &[TabDef] = &[
    TabDef {
        name: "furni",
        title: "Furni",
        icon: 1,
        pages: &[
            PageDef {
                id: 10,
                name: "norja",
                title: "Norja",
                icon: 26,
                description: "Clean lines and bold colours for the modern home.",
                offers: &[
                    ("chair_norja", 3, 0),
                    ("chair_norja*2", 3, 0),
                    ("chair_norja*4", 3, 0),
                    ("table_norja_med", 4, 0),
                    ("table_norja_med*3", 4, 0),
                    ("couch_norja", 5, 0),
                ],
            },
            PageDef {
                id: 11,
                name: "plants",
                title: "Plants",
                icon: 51,
                description: "Bring some green into your room.",
                offers: &[("plant_big_cactus", 2, 0), ("plant_yukka", 2, 0), ("plant_fruittree", 3, 0), ("plant_pineapple", 2, 0)],
            },
            PageDef {
                id: 12,
                name: "lighting",
                title: "Lighting",
                icon: 34,
                description: "Set the mood with lamps for every wall and floor.",
                offers: &[("hc_wall_lamp", 3, 0), ("wallmirror", 2, 0), ("rare_dragonlamp*8", 2500, 0)],
            },
        ],
    },
    TabDef {
        name: "bedroom",
        title: "Bedroom",
        icon: 4,
        pages: &[PageDef {
            id: 20,
            name: "beds",
            title: "Beds",
            icon: 4,
            description: "Sweet dreams are made of these.",
            offers: &[("bed_polyfon", 4, 0), ("bed_polyfon*2", 4, 0), ("bed_polyfon_one", 3, 0)],
        }],
    },
];

struct Offer {
    page: i32,
    data: CatalogOffer,
    kind: FurniType,
    wall: bool,
}

#[derive(Clone)]
pub struct DemoCatalog {
    index: Arc<CatalogIndex>,
    pages: Arc<Vec<(i32, CatalogPage)>>,
    offers: Arc<Vec<Offer>>,
    wrapping: Arc<GiftWrappingConfiguration>,
    pub credits: i32,
}

fn furni<'a>(furnidata: &'a Furnidata, class: &str) -> Option<(&'a FurniType, bool)> {
    furnidata.find_floor(class).map(|f| (f, false)).or_else(|| furnidata.find_wall(class).map(|f| (f, true)))
}

fn node(visible: bool, icon: i32, page_id: i32, name: &str, title: &str, offer_ids: Vec<i32>, children: Vec<CatalogNode>) -> CatalogNode {
    CatalogNode { visible, icon, page_id, page_name: name.into(), localization: title.into(), offer_ids, children }
}

impl DemoCatalog {
    pub fn new(furnidata: &Furnidata) -> Self {
        let mut offers = Vec::new();
        let (front, front_page) = front_page();
        let mut pages = vec![(FRONT_PAGE_ID, front_page)];
        let mut tabs = vec![front];
        for tab in TABS {
            let mut children = Vec::new();
            for def in tab.pages {
                let mut page_offers = Vec::new();
                for (i, &(class, credits, points)) in def.offers.iter().enumerate() {
                    let Some((kind, wall)) = furni(furnidata, class) else { continue };
                    let id = if kind.offer_id == NO_OFFER { def.id * 100 + i as i32 } else { kind.offer_id };
                    let data = CatalogOffer {
                        id,
                        localization: class.into(),
                        rent: false,
                        credits,
                        points,
                        points_type: if points > 0 { 5 } else { 0 },
                        silver: 0,
                        giftable: true,
                        products: vec![CatalogProduct {
                            kind: if wall { "i" } else { "s" }.into(),
                            class_id: kind.id,
                            extra: String::new(),
                            count: 1,
                            limited: None,
                        }],
                        club_level: 0,
                        bundle_allowed: true,
                        preview_image: String::new(),
                    };
                    page_offers.push(data.clone());
                    offers.push(Offer { page: def.id, data, kind: kind.clone(), wall });
                }
                let ids = page_offers.iter().map(|o| o.id).collect();
                children.push(node(true, def.icon, def.id, def.name, def.title, ids, Vec::new()));
                pages.push((
                    def.id,
                    CatalogPage {
                        page_id: def.id,
                        catalog_type: CATALOG_TYPE.into(),
                        layout: LAYOUT.into(),
                        images: vec![HEADER.into(), String::new()],
                        texts: vec![def.description.into(), def.description.into()],
                        offers: page_offers,
                        offer_id: -1,
                        season_currency_as_credits: false,
                        front_page: Vec::new(),
                    },
                ));
            }
            tabs.push(node(true, tab.icon, -1, tab.name, tab.title, Vec::new(), children));
        }
        let index =
            CatalogIndex { root: node(true, 0, -1, "root", "", Vec::new(), tabs), new_additions: false, catalog_type: CATALOG_TYPE.into() };
        let ids = |classes: &[&str]| classes.iter().filter_map(|c| furnidata.find_floor(c).map(|f| f.id)).collect();
        let wrapping = GiftWrappingConfiguration {
            enabled: true,
            price: WRAPPING_PRICE,
            stuff_types: ids(&WRAPPINGS),
            box_types: BOXES.to_vec(),
            ribbon_types: RIBBONS.to_vec(),
            default_stuff_types: ids(&DEFAULT_WRAPPINGS),
        };
        Self { index: index.into(), pages: pages.into(), offers: offers.into(), wrapping: wrapping.into(), credits: 1337 }
    }

    pub fn send_wrapping(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("GiftWrappingConfiguration", |w| self.wrapping.write(w))
    }

    pub fn send_ruleset(&self, out: &mut impl Sink) -> Result<(), String> {
        let (max_purchase_size, bundle_size, bundle_discount_size, bonus_threshold) = RULESET;
        let ruleset = BundleDiscountRuleset {
            max_purchase_size,
            bundle_size,
            bundle_discount_size,
            bonus_threshold,
            threshold_quantities: RULESET_THRESHOLDS.to_vec(),
        };
        out.send("BundleDiscountRuleset", |w| ruleset.write(w))
    }

    pub fn purchase_gift(&mut self, out: &mut impl Sink, gift: &GiftPurchase, friends: &[&str]) -> Result<(), String> {
        if !friends.iter().any(|f| f.eq_ignore_ascii_case(gift.receiver.trim())) {
            return out.send("GiftReceiverNotFound", |_| {});
        }
        let Some(offer) =
            self.offers.iter().find(|o| (o.page == gift.page_id || gift.page_id == SEARCH_PAGE) && o.data.id == gift.offer_id)
        else {
            return out.send("PurchaseError", |w| {
                w.int(0);
            });
        };
        let wrapped = gift.box_type != 0 || gift.ribbon_type != 0 || !self.wrapping.default_stuff_types.contains(&gift.stuff_type);
        let cost = offer.data.credits + if wrapped { self.wrapping.price } else { 0 };
        if cost > self.credits {
            return out.send("NotEnoughBalance", |w| NotEnoughBalance { credits: true, points: false, points_type: None }.write(w));
        }
        self.credits -= cost;
        let data = offer.data.clone();
        out.send("PurchaseOK", |w| data.write_purchased(w))?;
        self.send_balance(out)
    }

    pub fn send_index(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("CatalogIndex", |w| self.index.write(w))
    }

    pub fn send_page(&self, out: &mut impl Sink, page_id: i32, offer_id: i32) -> Result<(), String> {
        let Some((_, page)) = self.pages.iter().find(|(id, _)| *id == page_id) else { return Ok(()) };
        out.send("CatalogPage", |w| CatalogPage { offer_id, ..page.clone() }.write(w))
    }

    pub fn send_balance(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("CreditBalance", |w| {
            w.str(&format!("{}.0", self.credits));
        })
    }

    pub fn redeem(&mut self, out: &mut impl Sink, code: &str) -> Result<(), String> {
        if !code.eq_ignore_ascii_case(VOUCHER) {
            return out.send("VoucherRedeemError", |w| {
                w.str(VOUCHER_UNKNOWN);
            });
        }
        self.credits += VOUCHER_CREDITS;
        out.send("VoucherRedeemOk", |w| {
            w.str("").str("");
        })?;
        self.send_balance(out)
    }

    pub fn send_offer(&self, out: &mut impl Sink, offer_id: i32) -> Result<(), String> {
        let Some(offer) = self.offers.iter().find(|o| o.data.id == offer_id) else { return Ok(()) };
        out.send("ProductOffer", |w| offer.data.write(w))
    }

    pub fn purchase(&mut self, out: &mut impl Sink, room: &mut DemoRoom, page_id: i32, offer_id: i32, amount: i32) -> Result<(), String> {
        let Some(offer) = self.offers.iter().find(|o| (o.page == page_id || page_id == SEARCH_PAGE) && o.data.id == offer_id) else {
            return out.send("PurchaseError", |w| {
                w.int(0);
            });
        };
        let amount = amount.clamp(1, 100);
        let cost = offer.data.credits * amount;
        if cost > self.credits {
            return out.send("NotEnoughBalance", |w| NotEnoughBalance { credits: true, points: false, points_type: None }.write(w));
        }
        self.credits -= cost;
        let (kind, wall, data) = (offer.kind.clone(), offer.wall, offer.data.clone());
        room.receive(out, &kind, wall, amount as usize)?;
        out.send("PurchaseOK", |w| data.write_purchased(w))?;
        self.send_balance(out)
    }
}
