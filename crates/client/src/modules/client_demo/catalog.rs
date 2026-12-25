use std::sync::Arc;

use assets::gamedata::{FurniType, Furnidata, NO_OFFER};
use proto::messages::{
    BundleDiscountRuleset, CatalogIndex, CatalogNode, CatalogOffer, CatalogPage, CatalogProduct, FrontPageItem, FrontPageTarget,
    GiftPurchase, GiftWrappingConfiguration, NotEnoughBalance,
};

use super::room::{DemoRoom, Sink};

pub const SILENCE: &str = "demo.shop.silence";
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
    layout: &'static str,
    texts: &'static [&'static str],
    images: &'static [&'static str],
    bundle: Option<(&'static str, i32)>,
    names: &'static [&'static str],
}

const PLAIN: PageDef = PageDef {
    id: 0,
    name: "",
    title: "",
    icon: 0,
    description: "",
    offers: &[],
    layout: LAYOUT,
    texts: &[],
    images: &[],
    bundle: None,
    names: &[],
};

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
                ..PLAIN
            },
            PageDef {
                id: 13,
                name: "gift_shop",
                title: "Gift Shop",
                icon: 9,
                description: "Something small for someone special.",
                offers: &[("chair_norja*4", 3, 0), ("plant_yukka", 2, 0)],
                ..PLAIN
            },
            PageDef {
                id: 11,
                name: "plants",
                title: "Plants",
                icon: 51,
                description: "Bring some green into your room.",
                offers: &[("plant_big_cactus", 2, 0), ("plant_yukka", 2, 0), ("plant_fruittree", 3, 0), ("plant_pineapple", 2, 0)],
                ..PLAIN
            },
            PageDef {
                id: 12,
                name: "lighting",
                title: "Lighting",
                icon: 34,
                description: "Set the mood with lamps for every wall and floor.",
                offers: &[("hc_wall_lamp", 3, 0), ("wallmirror", 2, 0), ("rare_dragonlamp*8", 2500, 0)],
                ..PLAIN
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
            ..PLAIN
        }],
    },
    TabDef { name: "extras", title: "Extras", icon: 69, pages: EXTRAS },
    TabDef {
        name: "marketplace",
        title: "Marketplace",
        icon: 70,
        pages: &[
            PageDef {
                id: 40,
                name: "marketplace_offers",
                title: "Marketplace",
                icon: 70,
                description: "Buy and sell furni with other users.",
                layout: "marketplace",
                ..PLAIN
            },
            PageDef {
                id: 41,
                name: "marketplace_my_sales",
                title: "My public offers",
                icon: 69,
                description: "Your offers in the marketplace.",
                layout: "marketplace_own_items",
                ..PLAIN
            },
        ],
    },
];

const EXTRAS: &[PageDef] = &[
    PageDef {
        id: 35,
        name: "groups_info",
        title: "Groups",
        icon: 69,
        layout: "guild_frontpage",
        texts: &["Start your own group", "Pick a name, design a badge and invite your friends to your group's home room."],
        ..PLAIN
    },
    PageDef {
        id: 30,
        name: "duckets_info",
        title: "Duckets",
        icon: 69,
        layout: "info_duckets",
        texts: &["<b>Duckets</b> are earned by playing every day.<br><br>Spend them on effects, badges and special furni."],
        ..PLAIN
    },
    PageDef {
        id: 31,
        name: "rentables_info",
        title: "Rentables",
        icon: 70,
        layout: "info_rentables",
        texts: &[
            "Rent furni for a while.",
            "Pick something to rent.",
            "Place it in your room.",
            "Enjoy it until the time runs out.",
            "Extend the rent whenever you like.",
            "Or buy it to keep it forever.",
        ],
        ..PLAIN
    },
    PageDef {
        id: 32,
        name: "pet_info",
        title: "Pet care",
        icon: 8,
        layout: "pets2",
        texts: &[
            "Everything about looking after your pet.",
            "<b>Happy pets</b>",
            "Feed your pet, give it water and play with it every day.<br>A happy pet learns new tricks.",
            "Pets get tired too. Give them a bed and let them sleep.",
        ],
        images: &[HEADER, "catalog_monkey_teaser"],
        ..PLAIN
    },
    PageDef {
        id: 33,
        name: "norja_bundle",
        title: "Norja bundle",
        icon: 26,
        layout: "single_bundle",
        texts: &[
            "Everything you need for a Norja room.",
            "<b>The complete Norja set</b><br>Three pieces in one box, cheaper than buying them one by one.",
            "<b>Inside the box:</b>",
            "Only available for a short time!",
        ],
        images: &[HEADER, "catalog_monkey_teaser", "ctlg_furnimatic_image"],
        offers: &[("chair_norja", 1, 0), ("chair_norja", 1, 0), ("table_norja_med", 1, 0), ("couch_norja", 1, 0)],
        bundle: Some(("norja_bundle", 10)),
        ..PLAIN
    },
    PageDef {
        id: 34,
        name: "trophies",
        title: "Trophies",
        icon: 71,
        layout: "trophies",
        texts: &["Reward your friends with a trophy and write your own message on it.", "Your inscription:"],
        offers: &[
            ("prizetrophy*1", 15, 0),
            ("prizetrophy*2", 10, 0),
            ("prizetrophy*3", 5, 0),
            ("prizetrophy2*1", 15, 0),
            ("prizetrophy2*2", 10, 0),
            ("prizetrophy2*3", 5, 0),
            ("prizetrophy3*1", 15, 0),
            ("prizetrophy3*2", 10, 0),
            ("prizetrophy3*3", 5, 0),
        ],
        names: &[
            "trophy_classic_g",
            "trophy_classic_s",
            "trophy_classic_b",
            "trophy_duck_g",
            "trophy_duck_s",
            "trophy_duck_b",
            "trophy_globe_g",
            "trophy_globe_s",
            "trophy_globe_b",
        ],
        ..PLAIN
    },
];

