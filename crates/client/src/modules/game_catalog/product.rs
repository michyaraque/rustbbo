use assets::gamedata::{FurniType, Furnidata, Gamedata};
use assets::products::Products;
use proto::messages::{CatalogOffer, CatalogProduct};

use super::mode::CatalogType;
use crate::host::{Alert, AlertKind, Event};

const CATALOGUE_URL: &str = "image.library.catalogue.url";
const CATALOGUE_FALLBACK: &str = "${image.library.url}catalogue/";
pub const FLOOR: &str = "s";
pub const WALL: &str = "i";
pub const EFFECT: &str = "e";
pub const CLUB: &str = "h";
pub const BADGE: &str = "b";
pub const BOT: &str = "r";
pub const CHAT_STYLE: &str = "chat_style";
pub const HABBICON: &str = "habbicon";
const POSTER: &str = "poster";
const NINJA_EFFECT: i32 = 108;
const BUILDERS_CLUB_CODES: [&str; 2] = ["builders_club", "loyalty_bc"];
const STORAGE_SETS: [(&str, &str); 2] = [("wf_storage_furni_bd", "wf_storage_furni1"), ("wf_storage_coins_bd", "wf_storage_coins2")];
const STORAGE_SET_COUNT: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pricing {
    Unknown,
    Single,
    Multi,
    Bundle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BundledExtra<'offer> {
    Product(&'offer CatalogProduct),
    NinjaEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addon {
    Badge,
    NinjaEffect,
}

pub fn catalogue_url(gamedata: &Gamedata) -> String {
    gamedata.variables.get(CATALOGUE_URL).filter(|u| !u.is_empty()).unwrap_or_else(|| CATALOGUE_FALLBACK.to_string())
}

pub fn alert(kind: AlertKind, title: impl Into<String>, summary: impl Into<String>) -> Event {
    Event::Alert(Alert { kind, title: title.into(), summary: summary.into() })
}

pub fn is_badge(product: &CatalogProduct) -> bool {
    product.kind == BADGE
}

fn is_ninja_effect(product: &CatalogProduct) -> bool {
    product.kind == EFFECT && product.class_id == NINJA_EFFECT
}

fn is_addon(product: &CatalogProduct) -> bool {
    is_badge(product) || is_ninja_effect(product) || product.kind == CHAT_STYLE
}

pub fn is_chat_style(offer: &CatalogOffer) -> bool {
    is_single_chat_style(&offer.products)
}

fn is_single_chat_style(products: &[CatalogProduct]) -> bool {
    match products {
        [only] => only.kind == CHAT_STYLE,
        [a, b] => (a.kind == CHAT_STYLE && is_badge(b)) || (is_badge(a) && b.kind == CHAT_STYLE),
        _ => false,
    }
}

pub fn pricing(offer: &CatalogOffer) -> Pricing {
    let products = offer.products.as_slice();
    if is_single_chat_style(products) {
        return Pricing::Single;
    }
    let mut main = products.iter().filter(|p| products.len() == 1 || !is_addon(p));
    match (main.next(), main.next()) {
        (Some(product), None) if product.count == 1 => Pricing::Single,
        (Some(_), None) => Pricing::Multi,
        (Some(_), Some(_)) => Pricing::Bundle,
        (None, _) => Pricing::Unknown,
    }
}

pub fn main_product(offer: &CatalogOffer) -> Option<&CatalogProduct> {
    match offer.products.as_slice() {
        [only] => Some(only),
        [first, second] if is_badge(first) => Some(second),
        [first, second] if is_badge(second) => Some(first),
        products => products.iter().find(|p| !is_addon(p)),
    }
}

pub fn addon(offer: &CatalogOffer) -> Option<Addon> {
    match bundled_extra(offer)? {
        _ if offer.products.len() < 2 => None,
        BundledExtra::Product(_) => Some(Addon::Badge),
        BundledExtra::NinjaEffect => Some(Addon::NinjaEffect),
    }
}

pub fn bundled_extra(offer: &CatalogOffer) -> Option<BundledExtra<'_>> {
    let products = offer.products.as_slice();
    let single_style = is_single_chat_style(products);
    let extra = products.iter().find(|p| is_badge(p) || (!single_style && p.kind == CHAT_STYLE));
    match extra.filter(|p| !p.extra.is_empty()) {
        Some(product) => Some(BundledExtra::Product(product)),
        None => (products.len() == 2 && products.iter().any(is_ninja_effect)).then_some(BundledExtra::NinjaEffect),
    }
}

pub fn is_listed(offer: &CatalogOffer, mode: CatalogType) -> bool {
    let sold = !offer.products.is_empty() || BUILDERS_CLUB_CODES.iter().any(|code| offer.localization.starts_with(code));
    sold && (mode == CatalogType::Normal || !matches!(pricing(offer), Pricing::Bundle | Pricing::Multi))
}

pub fn count_storage_sets(offer: &mut CatalogOffer, furnidata: &Furnidata) {
    let Some((_, class)) = STORAGE_SETS.iter().find(|(code, _)| *code == offer.localization) else { return };
    for product in &mut offer.products {
        if product_furni(furnidata, product).is_some_and(|f| &*f.classname == *class) {
            product.count = STORAGE_SET_COUNT;
        }
    }
}

pub fn is_wall(offer: &CatalogOffer) -> bool {
    main_product(offer).is_some_and(|p| p.kind == WALL)
}

pub fn furni_of<'a>(gamedata: &'a Gamedata, offer: &CatalogOffer) -> Option<&'a FurniType> {
    product_furni(&gamedata.furnidata, main_product(offer)?)
}

