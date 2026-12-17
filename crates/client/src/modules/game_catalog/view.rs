use ui::layout::Node;
use ui::window::Window;

use super::price::{Price, fill_price};
use super::tree::{Row, RowStyle};
use crate::content::CatalogLayouts;

const NORMAL_FRAME: u32 = 0x418DB0;
const NORMAL_HEADER_BORDER: u32 = 0x376275;
const NORMAL_HEADER_BODY: u32 = 0x0E3F52;
const PAGE_MARGIN: i32 = 8;
const LEFT_PANE_MIN_X: i32 = 130;
const SELECTED_TEXT: &str = "0xffffff";
const NO_ETCHING: &str = "0x0";
const TRIANGLE_DOWN: i32 = 7;
const TRIANGLE_RIGHT: i32 = 5;
const SELECTED_OUTLINE: u32 = 0x63C5E9;
const PRODUCT_TEXT: &str = "0x000000";
const PRODUCT_TEXT_ON_ROOM: &str = "0xffffff";
const ROTATE: [&str; 2] = ["rotate_avatar_left", "rotate_avatar_right"];
pub const CANVAS: &str = "room_canvas";
const BADGE_MARGIN: i32 = 6;
const BADGE_CREDITS: u32 = 0xE4C57D;
const BADGE_DUCKETS: u32 = 0xABC6D7;
const BADGE_POINTS: u32 = 0x89D3C8;
const DUCKETS: i32 = 0;
const PREVIEW: &str = "ctlg_teaserimg_1";
const FEATURED_ITEMS: usize = 4;
const HIDDEN_PAGE_PARTS: [&str; 9] = [
    "colourGridWidget",
    "activityPointDisplayWidget",
    "specialInfoWidget",
    "limitedItemWidget",
    "unique_item_overlay_container",
    "soldLtdItemsWidget",
    "spinnerWidget",
    "totalPriceWidget",
    "builderWidget",
];
const HIDDEN_PRODUCT_PARTS: [&str; 9] = [
    "room_canvas_container",
    "rotate_avatar_left",
    "rotate_avatar_right",
    "toggle_preview_zoom",
    "toggle_preview_magic",
    "product_image_widget",
    "tradeable_icon",
    "recyclable_icon",
    "bundleGrid",
];
const GRID_HIDDEN: [&str; 7] = [
    "bg",
    "unique_item_background_bitmap",
    "unique_item_overlay_container",
    "multiContainer",
    "unique_item_sold_out_bitmap",
    "clubLevelIcon",
    "badge_add_on",
];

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
    if let Some(left) = path.iter().find_map(|p| ROTATE.iter().position(|r| r == p)) {
        return Some(Click::Rotate(left == 0));
    }
    index_in(path, "tab_")
        .map(Click::Tab)
        .or_else(|| index_in(path, "row_").map(Click::Row))
        .or_else(|| index_in(path, "offer_").map(Click::Offer))
        .or_else(|| index_in(path, "featured_").map(Click::Featured))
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

pub struct OfferCard {
    pub price: Price,
    pub selected: bool,
}

pub struct Product {
    pub name: String,
    pub description: String,
    pub price: Price,
    pub giftable: bool,
    pub rent: bool,
    pub in_room: bool,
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
    tab: Node,
    page: Node,
    front: Node,
    featured: Node,
    grid_single: Node,
    grid_multi: Node,
    grid_plain: Node,
    price: Node,
    badge: Node,
}

pub struct CatalogView {
    pub window: Window,
    templates: Templates,
    teaser: Option<String>,
    page_description: String,
}

fn set_var(node: &mut Node, key: &str, value: &str) {
    node.vars.insert(key.into(), value.into());
}

fn attach(page: &mut Node, name: &str, widget: &Node, stretch: bool) {
    let Some(holder) = page.find_mut(name) else { return };
    let mut view = widget.clone();
    if stretch {
        view.resize(holder.rect.w, holder.rect.h);
    }
    view.rect.x = 0;
    view.rect.y = 0;
    match holder.children.first_mut() {
        Some(first) => *first = view,
        None => holder.children.push(view),
    }
}

fn assemble_page(layouts: &CatalogLayouts) -> Node {
    let mut page = layouts.page.root.clone();
    attach(&mut page, "productViewWidget", &layouts.product_view.root, true);
    attach(&mut page, "itemGridWidget", &layouts.item_grid.root, true);
    attach(&mut page, "purchaseWidget", &layouts.purchase.root, false);
    for name in HIDDEN_PAGE_PARTS.iter().chain(HIDDEN_PRODUCT_PARTS.iter()) {
        if let Some(n) = page.find_mut(name) {
            n.visible = false;
        }
    }
    for name in ["ctlg_product_name", "ctlg_description"] {
        if let Some(n) = page.find_mut(name) {
            n.caption.clear();
            set_var(n, "text_color", PRODUCT_TEXT);
        }
    }
    if let Some(n) = page.find_mut("default_buttons") {
        n.visible = false;
    }
    if let Some(n) = page.find_mut("selection_information") {
        n.visible = true;
    }
    page
}

