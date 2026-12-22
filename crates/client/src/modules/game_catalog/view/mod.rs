mod builder;
mod bundle;
mod localization;
mod page;
mod page_texts;
mod product_extra;
mod songs;
mod trophy;

pub use self::builder::{BuilderError, BuilderWidget, ListEntry, SubscriptionButtons, SubscriptionClick};
pub use self::bundle::{BundleView, QUANTITY_INPUT};
pub use self::localization::{HEADER_DESCRIPTION, HEADER_IMAGE, image_field, localize_page, text_field};
pub use self::page::{PriceEdge, TROPHY_WIDGET};
pub use self::songs::SONG_WIDGET;
pub use self::product_extra::ProductExtra;
pub use self::trophy::{Cells, INSCRIPTION, TEASER};

use self::page::assemble_page;

use std::sync::Arc;

use proto::messages::LimitedEdition;
use ui::layout::Node;
use ui::window::Window;

use super::price::Price;
use super::product::Addon;
use super::spaces::GROUPS;
use super::tree::{Row, RowStyle};
use crate::session::activity_points::CurrencyIcons;
use crate::content::CatalogLayouts;
use crate::imaging::item_overlay::Overlays;
use self::page_texts::PageTexts;
use crate::windows::html_texts::HtmlTexts;

const NORMAL_FRAME: u32 = 0x418DB0;
const NORMAL_HEADER_BORDER: u32 = 0x376275;
const NORMAL_HEADER_BODY: u32 = 0x0E3F52;
const BUILDER_FRAME: u32 = 0xFFB63C;
const BUILDER_HEADER_BORDER: u32 = 0x4E4844;
const BUILDER_HEADER_BODY: u32 = 0x2D2724;
const BUILDER_EXTRA_HEIGHT: i32 = 15;
const PAGE_MARGIN: i32 = 8;
const LEFT_PANE_MIN_X: i32 = 130;
const SELECTED_TEXT: &str = "0xffffff";
const NO_ETCHING: &str = "0x0";
const TRIANGLE_DOWN: i32 = 7;
const TRIANGLE_RIGHT: i32 = 5;
const ROTATE: [&str; 2] = ["rotate_avatar_left", "rotate_avatar_right"];
const MODEL_BUTTONS: [&str; 2] = ["ctlg_prevmodel_button", "ctlg_nextmodel_button"];
pub const CANVAS: &str = "room_canvas";
const PREVIEW: &str = "ctlg_teaserimg_1";
const SEARCH_ICON: &str = "common_small_pen";
const CLEAR_ICON: &str = "icons_close";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    Tab(usize),
    Row(usize),
    Offer(usize),
    Buy,
    Gift,
    Rotate(bool),
    Featured(usize),
    SearchField,
    ClearSearch,
    VoucherField,
    Redeem,
    Quantity,
    Colour(usize),
    Surface(usize),
    Model(bool),
    Inscription,
    Listen,
    StartGuildPurchase,
    PlaceOne,
    PlaceMany,
    TryBuilder,
    BuilderBuy(usize),
    Subscription(SubscriptionClick),
}

fn index_in(path: &[String], prefix: &str) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix(prefix).and_then(|i| i.parse().ok()))
}