pub fn product_furni<'a>(furnidata: &'a Furnidata, product: &CatalogProduct) -> Option<&'a FurniType> {
    match product.kind.as_str() {
        FLOOR => furnidata.floor(product.class_id),
        WALL => furnidata.wall(product.class_id),
        _ => None,
    }
}

pub fn product_name(furni: Option<&FurniType>, offer: &CatalogOffer) -> String {
    furni.map(|f| f.name.to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| offer.localization.clone())
}

pub fn offer_name(gamedata: &Gamedata, products: &Products, offer: &CatalogOffer) -> String {
    let named = |furni: &&FurniType| !furni.name.is_empty() && &*furni.classname != POSTER;
    let furni = furni_of(gamedata, offer).filter(named).filter(|_| pricing(offer) == Pricing::Single);
    match (furni, products.name(&offer.localization)) {
        (Some(furni), _) => furni.name.to_string(),
        (None, Some(name)) => name.to_string(),
        (None, None) => gamedata.texts.get(&offer.localization).unwrap_or_else(|| product_name(furni_of(gamedata, offer), offer)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(kind: &str, class_id: i32, count: i32) -> CatalogProduct {
        CatalogProduct { kind: kind.into(), class_id, extra: "x".into(), count, limited: None }
    }

    fn offer(localization: &str, products: Vec<CatalogProduct>) -> CatalogOffer {
        CatalogOffer {
            id: 1,
            localization: localization.into(),
            rent: false,
            credits: 1,
            points: 0,
            points_type: 0,
            silver: 0,
            giftable: false,
            products,
            club_level: 0,
            bundle_allowed: false,
            preview_image: String::new(),
        }
    }

    fn main_kind(offer: &CatalogOffer) -> Option<(&str, i32)> {
        main_product(offer).map(|p| (p.kind.as_str(), p.class_id))
    }

    #[test]
    fn addons_never_stand_for_the_offer() {
        let furni = || product(FLOOR, 7, 1);
        let badged = offer("a", vec![product(BADGE, 0, 1), furni()]);
        assert_eq!((main_kind(&badged), pricing(&badged), addon(&badged)), (Some((FLOOR, 7)), Pricing::Single, Some(Addon::Badge)));
        let ninja = offer("a", vec![product(EFFECT, NINJA_EFFECT, 1), furni()]);
        assert_eq!((main_kind(&ninja), pricing(&ninja), addon(&ninja)), (Some((FLOOR, 7)), Pricing::Single, Some(Addon::NinjaEffect)));
        assert_eq!(bundled_extra(&ninja), Some(BundledExtra::NinjaEffect));
        let lone = offer("a", vec![product(BADGE, 0, 1)]);
        assert_eq!((bundled_extra(&lone), addon(&lone)), (Some(BundledExtra::Product(&lone.products[0])), None));
        let effect = offer("a", vec![product(EFFECT, 101, 1)]);
        assert_eq!((main_kind(&effect), pricing(&effect), addon(&effect)), (Some((EFFECT, 101)), Pricing::Single, None));
        let style = offer("a", vec![product(BADGE, 0, 1), product(CHAT_STYLE, 0, 1)]);
        assert_eq!((main_kind(&style), pricing(&style)), (Some((CHAT_STYLE, 0)), Pricing::Single));
    }

    #[test]
    fn several_products_are_a_bundle_and_several_copies_a_multi() {
        let bundle = offer("deal01", vec![product(FLOOR, 7, 1), product(WALL, 8, 1), product(BADGE, 0, 1)]);
        assert_eq!(pricing(&bundle), Pricing::Bundle);
        let copies = offer("a", vec![product(FLOOR, 7, 5)]);
        assert_eq!(pricing(&copies), Pricing::Multi);
        assert_eq!(pricing(&offer("a", vec![product(BADGE, 0, 1), product(BADGE, 0, 1)])), Pricing::Unknown);
        for (listed, mode) in [(true, CatalogType::Normal), (false, CatalogType::Builder)] {
            assert_eq!((is_listed(&bundle, mode), is_listed(&copies, mode)), (listed, listed));
        }
    }

    #[test]
    fn offers_without_products_are_dropped_unless_they_sell_builders_club() {
        assert!(!is_listed(&offer("chair", Vec::new()), CatalogType::Normal));
        assert!(is_listed(&offer("builders_club_days", Vec::new()), CatalogType::Normal));
        assert!(is_listed(&offer("loyalty_bc_days", Vec::new()), CatalogType::Builder));
    }

    #[test]
    fn only_furni_products_are_looked_up_in_the_furnidata() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":5,"classname":"wf_storage_furni1"}]},"wallitemtypes":{"furnitype":[{"id":5,"classname":"lamp"}]}}"#,
        )
        .unwrap();
        let class = |kind: &str| product_furni(&furnidata, &product(kind, 5, 1)).map(|f| f.classname.to_string());
        assert_eq!((class(FLOOR).as_deref(), class(WALL).as_deref()), (Some("wf_storage_furni1"), Some("lamp")));
        for kind in [EFFECT, CLUB, BADGE, BOT, CHAT_STYLE, HABBICON, "p"] {
            assert_eq!(class(kind), None, "{kind}");
        }
        let mut set = offer("wf_storage_furni_bd", vec![product(FLOOR, 5, 1)]);
        count_storage_sets(&mut set, &furnidata);
        assert_eq!(set.products[0].count, STORAGE_SET_COUNT);
    }
}
