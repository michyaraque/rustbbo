use assets::gamedata::Furnidata;
use proto::messages::{CatalogNode, CatalogOffer, CatalogPage, CatalogProduct, LimitedEdition};

use super::builders_club::{addon_offers, loyalty_offers};

const CATALOG_TYPE: &str = "NORMAL";
const HEADER: &str = "catalog_header_roombuilder";
const TAB_ICON: i32 = 69;
const FIRST_PAGE: i32 = 900;
const CREDITS: i32 = 3;
const CREDITS_ONLY: i32 = 0;
const FLOOR: &str = "s";
const WALL: &str = "i";
const BADGE: &str = "b";
const BADGE_CODE: &str = "ACH_Login5";
const BOT_FIGURE: &str = "hr-3090-40.hd-180-14.ch-3030-1408.lg-3023-90.sh-905-66";
const OLD_POINTS: i32 = 2;
const NINJA_EFFECT: i32 = 108;
const COLOURED: [&str; 2] = ["chair_norja", "table_norja_med"];
const SURFACES: [(&str, [&str; 4]); 3] =
    [("wallpaper", ["101", "201", "301", "1001"]), ("floor", ["101", "102", "201", "301"]), ("landscape", ["1.1", "1.2", "2.1", "3.1"])];

struct Case {
    name: &'static str,
    title: &'static str,
    layout: &'static str,
    offers: Vec<CatalogOffer>,
}

pub struct CatalogCases {
    pub tab: CatalogNode,
    pub pages: Vec<(i32, CatalogPage)>,
}

fn product(kind: &str, class_id: i32, extra: &str, count: i32) -> CatalogProduct {
    CatalogProduct { kind: kind.into(), class_id, extra: extra.into(), count, limited: None }
}

fn badge() -> CatalogProduct {
    product(BADGE, 0, BADGE_CODE, 1)
}

fn limited(class_id: i32, series_size: i32, items_left: i32) -> CatalogProduct {
    CatalogProduct { limited: Some(LimitedEdition { series_size, items_left }), ..product(FLOOR, class_id, "", 1) }
}

fn offer(id: i32, localization: &str, products: Vec<CatalogProduct>) -> CatalogOffer {
    CatalogOffer {
        id,
        localization: localization.into(),
        rent: false,
        credits: CREDITS,
        points: CREDITS_ONLY,
        points_type: 0,
        silver: 0,
        giftable: true,
        products,
        club_level: 0,
        bundle_allowed: false,
        preview_image: String::new(),
    }
}

fn numbered(page: i32, offers: impl IntoIterator<Item = (String, Vec<CatalogProduct>)>) -> Vec<CatalogOffer> {
    offers.into_iter().enumerate().map(|(i, (name, products))| offer(page * 100 + i as i32, &name, products)).collect()
}

fn product_kinds(furnidata: &Furnidata, page: i32) -> Vec<CatalogOffer> {
    let floor = |class: &str| furnidata.find_floor(class).map_or(0, |f| f.id);
    let wall = |class: &str| furnidata.find_wall(class).map_or(0, |f| f.id);
    let (chair, table) = (floor("chair_norja"), floor("table_norja_med"));
    let cases = [
        ("chair_norja", vec![product(FLOOR, chair, "", 1)]),
        ("avatar_effect", vec![product("e", 101, "", 1)]),
        ("poster 5", vec![product(WALL, wall("poster"), "5", 1)]),
        ("chair_with_badge", vec![badge(), product(FLOOR, chair, "", 1)]),
        ("lone_badge", vec![badge()]),
        ("rentable_bot", vec![product("r", 0, BOT_FIGURE, 1)]),
        ("chat_style", vec![product("chat_style", 0, "3", 1)]),
        ("habbicon", vec![product("habbicon", 0, "102", 1)]),
        ("club_month", vec![product("h", 0, "", 1)]),
        ("deal01", vec![product(FLOOR, chair, "", 2), product(FLOOR, table, "", 1)]),
        ("five_chairs", vec![product(FLOOR, chair, "", 5)]),
        ("limited_chair", vec![limited(chair, 500, 20)]),
        ("sold_out_chair", vec![limited(chair, 500, 0)]),
        ("ninja_chair", vec![product(FLOOR, chair, "", 1), product("e", NINJA_EFFECT, "", 1)]),
        ("empty_offer", Vec::new()),
    ];
    numbered(page, cases.map(|(name, products)| (name.to_string(), products)))
}