pub fn classify(path: &[String]) -> Option<Click> {
    if path.iter().any(|p| p == "header_button_close") {
        return Some(Click::Close);
    }
    if path.iter().any(|p| p == "buy_button") {
        return Some(Click::Buy);
    }
    if path.iter().any(|p| p == "gift_button") {
        return Some(Click::Gift);
    }
    for (name, click) in [("place_one", Click::PlaceOne), ("place_many", Click::PlaceMany), ("try_button", Click::TryBuilder)] {
        if path.iter().any(|p| p == name) {
            return Some(click);
        }
    }
    if let Some(click) = path.iter().rev().find_map(|name| SubscriptionClick::named(name)) {
        return Some(Click::Subscription(click));
    }
    if let Some(i) = index_in(path, builder::BUY_PREFIX) {
        return Some(Click::BuilderBuy(i));
    }
    if path.iter().any(|p| p == "start_guild_purchase") {
        return Some(Click::StartGuildPurchase);
    }
    if path.iter().any(|p| p == "clear_search_button") {
        return Some(Click::ClearSearch);
    }
    if path.iter().any(|p| p == "search.input") {
        return Some(Click::SearchField);
    }
    if path.iter().any(|p| p == "voucher_code") {
        return Some(Click::VoucherField);
    }
    if path.iter().any(|p| p == "redeem") {
        return Some(Click::Redeem);
    }
    if path.iter().any(|p| p == QUANTITY_INPUT) {
        return Some(Click::Quantity);
    }
    if path.iter().any(|p| p == songs::LISTEN) {
        return Some(Click::Listen);
    }
    if path.iter().any(|p| p == INSCRIPTION) {
        return Some(Click::Inscription);
    }
    if let Some(next) = path.iter().find_map(|p| MODEL_BUTTONS.iter().position(|b| b == p)) {
        return Some(Click::Model(next == 1));
    }
    if let Some(group) = path.iter().find_map(|p| GROUPS.iter().position(|g| g == p)) {
        return Some(Click::Surface(group));
    }
    if let Some(left) = path.iter().find_map(|p| ROTATE.iter().position(|r| r == p)) {
        return Some(Click::Rotate(left == 0));
    }
    index_in(path, "tab_")
        .map(Click::Tab)
        .or_else(|| index_in(path, "row_").map(Click::Row))
        .or_else(|| index_in(path, "offer_").map(Click::Offer))
        .or_else(|| index_in(path, "featured_").map(Click::Featured))
        .or_else(|| index_in(path, "colour_").map(Click::Colour))
}

pub const BUNDLE_SLOT: &str = "bundle_icon_";

pub fn bundle_slot(index: usize) -> String {
    format!("{BUNDLE_SLOT}{index}")
}

pub fn offer_slot_cell(index: usize) -> String {
    format!("offer_{index}")
}

pub fn offer_slot(index: usize) -> String {
    format!("offer_icon_{index}")
}

pub struct RowView {
    pub row: Row,
    pub title: String,
    pub icon: Option<String>,
    pub hovered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    Hidden,
    Copies(i32),
    Bundle(usize),
}

pub struct OfferCard {
    pub price: Price,
    pub club_level: i32,
    pub selected: bool,
    pub picture: Option<String>,
    pub counter: Counter,
    pub addon: Option<Addon>,
    pub limited: Option<LimitedEdition>,
    pub width: CellWidth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellWidth {
    Narrow,
    Wide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    Item,
    Surface,
    Bundle,
    Image(Option<String>),
}

pub struct Product {
    pub name: String,
    pub description: String,
    pub price: Price,
    pub giftable: bool,
    pub rent: bool,
    pub preview: Preview,
    pub price_on_product: bool,
}

pub struct Featured {
    pub title: String,
    pub image: Option<String>,
}

pub struct Header<'a> {
    pub title: &'a str,
    pub icon: Option<String>,
    pub description: &'a str,
    pub image: Option<String>,
}