fn badge_color(price: &Price) -> u32 {
    match (price.points, price.points_type) {
        (0, _) => BADGE_CREDITS,
        (_, DUCKETS) if price.credits == 0 => BADGE_DUCKETS,
        _ => BADGE_POINTS,
    }
}

impl CatalogView {
    pub fn new(layouts: &CatalogLayouts) -> Option<Self> {
        let mut root = layouts.window.root.clone();
        let mut take = |name: &str| root.take(name);
        let top = take("normal_topitem_template")?;
        let sub = take("normal_subitem_template")?;
        for name in
            ["normal_list_template", "builders_club_list_template", "builders_club_topitem_template", "builders_club_subitem_template"]
        {
            take(name);
        }
        let tab = root.find_tag_mut("_SELECTOR").and_then(|s| (!s.children.is_empty()).then(|| s.children.remove(0)))?;
        root.color = Some(NORMAL_FRAME);
        for (name, color) in
            [("catalog.header.background.border", NORMAL_HEADER_BORDER), ("catalog.header.background.body", NORMAL_HEADER_BODY)]
        {
            if let Some(n) = root.find_mut(name) {
                n.color = Some(color);
            }
        }
        let mut window = Window::new(root);
        window.show("catalog.mode.header", true);
        window.show("builder.mode.header", false);
        let mut front = layouts.front_page.root.clone();
        let featured = front.take("featured_item_template")?;
        let templates = Templates {
            top,
            sub,
            tab,
            page: assemble_page(layouts),
            front,
            featured,
            grid_single: layouts.grid_item_single.root.clone(),
            grid_multi: layouts.grid_item_multi.root.clone(),
            grid_plain: layouts.grid_item.root.clone(),
            price: layouts.price.root.clone(),
            badge: layouts.price_badge.root.clone(),
        };
        window.arrange();
        Some(Self { window, templates, teaser: None, page_description: String::new() })
    }