fn old_points(furnidata: &Furnidata, page: i32) -> Vec<CatalogOffer> {
    let mut offers = floor(furnidata, page, &["chair_norja"]);
    offers.iter_mut().for_each(|offer| (offer.points, offer.points_type) = (4, OLD_POINTS));
    offers
}

fn for_silver(furnidata: &Furnidata, page: i32) -> Vec<CatalogOffer> {
    let mut offers = floor(furnidata, page, &["chair_norja", "table_norja_med"]);
    offers.iter_mut().zip([25, 140]).for_each(|(offer, silver)| (offer.credits, offer.silver) = (0, silver));
    offers
}

fn coloured(furnidata: &Furnidata, page: i32) -> Vec<CatalogOffer> {
    let classes = COLOURED.iter().flat_map(|base| (1..=9).map(move |colour| format!("{base}*{colour}")));
    let found = classes.filter_map(|class| {
        let id = furnidata.find_floor(&class)?.id;
        Some((class, vec![product(FLOOR, id, "", 1)]))
    });
    numbered(page, found)
}

fn surfaces(furnidata: &Furnidata, page: i32) -> Vec<CatalogOffer> {
    let found = SURFACES.iter().flat_map(|(class, patterns)| {
        let id = furnidata.find_wall(class).map(|f| f.id);
        patterns.iter().filter_map(move |pattern| Some((format!("{class}_{pattern}"), vec![product(WALL, id?, pattern, 1)])))
    });
    numbered(page, found)
}

fn songs(furnidata: &Furnidata, page: i32) -> Vec<CatalogOffer> {
    let disk = furnidata.find_floor(super::music::SONG_DISK).map_or(0, |f| f.id);
    numbered(page, super::music::disks().map(|(name, extra)| (name.to_string(), vec![product(FLOOR, disk, &extra, 1)])))
}

fn floor(furnidata: &Furnidata, page: i32, classes: &[&str]) -> Vec<CatalogOffer> {
    let found = classes.iter().filter_map(|class| Some((class.to_string(), vec![product(FLOOR, furnidata.find_floor(class)?.id, "", 1)])));
    numbered(page, found)
}

fn pet(page: i32, type_id: i32) -> Vec<CatalogOffer> {
    numbered(page, [(format!("a0 pet{type_id}"), vec![product("p", type_id, &type_id.to_string(), 1), badge()])])
}

fn pet_parts(furnidata: &Furnidata, page: i32) -> Vec<CatalogOffer> {
    let found = PET_PRODUCTS.into_iter().flat_map(|category| {
        furnidata.types().filter(move |(kind, wall)| !wall && kind.special_type == category).take(3).map(|(kind, _)| kind)
    });
    numbered(page, found.map(|kind| (kind.classname.to_string(), vec![product(FLOOR, kind.id, "", 1)])))
}

const PET_PRODUCTS: [i32; 4] = [13, 14, 15, 16];
const GUILD_FURNI: [&str; 4] = ["gld_pennant", "gld_gate", "gld_badgewall_tall", "gld_wall_tall"];
const BADGE_FURNI: [&str; 1] = ["badge_display"];