struct Templates {
    top: Node,
    sub: Node,
    tab: Option<Node>,
    page: Node,
    front: Node,
    featured: Node,
    grid_single: Node,
    grid_multi: Node,
    grid_plain: Node,
    price: Node,
    badge: Node,
    extra: Node,
    pages: Vec<(&'static str, Node)>,
    colour_cell: Node,
    overlays: Arc<Overlays>,
}

pub struct CatalogView {
    pub window: Window,
    templates: Templates,
    teaser: Option<String>,
    page_description: String,
    pub status: HtmlTexts,
    pub page_texts: PageTexts,
    pub currency: CurrencyIcons,
    pub builder: bool,
}

fn set_var(node: &mut Node, key: &str, value: &str) {
    node.vars.insert(key.into(), value.into());
}

impl CatalogView {
    pub fn new(layouts: &CatalogLayouts, overlays: Arc<Overlays>, builder: bool) -> Option<Self> {
        let mut root = if builder { layouts.builder_window.root.clone() } else { layouts.window.root.clone() };
        let (kept, dropped) = if builder { ("builders_club", "normal") } else { ("normal", "builders_club") };
        let top = root.take(&format!("{kept}_topitem_template"))?;
        let sub = root.take(&format!("{kept}_subitem_template"))?;
        for name in [
            format!("{kept}_list_template"),
            format!("{dropped}_list_template"),
            format!("{dropped}_topitem_template"),
            format!("{dropped}_subitem_template"),
        ] {
            root.take(&name);
        }
        let tab = root.find_tag_mut("_SELECTOR").and_then(|s| (!s.children.is_empty()).then(|| s.children.remove(0)));
        let (frame, border, body) = if builder {
            (BUILDER_FRAME, BUILDER_HEADER_BORDER, BUILDER_HEADER_BODY)
        } else {
            (NORMAL_FRAME, NORMAL_HEADER_BORDER, NORMAL_HEADER_BODY)
        };
        root.colorize(frame);
        for (name, color) in [("catalog.header.background.border", border), ("catalog.header.background.body", body)] {
            if let Some(n) = root.find_mut(name) {
                n.color = Some(color);
            }
        }
        if builder {
            let (w, h) = (root.rect.w, root.rect.h + BUILDER_EXTRA_HEIGHT);
            root.resize(w, h);
        }
        let mut window = Window::new(root);
        window.show("catalog.mode.header", !builder);
        window.show("builder.mode.header", builder);
        let mut front = layouts.front_page.root.clone();
        let featured = front.take("featured_item_template")?;
        let templates = Templates {
            top,
            sub,
            tab,
            page: assemble_page(layouts, layouts.page.root.clone(), builder),
            colour_cell: layouts.colour_cell.root.clone(),
            overlays,
            pages: layouts.pages.iter().map(|(code, l)| (*code, assemble_page(layouts, l.root.clone(), builder))).collect(),
            front,
            featured,
            grid_single: layouts.grid_item_single.root.clone(),
            grid_multi: layouts.grid_item_multi.root.clone(),
            grid_plain: layouts.grid_item.root.clone(),
            price: layouts.price.root.clone(),
            badge: layouts.price_badge.root.clone(),
            extra: layouts.product_extra.root.clone(),
        };
        window.arrange();
        Some(Self {
            window,
            templates,
            teaser: None,
            page_description: String::new(),
            status: HtmlTexts::default(),
            page_texts: PageTexts::default(),
            currency: CurrencyIcons::default(),
            builder,
        })
    }

    pub fn set_tabs(&mut self, titles: &[String]) {
        let (Some(selector), Some(template)) = (self.window.root.find_tag_mut("_SELECTOR"), self.templates.tab.as_ref()) else { return };
        let width = selector.rect.w / titles.len().max(1) as i32;
        selector.children = titles
            .iter()
            .enumerate()
            .map(|(i, title)| {
                let mut tab = template.clone();
                tab.name = format!("tab_{i}").into();
                tab.set_caption(title);
                let height = tab.rect.h;
                tab.resize(width, height);
                tab
            })
            .collect();
        self.window.arrange();
    }

    pub fn select_tab(&mut self, index: Option<usize>) {
        let count = self.window.root.find_tag("_SELECTOR").map_or(0, |s| s.children.len());
        for i in 0..count {
            self.window.select(&format!("tab_{i}"), Some(i) == index);
        }
    }

    pub fn set_rows(&mut self, rows: &[RowView]) {
        let nodes: Vec<Node> = rows.iter().enumerate().map(|(i, view)| self.row(i, view)).collect();
        if let Some(list) = self.window.root.find_mut("navigationList").and_then(|l| l.find_tag_mut("_ITEMLIST")) {
            list.children = nodes;
        }
        self.window.arrange();
    }

