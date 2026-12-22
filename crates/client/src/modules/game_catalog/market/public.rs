use assets::gamedata::{Gamedata, Variables};
use proto::messages::{GetMarketplaceOffers, MarketplaceItemStats, OfferSource};
use render::Quad;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::Env;
use super::chart::{Chart, Labels};
use super::offer::MarketOffer;
use super::row;
use crate::engine::assets::{AssetStore, Decoded};
use crate::engine::text::TextCache;
use crate::host::Boot;
use crate::content::layouts::MarketplaceLayouts;
use crate::content::localization::fill;
use crate::search::spelling;

pub const ROOT: &str = "marketPlaceWidget";
pub const LIST: &str = "offer_list";
pub const ROW_PREFIX: &str = "market_offer_";
pub const IMAGE_PREFIX: &str = "market_offer_image_";
pub const DETAIL_IMAGE: &str = "market_detail_image";
pub const CHART: &str = "chart_bitmap";
const DETAILS: &str = "details_container";
const SEARCH_CONTAINER: &str = "search_container";
const SORT_MENU: &str = "sort_dropmenu";
const SOURCE_MENU: &str = "offer_source_dropmenu";
const COMBINE: &str = "combine_uniques_checkbox";
pub const SEARCH_INPUT: &str = "search_input";
const PLACEHOLDER: &str = "catalog.marketplace.search_name";
const POSTER_PREFIX: &str = "poster_";
const NAME_SUFFIX: &str = "_name";
const MIN_INPUT: &str = "min_price_input";
const MAX_INPUT: &str = "max_price_input";
const CHART_BUTTONS: [&str; 2] = ["price_development", "trade_volume"];
const CHART_MAX: &str = "market_chart_max";
const CHART_ZERO: &str = "market_chart_zero";
const CHART_FONT: &str = "Volter";
const CHART_FONT_SIZE: &str = "9";
const SOURCES: [&str; 3] = ["All", "Collectibles", "Furni"];
const DEFAULT_SORT: i32 = 1;
const ITEMLIST: &str = "_ITEMLIST";
const CHART_KEY: &str = "market_chart";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Activity,
    Value,
    Advanced,
}

impl Category {
    pub const NAMES: [&'static str; 3] = ["search_by_activity", "search_by_value", "search_advanced"];

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "search_by_activity" => Some(Self::Activity),
            "search_by_value" => Some(Self::Value),
            "search_advanced" => Some(Self::Advanced),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Activity => Self::NAMES[0],
            Self::Value => Self::NAMES[1],
            Self::Advanced => Self::NAMES[2],
        }
    }

    fn sorts(self) -> &'static [i32] {
        match self {
            Self::Value => &[1, 2],
            Self::Activity => &[3, 4, 5, 6],
            Self::Advanced => &[1, 2, 3, 4, 5, 6],
        }
    }

    fn simple(self) -> bool {
        self != Self::Advanced
    }
}

#[derive(Default)]
pub struct ChartImage {
    key: Option<String>,
    generation: u64,
    pub quads: Vec<Quad>,
}

impl ChartImage {
    pub fn release(&mut self, assets: &mut AssetStore) {
        if let Some(key) = self.key.take() {
            assets.release(&key);
        }
        self.quads.clear();
    }

    fn replace(&mut self, assets: &mut AssetStore, image: assets::image::Rgba) {
        self.release(assets);
        self.generation += 1;
        let key = format!("{CHART_KEY}:{}", self.generation);
        assets.adopt(&key, Decoded::Image(image));
        self.key = Some(key);
    }

    pub fn refresh(&mut self, assets: &AssetStore) {
        self.quads.clear();
        if let Some(tex) = self.key.as_deref().and_then(|k| assets.peek_image(k)) {
            self.quads.push(Quad::sprite(tex, 0.0, 0.0, false));
        }
    }
}

pub enum Action {
    None,
    Search(GetMarketplaceOffers),
    Buy(i32),
    Stats,
    Menu(&'static str),
    Field(&'static str),
}

pub struct PublicWidget {
    category: Category,
    combine_uniques: bool,
    source: OfferSource,
    dont_get: bool,
    shown: Vec<i32>,
    pub detail: Option<MarketOffer>,
}

fn list_mut(window: &mut Window) -> Option<&mut Node> {
    let list = window.node_mut(LIST)?;
    if list.find_tag(ITEMLIST).is_some() { list.find_tag_mut(ITEMLIST) } else { Some(list) }
}

pub fn row_index(path: &[String]) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix(ROW_PREFIX)?.parse().ok())
}

fn caption(window: &Window, name: &str) -> String {
    window.root.find(name).map(|n| n.caption.clone()).unwrap_or_default()
}

