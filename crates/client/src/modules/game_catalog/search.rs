use assets::gamedata::{FurniType, Furnidata, NO_OFFER, base_class};
use assets::products::Products;
use proto::messages::{CatalogOffer, CatalogPage, CatalogProduct};

use super::tree::Navigation;
use crate::content::localization::Params;
use crate::search::fuzzy::{Match, Query};

pub const SEARCH_PAGE: i32 = -12345678;
pub const MIN_TYPED: usize = 3;
const MAX_RESULTS: usize = 400;
const EXCLUDED_PREFIX: &str = "bc_";
const LAYOUT: &str = "default_3x3";
const IMAGES: [&str; 2] = ["catalog_header_roombuilder", "credits_v3_teaser"];
const RESULTS_TEXT: &str = "${catalog.search.results}";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub offer_id: i32,
    pub class_id: i32,
    pub class: String,
    pub wall: bool,
    pub rent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchStep {
    Idle,
    Search(String),
    Clear,
}

#[derive(Default)]
pub struct SearchBox {
    pub query: String,
    pub previous_page: Option<i32>,
    typed: Option<String>,
    count: usize,
    needle: String,
    requested: Vec<i32>,
    resolved: Vec<i32>,
}

impl SearchBox {
    pub fn observe(&mut self, typed: Option<&str>) -> SearchStep {
        let Some(text) = typed else {
            self.typed = None;
            return SearchStep::Idle;
        };
        if self.typed.as_deref() == Some(text) {
            return SearchStep::Idle;
        }
        let first = self.typed.is_none();
        self.typed = Some(text.to_string());
        if first && text == self.query {
            return SearchStep::Idle;
        }
        self.query = text.to_string();
        match text.chars().count() {
            0 => SearchStep::Clear,
            n if n >= MIN_TYPED => SearchStep::Search(text.to_string()),
            _ => SearchStep::Idle,
        }
    }

    pub fn submit(&mut self, text: &str) -> SearchStep {
        self.query = text.to_string();
        if text.is_empty() { SearchStep::Idle } else { SearchStep::Search(text.to_string()) }
    }

    pub fn reset(&mut self) {
        self.query.clear();
        self.typed = Some(String::new());
    }

    pub fn found(&mut self, count: usize, needle: &str) {
        (self.count, self.needle) = (count, needle.to_string());
        self.requested.clear();
        self.resolved.clear();
    }

    pub fn describe(&self, template: &str) -> String {
        template.fill_param("count", &self.count.to_string()).fill_param("needle", &self.needle)
    }

    pub fn request(&mut self, offer_id: i32) -> bool {
        if self.requested.contains(&offer_id) {
            return false;
        }
        self.requested.push(offer_id);
        true
    }

    pub fn resolve(&mut self, offer_id: i32) {
        if !self.resolved.contains(&offer_id) {
            self.resolved.push(offer_id);
        }
    }

    pub fn is_resolved(&self, offer_id: i32) -> bool {
        self.resolved.contains(&offer_id)
    }
}

#[derive(Default)]
pub struct Results {
    pub hits: Vec<Hit>,
    pub pages: Vec<i32>,
    pub lines: Vec<String>,
}

impl Results {
    fn is_empty(&self) -> bool {
        self.hits.is_empty() && self.pages.is_empty() && self.lines.is_empty()
    }
}

pub fn search(furnidata: &Furnidata, products: &Products, navigation: &Navigation, query: &mut Query, builder: bool) -> Results {
    let listed = |f: &FurniType| if builder { f.builders_club } else { !f.excluded_dynamic };
    let mut types: Vec<_> = furnidata
        .types()
        .filter(|(f, _)| listed(f))
        .filter_map(|(f, wall)| {
            let names = [Some(&*f.name), products.name(base_class(&f.classname))];
            Some((names.into_iter().flatten().filter_map(|name| query.find(name)).min()?, wall, f))
        })
        .collect();
    types.sort_by_key(|&(found, wall, f)| (found, wall, f.id));
    let (close, misspelt) = types.split_at(types.partition_point(|(found, ..)| *found != Match::Typo));
    let mut results = Results::default();
    collect(&mut results, close, navigation, builder);
    if results.is_empty() {
        collect(&mut results, misspelt, navigation, builder);
    }
    results
}