    fn row(&self, index: usize, view: &RowView) -> Node {
        let row = &view.row;
        let mut node = match row.style {
            RowStyle::Top => self.templates.top.clone(),
            RowStyle::Sub => self.templates.sub.clone(),
        };
        node.name = format!("row_{index}").into();
        let lit = row.active || view.hovered;
        if let Some(title) = node.find_tag_mut("ITEM_TITLE") {
            title.caption = view.title.clone();
            if lit {
                set_var(title, "text_color", SELECTED_TEXT);
            } else {
                set_var(title, "etching_color", NO_ETCHING);
            }
            if row.depth > 3 {
                title.rect.x = 42 + 6 * (row.depth as i32 - 3);
            }
        }
        if let Some(hilight) = node.find_tag_mut("SELECTION_HILIGHT") {
            hilight.visible = lit;
        }
        if let Some(button) = node.find_tag_mut("DOWNBTN") {
            button.visible = row.branch;
            button.style = if row.open { TRIANGLE_DOWN } else { TRIANGLE_RIGHT };
        }
        if let Some(icon) = node.find_mut("icon") {
            match &view.icon {
                Some(url) => set_var(icon, "asset_uri", url),
                None => icon.visible = false,
            }
            if row.depth > 3 {
                icon.rect.x = 15 + 6 * (row.depth as i32 - 3);
            }
        }
        node
    }

    pub fn set_search(&mut self, text: &str, focused: bool) {
        self.window.show("search.helper", text.is_empty() && !focused);
        self.window.amend(&["search.input"], |input| {
            input.caption = text.to_string();
            set_var(input, "caret", if focused { "true" } else { "false" });
        });
        self.window.amend(&["search.clear.icon"], |icon| {
            set_var(icon, "asset_uri", if text.is_empty() { SEARCH_ICON } else { CLEAR_ICON });
        });
    }

    pub fn set_voucher(&mut self, text: &str, focused: bool) {
        self.window.amend(&["voucher_code"], |input| {
            input.caption = text.to_string();
            set_var(input, "caret", if focused { "true" } else { "false" });
        });
    }

    pub fn set_header(&mut self, header: Header) {
        self.window.caption("catalog.header.title", header.title);
        self.window.caption("catalog.header.description", header.description);
        for (name, url) in [("catalog.header.icon", header.icon), ("catalog.header.image", header.image)] {
            if let Some(node) = self.window.node_mut(name) {
                node.visible = url.is_some();
                if let Some(url) = url {
                    set_var(node, "asset_uri", &url);
                }
            }
        }
        self.window.arrange();
    }

    pub fn select_surface(&mut self, open: usize) {
        for (group, name) in GROUPS.iter().enumerate() {
            self.window.select(name, group == open);
        }
    }

    pub fn set_loading(&mut self, loading: bool) {
        if let Some(container) = self.window.node_mut("layoutContainer")
            && container.is_loading() != loading
        {
            container.set_loading(loading);
        }
    }

    pub fn show_room_ad_price(&mut self, price: &Price) {
        super::room_ad::RoomAds::show_price(&mut self.window, &self.templates.price, price, &self.currency);
        self.window.show("gift_button", false);
    }

    pub fn localize(&mut self, code: &str, texts: &[String], images: &[String], image_url: impl Fn(&str) -> String) {
        if let Some(container) = self.window.node_mut("layoutContainer") {
            localize_page(container, code, texts, images, image_url);
            self.page_texts.collect(container, code);
        }
        self.window.arrange();
    }

    fn place_page(&mut self, mut page: Node) {
        self.page_texts = PageTexts::default();
        let width = page.rect.w;
        let parent_width = self.window.root.rect.w;
        if let Some(container) = self.window.node_mut("layoutContainer") {
            container.rect.w = width;
            container.rect.x = parent_width - width - PAGE_MARGIN;
            page.rect.x = 0;
            page.rect.y = 0;
            let height = container.rect.h;
            page.resize(width, height);
            container.children = vec![page];
            container.visible = true;
        }
        let left = self.window.root.find("layoutContainer").is_some_and(|c| c.rect.x >= LEFT_PANE_MIN_X);
        self.window.show("navigationContainer", left);
        self.window.show("searchContainer", left);
    }
}