const CLUB_ONLY: [(&str, i32); 2] = [("plant_yukka", 1), ("plant_fruittree", 2)];
const ROOM_AD_BADGE: &str = "ACH_Login5";
const ROOM_AD_OFFER: (i32, i32) = (39, 3501);

struct Item {
    kind: FurniType,
    wall: bool,
    count: i32,
}

impl Item {
    fn product(&self) -> CatalogProduct {
        CatalogProduct {
            kind: if self.wall { "i" } else { "s" }.into(),
            class_id: self.kind.id,
            extra: String::new(),
            count: self.count,
            limited: None,
        }
    }
}

fn offer(id: i32, localization: &str, (credits, points): (i32, i32), products: Vec<CatalogProduct>) -> CatalogOffer {
    CatalogOffer {
        id,
        localization: localization.into(),
        rent: false,
        credits,
        points,
        points_type: if points > 0 { 5 } else { 0 },
        silver: 0,
        giftable: true,
        products,
        club_level: 0,
        bundle_allowed: true,
        preview_image: String::new(),
    }
}

struct Offer {
    page: i32,
    data: CatalogOffer,
    items: Vec<Item>,
}

#[derive(Clone)]
pub struct DemoCatalog {
    index: Arc<CatalogIndex>,
    pages: Arc<Vec<(i32, CatalogPage)>>,
    offers: Arc<Vec<Offer>>,
    wrapping: Arc<GiftWrappingConfiguration>,
    pub credits: i32,
    pub builders: super::builders_club::DemoBuildersClub,
    pub club: super::club::DemoClub,
    pub raffle: super::raffle::DemoRaffle,
}

fn furni<'a>(furnidata: &'a Furnidata, class: &str) -> Option<(&'a FurniType, bool)> {
    furnidata.find_floor(class).map(|f| (f, false)).or_else(|| furnidata.find_wall(class).map(|f| (f, true)))
}

fn node(visible: bool, icon: i32, page_id: i32, name: &str, title: &str, offer_ids: Vec<i32>, children: Vec<CatalogNode>) -> CatalogNode {
    CatalogNode { visible, icon, page_id, page_name: name.into(), localization: title.into(), offer_ids, children }
}