impl CatalogCases {
    pub fn new(furnidata: &Furnidata) -> Self {
        let cases = [
            Case { name: "case_products", title: "Product kinds", layout: "default_3x3", offers: product_kinds(furnidata, FIRST_PAGE) },
            Case {
                name: "case_colours",
                title: "Colour groups",
                layout: "default_3x3_color_grouping",
                offers: coloured(furnidata, FIRST_PAGE + 1),
            },
            Case { name: "case_spaces", title: "Spaces", layout: "spaces_new", offers: surfaces(furnidata, FIRST_PAGE + 2) },
            Case { name: "case_pets", title: "Pets", layout: "pets", offers: pet(FIRST_PAGE + 3, 0) },
            Case { name: "case_unknown", title: "Unknown layout", layout: "camera1", offers: product_kinds(furnidata, FIRST_PAGE + 4) },
            Case { name: "trax_songs", title: "Song disks", layout: "soundmachine", offers: songs(furnidata, FIRST_PAGE + 5) },
            Case { name: "case_guild_furni", title: "Group furni", layout: "guild_custom_furni", offers: floor(furnidata, FIRST_PAGE + 6, &GUILD_FURNI) },
            Case { name: "case_forum", title: "Group forum", layout: "guild_forum", offers: floor(furnidata, FIRST_PAGE + 7, &GUILD_FURNI[..1]) },
            Case { name: "case_badges", title: "Badge display", layout: "badge_display", offers: floor(furnidata, FIRST_PAGE + 8, &BADGE_FURNI) },
            Case { name: "case_horse", title: "Horse", layout: "pets", offers: pet(FIRST_PAGE + 9, 15) },
            Case { name: "case_lizard", title: "Modern pet", layout: "pets", offers: pet(FIRST_PAGE + 10, 9) },
            Case { name: "case_pet_parts", title: "Pet looks", layout: "petcustomization", offers: pet_parts(furnidata, FIRST_PAGE + 11) },
            Case { name: "case_recycler", title: "Recycler", layout: "recycler", offers: Vec::new() },
            Case { name: "case_prizes", title: "Recycler prizes", layout: "recycler_prizes", offers: Vec::new() },
            Case { name: "case_points", title: "Old points", layout: "default_3x3", offers: old_points(furnidata, FIRST_PAGE + 14) },
            Case { name: "case_builders", title: "Builders Club", layout: "builders_club_frontpage", offers: Vec::new() },
            Case { name: "case_builders_loyalty", title: "Builders for diamonds", layout: "builders_club_loyalty", offers: loyalty_offers() },
            Case { name: "case_builders_addons", title: "Builders add-ons", layout: "builders_club_addons", offers: addon_offers() },
            Case { name: "case_silver", title: "Silver", layout: "default_3x3", offers: for_silver(furnidata, FIRST_PAGE + 18) },
        ];
        let (mut children, mut pages) = (Vec::new(), Vec::new());
        for (page_id, case) in (FIRST_PAGE..).zip(cases) {
            children.push(CatalogNode {
                visible: true,
                icon: TAB_ICON,
                page_id,
                page_name: case.name.into(),
                localization: case.title.into(),
                offer_ids: case.offers.iter().map(|o| o.id).collect(),
                children: Vec::new(),
            });
            let page = CatalogPage {
                page_id,
                catalog_type: CATALOG_TYPE.into(),
                layout: case.layout.into(),
                images: vec![HEADER.into()],
                texts: [case.title, "Pick <font color=\"#bd2e00\">something</font> from the list. A <b>long description</b> wraps and <font color=\"#00813e\">keeps the colour of every word</font> on the next line.", "Today only: everything here is special.", "Name"].map(String::from).into(),
                offers: case.offers,
                offer_id: -1,
                season_currency_as_credits: false,
                front_page: Vec::new(),
            };
            pages.push((page_id, page));
        }
        let tab = CatalogNode {
            visible: true,
            icon: TAB_ICON,
            page_id: -1,
            page_name: "cases".into(),
            localization: "Cases".into(),
            offer_ids: Vec::new(),
            children,
        };
        Self { tab, pages }
    }
}