pub fn corrected(gamedata: &Gamedata, typed: &str) -> Option<String> {
    if typed.is_empty() || gamedata.texts.get(PLACEHOLDER).as_deref() == Some(typed) {
        return None;
    }
    let furni = gamedata.furnidata.types().map(|(furni, _)| &*furni.name);
    let posters = gamedata.texts.with_prefix(POSTER_PREFIX).filter(|(key, _)| key.ends_with(NAME_SUFFIX)).map(|(_, name)| name);
    spelling::correct(typed, furni.chain(posters))
}

fn price(text: &str) -> i32 {
    if text.is_empty() { -1 } else { text.parse().unwrap_or(0) }
}

impl PublicWidget {
    pub fn new() -> Self {
        Self { category: Category::Activity, combine_uniques: true, source: OfferSource::All, dont_get: false, shown: Vec::new(), detail: None }
    }

    pub fn open(&mut self, window: &mut Window, layouts: &MarketplaceLayouts, texts: &Variables) -> Option<GetMarketplaceOffers> {
        self.dont_get = true;
        self.select_category(window, layouts, texts, Category::Activity);
        self.dont_get = false;
        self.search(window, texts)
    }

    pub fn select_category(
        &mut self,
        window: &mut Window,
        layouts: &MarketplaceLayouts,
        texts: &Variables,
        category: Category,
    ) -> Option<GetMarketplaceOffers> {
        for name in Category::NAMES {
            window.select(name, name == category.name());
        }
        self.category = category;
        let search = if category.simple() { &layouts.search_simple.root } else { &layouts.search_advanced.root };
        if let Some(container) = window.node_mut(SEARCH_CONTAINER) {
            container.children = vec![search.clone()];
        }
        let was = self.dont_get;
        self.dont_get = true;
        window.select(COMBINE, self.combine_uniques);
        let sorts: Vec<String> = category.sorts().iter().map(|t| texts.get(&format!("catalog.marketplace.sort.{t}")).unwrap_or_default()).collect();
        crate::windows::dropdown::populate(window, SORT_MENU, sorts, 0);
        crate::windows::dropdown::populate(window, SOURCE_MENU, SOURCES.iter().map(|s| s.to_string()).collect(), self.source.index());
        self.dont_get = was;
        window.arrange();
        (!self.dont_get && category.simple()).then(|| self.search(window, texts)).flatten()
    }

    pub fn search(&mut self, window: &mut Window, texts: &Variables) -> Option<GetMarketplaceOffers> {
        window.caption("status_text", texts.get("catalog.marketplace.searching").unwrap_or_default());
        let sort = window
            .root
            .find(SORT_MENU)
            .and_then(ui::dropmenu::selection)
            .and_then(|i| self.category.sorts().get(i).copied())
            .unwrap_or(DEFAULT_SORT);
        if let Some(n) = window.root.find(COMBINE) {
            self.combine_uniques = n.state == State::Selected;
        }
        let request = GetMarketplaceOffers {
            min_price: window.root.find(MIN_INPUT).map_or(-1, |n| price(&n.caption)),
            max_price: window.root.find(MAX_INPUT).map_or(-1, |n| price(&n.caption)),
            query: caption(window, SEARCH_INPUT),
            sort,
            combine_uniques: self.combine_uniques,
            source: self.source,
        };
        (!self.dont_get).then_some(request)
    }

    pub fn menu_selected(&mut self, window: &mut Window, texts: &Variables, menu: &str, index: usize) -> Option<GetMarketplaceOffers> {
        if menu == SOURCE_MENU {
            self.source = OfferSource::from_index(index as i32);
        }
        (!self.dont_get && self.category.simple()).then(|| self.search(window, texts)).flatten()
    }

    pub fn click(&mut self, window: &mut Window, layouts: &MarketplaceLayouts, texts: &Variables, path: &[String]) -> Action {
        let has = |name: &str| path.iter().any(|p| p == name);
        if let Some(i) = row_index(path) {
            let Some(&offer_id) = self.shown.get(i) else { return Action::None };
            if has("buy_button") {
                return Action::Buy(offer_id);
            }
            return Action::None;
        }
        if let Some(category) = path.iter().find_map(|p| Category::from_name(p)) {
            return self.select_category(window, layouts, texts, category).map_or(Action::None, Action::Search);
        }
        if has(COMBINE) {
            let checked = window.root.find(COMBINE).is_some_and(|n| n.state == State::Selected);
            window.select(COMBINE, !checked);
            self.combine_uniques = !checked;
            return self.search(window, texts).map_or(Action::None, Action::Search);
        }
        for menu in [SORT_MENU, SOURCE_MENU] {
            if has(menu) {
                return Action::Menu(menu);
            }
        }
        for (input, field) in [(SEARCH_INPUT, super::SEARCH_FIELD), (MIN_INPUT, super::MIN_FIELD), (MAX_INPUT, super::MAX_FIELD)] {
            if has(input) {
                return Action::Field(field);
            }
        }
        if has("search_button") {
            let placeholder = texts.get(PLACEHOLDER).unwrap_or_default();
            if caption(window, SEARCH_INPUT) == placeholder && !placeholder.is_empty() {
                return Action::None;
            }
            return self.search(window, texts).map_or(Action::None, Action::Search);
        }
        if has("back_button") {
            self.hide_details(window);
            return Action::None;
        }
        if has("buy_button") {
            return self.detail.as_ref().map_or(Action::None, |d| Action::Buy(d.offer_id));
        }
        if let Some(chart) = CHART_BUTTONS.iter().find(|b| has(b)) {
            for b in CHART_BUTTONS {
                window.select(b, b == *chart);
            }
            return Action::Stats;
        }
        Action::None
    }