impl DemoCatalog {
    pub fn new(furnidata: &Furnidata, try_page: &str) -> Self {
        let mut offers = Vec::new();
        let (front, front_page) = front_page();
        let mut pages = vec![(FRONT_PAGE_ID, front_page)];
        let mut tabs = vec![front];
        for tab in TABS {
            let mut children = Vec::new();
            for def in tab.pages {
                let mut page_offers = Vec::new();
                let mut add = |data: CatalogOffer, items: Vec<Item>| {
                    page_offers.push(data.clone());
                    offers.push(Offer { page: def.id, data, items });
                };
                match def.bundle {
                    Some((localization, credits)) => {
                        let mut items: Vec<Item> = Vec::new();
                        for &(class, _, _) in def.offers {
                            let Some((kind, wall)) = furni(furnidata, class) else { continue };
                            match items.iter_mut().find(|i| i.kind.id == kind.id) {
                                Some(item) => item.count += 1,
                                None => items.push(Item { kind: kind.clone(), wall, count: 1 }),
                            }
                        }
                        let products = items.iter().map(Item::product).collect();
                        add(offer(def.id * 100, localization, (credits, 0), products), items);
                    }
                    None => {
                        for (i, &(class, credits, points)) in def.offers.iter().enumerate() {
                            let Some((kind, wall)) = furni(furnidata, class) else { continue };
                            let id = if kind.offer_id == NO_OFFER { def.id * 100 + i as i32 } else { kind.offer_id };
                            let item = Item { kind: kind.clone(), wall, count: 1 };
                            let name = def.names.get(i).copied().unwrap_or(class);
                            let club_level = CLUB_ONLY.iter().find(|(c, _)| *c == class).map_or(0, |(_, level)| *level);
                            add(CatalogOffer { club_level, ..offer(id, name, (credits, points), vec![item.product()]) }, vec![item]);
                        }
                    }
                }
                let ids = page_offers.iter().map(|o| o.id).collect();
                children.push(node(true, def.icon, def.id, def.name, def.title, ids, Vec::new()));
                pages.push((
                    def.id,
                    CatalogPage {
                        page_id: def.id,
                        catalog_type: CATALOG_TYPE.into(),
                        layout: def.layout.into(),
                        images: if def.images.is_empty() {
                            vec![HEADER.into(), String::new()]
                        } else {
                            def.images.iter().map(|&i| i.into()).collect()
                        },
                        texts: if def.texts.is_empty() {
                            vec![def.description.into(), def.description.into()]
                        } else {
                            def.texts.iter().map(|&t| t.into()).collect()
                        },
                        offers: page_offers,
                        offer_id: -1,
                        season_currency_as_credits: false,
                        front_page: Vec::new(),
                    },
                ));
            }
            if tabs.len() == 1 {
                let (page_id, offer_id) = ROOM_AD_OFFER;
                children.push(node(true, 1, page_id, "room_ad", "Promote a room", vec![offer_id], Vec::new()));
                let badge = CatalogProduct { kind: "b".into(), class_id: 0, extra: ROOM_AD_BADGE.into(), count: 1, limited: None };
                let ad = offer(offer_id, "room_ad_plus_badge", (5, 0), vec![badge]);
                offers.push(Offer { page: page_id, data: ad.clone(), items: Vec::new() });
                pages.push((
                    page_id,
                    CatalogPage {
                        page_id,
                        catalog_type: CATALOG_TYPE.into(),
                        layout: "roomads".into(),
                        images: vec![HEADER.into()],
                        texts: vec!["Tell everyone about the event in your room.".into()],
                        offers: vec![ad],
                        offer_id: -1,
                        season_currency_as_credits: false,
                        front_page: Vec::new(),
                    },
                ));
            }
            tabs.push(node(true, tab.icon, -1, tab.name, tab.title, Vec::new(), children));
        }
        tabs.push(super::club::tab());
        pages.extend(super::club::pages());
        let cases = super::catalog_cases::CatalogCases::new(furnidata);
        tabs.push(cases.tab);
        let clothing = super::catalog_clothing::ClothingShop::new(furnidata);
        tabs.push(clothing.tab);
        offers.extend(clothing.page.offers.iter().map(|data| Offer { page: clothing.page_id, data: data.clone(), items: Vec::new() }));
        pages.push((clothing.page_id, clothing.page));
        pages.extend(cases.pages);
        offers.extend(super::club::offers().into_iter().map(|(page, data)| Offer { page, data, items: Vec::new() }));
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
        Self { index: index.into(), pages: pages.into(), offers: offers.into(), wrapping: wrapping.into(),
            credits: 1337,
            builders: super::builders_club::DemoBuildersClub::new(furnidata, try_page),
            club: super::club::DemoClub::new(furnidata, ""),
            raffle: super::raffle::DemoRaffle::default(),
        }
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

    fn limited_offer(&self, offer_id: i32) -> Option<String> {
        let offer = self.pages.iter().flat_map(|(_, page)| &page.offers).find(|offer| offer.id == offer_id)?;
        offer.products.iter().any(|product| product.limited.is_some()).then(|| offer.localization.clone())
    }

    pub fn purchase(&mut self, out: &mut impl Sink, room: &mut DemoRoom, page_id: i32, offer_id: i32, amount: i32) -> Result<(), String> {
        if let Some(class_name) = self.limited_offer(offer_id) {
            return self.raffle.enter(out, &class_name);
        }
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
        let data = offer.data.clone();
        let items: Vec<(FurniType, bool, usize)> =
            offer.items.iter().map(|i| (i.kind.clone(), i.wall, (amount * i.count) as usize)).collect();
        let owned = room.stock.len();
        for (kind, wall, count) in &items {
            room.receive(out, kind, *wall, *count)?;
        }
        room.announce_new(out, owned)?;
        out.send("PurchaseOK", |w| data.write_purchased(w))?;
        if let Some(months) = super::club::months(offer_id) {
            self.club.extend(out, months)?;
        }
        self.send_balance(out)
    }
}