fn collect(results: &mut Results, types: &[(Match, bool, &FurniType)], navigation: &Navigation, builder: bool) {
    for &(_, wall, furni) in types {
        let found = if builder {
            (furni.bc_offer_id != NO_OFFER && navigation.has_visible_offer(furni.bc_offer_id)).then_some((furni.bc_offer_id, false))
        } else if furni.offer_id != NO_OFFER && navigation.has_visible_offer(furni.offer_id) {
            Some((furni.offer_id, false))
        } else if furni.rent_offer_id != NO_OFFER && navigation.has_visible_offer(furni.rent_offer_id) {
            Some((furni.rent_offer_id, true))
        } else {
            None
        };
        let Some((offer_id, rent)) = found else {
            let line = furni.furniline.to_lowercase();
            if builder && !line.is_empty() && !results.lines.contains(&line) {
                results.lines.push(line);
            }
            continue;
        };
        navigation.pages_with_offer(offer_id, &mut results.pages);
        if furni.classname.starts_with(EXCLUDED_PREFIX) {
            continue;
        }
        results.hits.push(Hit { offer_id, class_id: furni.id, class: furni.classname.to_string(), wall, rent });
        if results.hits.len() >= MAX_RESULTS {
            break;
        }
    }
}

pub fn results_page(hits: &[Hit], catalog_type: &str) -> CatalogPage {
    let offers = hits
        .iter()
        .map(|h| CatalogOffer {
            id: h.offer_id,
            localization: h.class.clone(),
            rent: h.rent,
            credits: 0,
            points: 0,
            points_type: 0,
            silver: 0,
            giftable: false,
            products: vec![CatalogProduct {
                kind: if h.wall { "i" } else { "s" }.into(),
                class_id: h.class_id,
                extra: String::new(),
                count: 1,
                limited: None,
            }],
            club_level: 0,
            bundle_allowed: false,
            preview_image: String::new(),
        })
        .collect();
    CatalogPage {
        page_id: SEARCH_PAGE,
        catalog_type: catalog_type.into(),
        layout: LAYOUT.into(),
        images: IMAGES.iter().map(|s| s.to_string()).collect(),
        texts: vec![RESULTS_TEXT.into()],
        offers,
        offer_id: -1,
        season_currency_as_credits: false,
        front_page: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::CatalogNode;

    fn node(page_id: i32, name: &str, offer_ids: Vec<i32>, children: Vec<CatalogNode>) -> CatalogNode {
        CatalogNode { visible: true, icon: 1, page_id, page_name: name.into(), localization: name.into(), offer_ids, children }
    }

    #[test]
    fn typing_searches_from_three_characters_and_clears_when_empty() {
        let mut search = SearchBox::default();
        assert_eq!(search.observe(Some("")), SearchStep::Idle);
        assert_eq!(search.observe(Some("ch")), SearchStep::Idle);
        assert_eq!(search.observe(Some("cha")), SearchStep::Search("cha".into()));
        assert_eq!(search.observe(Some("cha")), SearchStep::Idle);
        assert_eq!(search.observe(None), SearchStep::Idle);
        assert_eq!(search.observe(Some("cha")), SearchStep::Idle);
        assert_eq!(search.observe(Some("")), SearchStep::Clear);
        assert_eq!(search.submit("x"), SearchStep::Search("x".into()));
        search.found(2, "x");
        assert_eq!(search.describe("%count% for %needle%"), "2 for x");
        assert!(search.request(5) && !search.request(5));
    }

    #[test]
    fn finds_furni_whose_offer_is_in_the_catalogue() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[
                {"id":30,"classname":"chair_norja","name":"Beige Chair","offerid":7},
                {"id":31,"classname":"chair_plasto","name":"Plastic Chair","offerid":8},
                {"id":32,"classname":"bc_chair","name":"Builder Chair","offerid":7},
                {"id":33,"classname":"chair_rent","name":"Rented Chair","rentofferid":9}]},
                "wallitemtypes":{"furnitype":[]}}"#,
        )
        .unwrap();
        let root = node(-1, "root", vec![], vec![node(-1, "furni", vec![], vec![node(10, "norja", vec![7, 9], vec![])])]);
        let nav = Navigation::new(root, true);
        let results = search(&furnidata, &Products::default(), &nav, &mut Query::new("CHAIR"), false);
        let ids: Vec<(i32, bool)> = results.hits.iter().map(|h| (h.class_id, h.rent)).collect();
        assert_eq!(ids, vec![(30, false), (33, true)]);
        assert_eq!(results.pages, vec![10]);
        let products = Products::parse(br#"{"productdata":{"product":[{"code":"chair_plasto","name":"Stool"},{"code":"chair_norja","name":"Stool"}]}}"#).unwrap();
        let stools: Vec<i32> = search(&furnidata, &products, &nav, &mut Query::new("stool"), false).hits.iter().map(|h| h.class_id).collect();
        assert_eq!(stools, vec![30]);
        let misspelt = search(&furnidata, &Products::default(), &nav, &mut Query::new("biege chiar"), false);
        assert_eq!(misspelt.hits.iter().map(|h| h.class_id).collect::<Vec<_>>(), vec![30]);
        let page = results_page(&results.hits, "NORMAL");
        assert_eq!((page.page_id, page.offers.len()), (SEARCH_PAGE, 2));
    }
}