    pub fn more(&self, path: &[String], offers: &[MarketOffer]) -> Option<MarketOffer> {
        if !path.iter().any(|p| p == "more_button") {
            return None;
        }
        let id = self.shown.get(row_index(path)?)?;
        offers.iter().find(|o| o.offer_id == *id).cloned()
    }

    pub fn list_updated(&mut self, window: &mut Window, env: &Env, offers: Option<&[MarketOffer]>, total: i32) {
        self.hide_details(window);
        let Some(offers) = offers else { return };
        let texts = &env.gamedata.texts;
        let status = if total > 0 {
            let mut s = fill(&texts.get("catalog.marketplace.items_found").unwrap_or_default(), "count", &total.to_string());
            let shown = offers.len() as i32;
            if shown > 0 && shown < total {
                s = format!("{s}. {}.", texts.get("catalog.marketplace.items_shown").unwrap_or_default());
                s = s.replace("%count%", &shown.to_string());
            }
            s
        } else {
            texts.get("catalog.marketplace.no_items").unwrap_or_default()
        };
        window.caption("status_text", status);
        let template = &env.ui.catalog.market.offer_row.root;
        let rows: Vec<Node> = offers.iter().enumerate().map(|(i, o)| self.row(template, i, o, env)).collect();
        self.shown = offers.iter().map(|o| o.offer_id).collect();
        if let Some(list) = list_mut(window) {
            list.children = rows;
            list.scroll = 0;
        }
        window.arrange();
    }

    fn row(&self, template: &Node, index: usize, offer: &MarketOffer, env: &Env) -> Node {
        let texts = &env.gamedata.texts;
        let mut row = template.clone();
        row.name = format!("{ROW_PREFIX}{index}").into();
        row::set(&mut row, "item_name", offer.name(env.gamedata));
        row::set(&mut row, "item_desc", offer.description(env.gamedata));
        let currency = texts
            .get(if offer.is_nft() { "catalog.marketplace.offer.emeralds" } else { "catalog.marketplace.offer.credits" })
            .unwrap_or_default();
        let average = if offer.average_price != 0 { offer.average_price.to_string() } else { " - ".to_string() };
        let price = texts
            .get("catalog.marketplace.offer.price_public_item.currency")
            .unwrap_or_default()
            .replace("%price%", &offer.price.to_string())
            .replace("%average%", &average)
            .replace("%currency%", &currency);
        row::set(&mut row, "item_price", price);
        row::set(
            &mut row,
            "offer_count",
            texts.get("catalog.marketplace.offer_count").unwrap_or_default().replace("%count%", &offer.offer_count.to_string()),
        );
        row::usage(&mut row, offer, texts);
        row::image_slot(&mut row, &format!("{IMAGE_PREFIX}{index}"));
        row::overlays(&mut row, offer);
        if env.safety_locked
            && let Some(n) = row.find_mut("buy_button")
        {
            n.state = State::Disabled;
        }
        row
    }