    pub fn set_tabs(&mut self, titles: &[String]) {
        let Some(selector) = self.window.root.find_tag_mut("_SELECTOR") else { return };
        let width = selector.rect.w / titles.len().max(1) as i32;
        selector.children = titles
            .iter()
            .enumerate()
            .map(|(i, title)| {
                let mut tab = self.templates.tab.clone();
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

    pub fn show_page(&mut self, offers: &[OfferCard], teaser: Option<String>, description: &str) {
        let mut page = self.templates.page.clone();
        let items: Vec<Node> = offers.iter().enumerate().map(|(i, card)| self.grid_item(i, card)).collect();
        if let Some(grid) = page.find_mut("itemGrid").and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = items;
        }
        self.place_page(page);
        self.teaser = teaser;
        self.page_description = description.to_string();
        self.set_product(None);
    }

    pub fn show_front_page(&mut self, items: &[Featured], text: &str) {
        let mut page = self.templates.front.clone();
        let fill = |node: &mut Node, index: usize, item: &Featured| {
            if let Some(title) = node.find_mut("item_title") {
                title.caption = item.title.clone();
            }
            if let (Some(image), Some(url)) = (node.find_mut("item_image"), &item.image) {
                set_var(image, "asset_uri", url);
            }
            if let Some(catcher) = node.find_mut("event_catcher_region") {
                catcher.name = format!("featured_{index}").into();
            }
        };
        if let (Some(first), Some(item)) = (page.find_mut("firstitem"), items.first()) {
            fill(first, 0, item);
        }
        let rest: Vec<Node> = items
            .iter()
            .enumerate()
            .take(FEATURED_ITEMS)
            .skip(1)
            .map(|(i, item)| {
                let mut node = self.templates.featured.clone();
                fill(&mut node, i, item);
                node
            })
            .collect();
        if let Some(list) = page.find_mut("itemlist_featured").and_then(|l| l.find_tag_mut("_ITEMLIST")) {
            list.children = rest;
        }
        if let Some(n) = page.find_mut("ctlg_txt2") {
            n.caption = text.to_string();
        }
        self.place_page(page);
        self.window.arrange();
    }

    fn place_page(&mut self, mut page: Node) {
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

    pub fn select_offer(&mut self, index: Option<usize>) {
        let Some(grid) = self.window.root.find_mut("itemGrid").and_then(|g| g.find_tag_mut("_ITEMGRID")) else { return };
        for (i, item) in grid.children.iter_mut().enumerate() {
            if let Some(hilight) = item.find_tag_mut("ITEM_HILIGHT") {
                hilight.visible = Some(i) == index;
            }
        }
    }

    fn grid_item(&self, index: usize, card: &OfferCard) -> Node {
        let price = &card.price;
        let mut node = match (price.credits > 0, price.points > 0) {
            (true, true) => self.templates.grid_multi.clone(),
            (false, false) => self.templates.grid_plain.clone(),
            _ => self.templates.grid_single.clone(),
        };
        node.name = format!("offer_{index}").into();
        for name in GRID_HIDDEN {
            if let Some(n) = node.find_mut(name) {
                n.visible = false;
            }
        }
        if let Some(hilight) = node.find_tag_mut("ITEM_HILIGHT") {
            hilight.visible = card.selected;
        }
        if let Some(outline) = node.find_mut("border_outline") {
            outline.color = Some(SELECTED_OUTLINE);
        }
        if let Some(image) = node.find_mut("image") {
            image.name = offer_slot(index).into();
        }
        let both = price.credits > 0 && price.points > 0;
        let credits_field = if both { "amount_text_left" } else { "amount_text_right" };
        if price.credits > 0
            && let Some(n) = node.find_mut(credits_field)
        {
            n.caption = price.credits.to_string();
        }
        if price.points > 0 {
            if let Some(n) = node.find_mut("amount_text_right") {
                n.caption = price.points.to_string();
            }
            if let Some(n) = node.find_mut("currency_indicator_bitmap_right") {
                n.style = super::price::icon_style(price.points_type, false);
            }
        }
        node
    }

    pub fn set_product(&mut self, product: Option<&Product>) {
        let Some(view) = self.window.root.find_mut("productViewWidget") else { return };
        let teaser = self.teaser.clone();
        if let Some(preview) = view.find_mut(PREVIEW) {
            match (&teaser, product) {
                (Some(url), None) => set_var(preview, "asset_uri", url),
                _ => {
                    preview.vars.remove("asset_uri");
                }
            }
        }
        let (name, description) = match product {
            Some(p) => (p.name.clone(), p.description.clone()),
            None => (String::new(), self.page_description.clone()),
        };
        let in_room = product.is_some_and(|p| p.in_room);
        let color = if in_room { PRODUCT_TEXT_ON_ROOM } else { PRODUCT_TEXT };
        for (field, text) in [("ctlg_product_name", name), ("ctlg_description", description)] {
            if let Some(n) = view.find_mut(field) {
                n.caption = text;
                set_var(n, "text_color", color);
            }
        }
        for name in std::iter::once("room_canvas_container").chain(ROTATE) {
            if let Some(n) = view.find_mut(name) {
                n.visible = in_room;
            }
        }
        if let Some(main) = view.children.first_mut() {
            main.children.retain(|c| &*c.name != "price_badge");
            if let Some(product) = product {
                let mut badge = self.templates.badge.clone();
                badge.name = "price_badge".into();
                badge.color = Some(badge_color(&product.price));
                if let Some(holder) = badge.find_mut("price_box_new") {
                    holder.children = vec![fill_price(&self.templates.price, &product.price)];
                }
                main.children.push(badge);
            }
        }
        let selected = product.is_some();
        self.window.show("selection_information", !selected);
        self.window.show("default_buttons", selected);
        if let Some(product) = product {
            self.window.show("gift_button", !product.rent);
            self.window.enable("gift_button", product.giftable);
            self.window.enable("buy_button", true);
        }
        self.window.arrange();
        self.place_badge();
    }

    fn place_badge(&mut self) {
        let Some(main) = self.window.root.find_mut("productViewWidget").and_then(|v| v.children.first_mut()) else { return };
        let canvas = main.find("room_canvas_container").map_or(main.rect, |c| c.rect);
        if let Some(badge) = main.children.iter_mut().find(|c| &*c.name == "price_badge") {
            badge.rect.x = canvas.x + canvas.w - BADGE_MARGIN - badge.rect.w;
            badge.rect.y = canvas.y + canvas.h - (badge.rect.h + BADGE_MARGIN);
        }
    }

    pub fn canvas_rect(&self) -> Option<ui::skin::Rect> {
        self.window.rect_of(CANVAS)
    }

    pub fn set_rotatable(&mut self, rotatable: bool) {
        for name in ROTATE {
            self.window.enable(name, rotatable);
        }
    }
}