    pub fn show_details(&mut self, window: &mut Window, env: &Env, offer: MarketOffer, average_period: i32) {
        let texts = &env.gamedata.texts;
        let Some(root) = window.node_mut(ROOT) else { return };
        if let Some(first) = root.children.first_mut() {
            first.visible = false;
        }
        match root.children.iter_mut().find(|c| &*c.name == DETAILS) {
            Some(details) => details.visible = true,
            None => {
                let mut details = env.ui.catalog.market.offer_details.root.clone();
                details.visible = true;
                row::image_slot(&mut details, DETAIL_IMAGE);
                for n in ["unique_item_overlay_widget", "rarity_item_overlay_widget"] {
                    row::show(&mut details, n, false);
                }
                root.children.push(details);
            }
        }
        let Some(details) = root.children.iter_mut().find(|c| &*c.name == DETAILS) else { return };
        row::set(details, "item_name", offer.name(env.gamedata));
        row::set(details, "item_description", offer.description(env.gamedata));
        let (price_key, average_key) = if offer.is_nft() {
            ("catalog.marketplace.offer_details.price.emeralds", "catalog.marketplace.offer_details.average_price.emeralds")
        } else {
            ("catalog.marketplace.offer_details.price", "catalog.marketplace.offer_details.average_price")
        };
        row::set(details, "item_price", fill(&texts.get(price_key).unwrap_or_default(), "price", &offer.price.to_string()));
        let average = if offer.average_price == 0 { " - ".to_string() } else { offer.average_price.to_string() };
        let average_text = fill(&fill(&texts.get(average_key).unwrap_or_default(), "days", &average_period.to_string()), "average", &average);
        row::set(details, "average_price", average_text);
        for (i, name) in CHART_BUTTONS.iter().enumerate() {
            if let Some(n) = details.find_mut(name) {
                n.state = if i == 0 { State::Selected } else { State::Default };
            }
        }
        for name in [CHART_MAX, CHART_ZERO] {
            details.take(name);
        }
        if let Some(n) = details.find_mut("buy_button") {
            n.state = if env.safety_locked { State::Disabled } else { State::Default };
        }
        self.detail = Some(offer);
        window.arrange();
    }

    pub fn hide_details(&mut self, window: &mut Window) {
        self.detail = None;
        let Some(root) = window.node_mut(ROOT) else { return };
        if let Some(details) = root.children.iter_mut().find(|c| &*c.name == DETAILS) {
            details.visible = false;
        }
        if let Some(first) = root.children.first_mut() {
            first.visible = true;
        }
        window.arrange();
    }

    pub fn update_stats(
        &mut self,
        window: &mut Window,
        boot: &Boot,
        text: &mut TextCache,
        assets: &mut AssetStore,
        stats: &MarketplaceItemStats,
        image: &mut ChartImage,
    ) {
        let texts = &boot.gamedata.texts;
        let ui = &boot.content.ui;
        let Some(details) = window.node_mut(DETAILS).filter(|d| d.visible) else { return };
        if let Some(n) = details.find_mut("offer_count") {
            n.caption = fill(
                &texts.get("catalog.marketplace.offer_details.offer_count").unwrap_or_default(),
                "count",
                &stats.offer_count.to_string(),
            );
            n.visible = true;
        }
        let Some(selected) = CHART_BUTTONS.iter().find(|b| details.find(b).is_some_and(|n| n.state == State::Selected)) else { return };
        let days: Vec<i32> = stats.history.iter().map(|h| h.0).collect();
        let values: Vec<i32> = stats.history.iter().map(|h| if *selected == CHART_BUTTONS[0] { h.1 } else { h.2 }).collect();
        let chart = Chart::new(days, values);
        for name in [CHART_MAX, CHART_ZERO] {
            details.take(name);
        }
        if let Some(bitmap) = details.find(CHART).map(|n| n.rect) {
            let label = |name: &str, caption: String| {
                let mut node = Node { kind: "text".into(), name: name.into(), caption, ..Node::default() };
                node.vars.insert("font_face".into(), CHART_FONT.into());
                node.vars.insert("font_size".into(), CHART_FONT_SIZE.into());
                node
            };
            let mut max = label(CHART_MAX, chart.y_max().to_string());
            let mut zero = label(CHART_ZERO, "0".to_string());
            let labels = Labels {
                max_width: crate::windows::text_width(ui, text, &max) as f32,
                zero_width: crate::windows::text_width(ui, text, &zero) as f32,
                height: crate::windows::text_height(ui, text, &max) as f32,
            };
            image.replace(assets, chart.draw(bitmap.w, bitmap.h, labels));
            if chart.available() {
                let (zx, zy) = Chart::zero_position(labels, bitmap.h);
                max.rect = ui::skin::Rect::new(bitmap.x, bitmap.y, labels.max_width as i32 + 4, labels.height as i32 + 4);
                zero.rect = ui::skin::Rect::new(bitmap.x + zx as i32, bitmap.y + zy as i32, labels.zero_width as i32 + 4, labels.height as i32 + 4);
                if let Some(holder) = details.children.iter_mut().find(|c| c.find(CHART).is_some()) {
                    holder.children.push(max);
                    holder.children.push(zero);
                }
            }
        }
        let title = if chart.available() {
            fill(
                &texts.get(&format!("catalog.marketplace.offer_details.chart_title.{selected}")).unwrap_or_default(),
                "days",
                &stats.history_length.to_string(),
            )
        } else {
            texts.get("catalog.marketplace.offer_details.chart_title.not_available").unwrap_or_default()
        };
        if let Some(n) = details.find_mut("chart_title") {
            n.caption = title;
        }
        window.arrange();
    }
}
