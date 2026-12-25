use proto::messages::LimitedEdition;
use ui::arrange::VERTICAL_SPACING;
use ui::layout::Node;

use super::{
    CANVAS, SONG_WIDGET, CatalogView, CellWidth, Counter, Featured, OfferCard, PREVIEW, PREVIEW_ACTION, PREVIEW_ZOOM, ROOM, Preview, Product, ROTATE, bundle_slot, offer_slot, set_var,
};
use crate::content::CatalogLayouts;
use crate::imaging::item_overlay::Mark;
use crate::modules::game_catalog::price::{Price, fill_price};
use crate::modules::game_catalog::product::Addon;
use crate::session::activity_points::SILVER;

const SELECTED_OUTLINE: u32 = 0x63C5E9;
const PRODUCT_TEXT: &str = "0x000000";
const PRODUCT_TEXT_ON_ROOM: &str = "0xffffff";
const BADGE_MARGIN: i32 = 6;
const BADGE_CREDITS: u32 = 0xE4C57D;
const BADGE_DUCKETS: u32 = 0xABC6D7;
const BADGE_POINTS: u32 = 0x89D3C8;
const BADGE_SILVER: u32 = 0xF0F0F0;
const DUCKETS: i32 = 0;
const FEATURED_ITEMS: usize = 4;
const COLOUR_GRID_INSET: i32 = 6;
const CLUB_LEVEL: i32 = 1;
const VIP_LEVEL: i32 = 2;
const CLUB_ICON: i32 = 11;
const VIP_ICON: i32 = 12;
const CLUB_ICON_SHIFT: i32 = 3;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceEdge {
    Top,
    Bottom,
}
pub const TROPHY_WIDGET: &str = "trophyWidget";
const EMBEDDED: &str = "EMBEDDED";
const PALETTE: &str = "palette";
const GRID_LAYOUTS: [&str; 10] = [
    "default_3x3",
    "default_3x3_extrainfo",
    "default_3x3_color_grouping",
    "bots",
    "pixeleffects",
    "sold_ltd_items",
    "badge_display",
    "guild_custom_furni",
    "petcustomization",
    "soundmachine",
];
const ALIASED_LAYOUTS: [(&str, &str); 1] = [("niko", "monkey")];
const DEAL_BACKGROUND: &str = "ctlg_dyndeal_background";
const GROUPED_GRID_HEIGHT: i32 = 61;
const GROUPED_GAP: i32 = 3;
const GROUPED_COLOURS: (i32, i32) = (360, 91);
const HIDDEN_PAGE_PARTS: [&str; 7] = [
    "activityPointDisplayWidget",
    "specialInfoWidget",
    "limitedItemWidget",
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

pub(super) fn product_view(root: &mut Node) -> Option<&mut Node> {
    let name = if root.find(SONG_WIDGET).is_some() { SONG_WIDGET } else { "productViewWidget" };
    root.find_mut(name)
}

pub(super) fn product_panel(view: &mut Node) -> Option<&mut Node> {
    if view.has_tag(EMBEDDED) { Some(view) } else { view.children.first_mut() }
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

pub(super) fn assemble_page(layouts: &CatalogLayouts, mut page: Node, builder: bool) -> Node {
    attach(&mut page, "productViewWidget", &layouts.product_view.root, true);
    attach(&mut page, "itemGridWidget", &layouts.item_grid.root, true);
    if let Some(cells) = page.find_mut("itemGrid").and_then(|g| g.find_tag_mut("_ITEMGRID")) {
        set_var(cells, VERTICAL_SPACING, "0");
    }
    attach(&mut page, "purchaseWidget", &layouts.purchase.root, false);
    attach(&mut page, "colourGridWidget", &layouts.colour_grid.root, true);
    if let Some(widget) = page.find_mut("colourGridWidget") {
        let (w, h) = (widget.rect.w, widget.rect.h);
        if let Some(grid) = widget.find_mut("colourGrid") {
            grid.resize(w - COLOUR_GRID_INSET, h - COLOUR_GRID_INSET);
        }
    }
    if let Some(palette) = page.find_mut(PALETTE) {
        let (w, h) = (palette.rect.w, palette.rect.h);
        if let Some(first) = palette.children.first_mut() {
            first.resize(w, h);
        }
        if let Some(grid) = palette.find_mut("colourGrid") {
            grid.resize(w - COLOUR_GRID_INSET, h - COLOUR_GRID_INSET);
        }
    }
    for name in HIDDEN_PAGE_PARTS {
        if let Some(n) = page.find_mut(name) {
            n.visible = false;
        }
    }
    if builder {
        super::builder::attach_builder(&mut page, layouts);
    }
    if let Some(view) = page.find_mut("productViewWidget") {
        for name in HIDDEN_PRODUCT_PARTS {
            if let Some(n) = view.find_mut(name) {
                n.visible = false;
            }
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

fn show_club_level(icon: &mut Node, level: i32) {
    icon.visible = matches!(level, CLUB_LEVEL | VIP_LEVEL);
    match level {
        CLUB_LEVEL => {
            icon.style = CLUB_ICON;
            icon.rect.x += CLUB_ICON_SHIFT;
        }
        VIP_LEVEL => icon.style = VIP_ICON,
        _ => {}
    }
}

fn badge_color(price: &Price) -> u32 {
    match (price.points, price.points_type) {
        (0, _) => BADGE_CREDITS,
        (_, SILVER) => BADGE_SILVER,
        (_, DUCKETS) if price.credits == 0 => BADGE_DUCKETS,
        _ => BADGE_POINTS,
    }
}

fn show_picture(cell: &mut Node, slot: String, picture: Option<&str>) {
    let Some(image) = cell.find_mut("image") else { return };
    image.name = slot.into();
    if let Some(asset) = picture {
        set_var(image, "asset_uri", asset);
    }
}

fn layout_name(code: &str) -> &str {
    ALIASED_LAYOUTS.iter().find(|(alias, _)| *alias == code).map_or(code, |(_, layout)| layout)
}

fn widen(cell: &mut Node) {
    if cell.find("image_wide").is_none() {
        return;
    }
    let (width, height) = (cell.width_limits.1, cell.rect.h);
    cell.resize(width, height);
    for (container, visible) in [("wide_container", true), ("small_container", false)] {
        if let Some(n) = cell.find_mut(container) {
            n.visible = visible;
        }
    }
    if let Some(n) = cell.find_mut("image") {
        n.name = "image_narrow".into();
    }
    if let Some(n) = cell.find_mut("image_wide") {
        n.name = "image".into();
    }
}

fn show_copies(cell: &mut Node, copies: i32) {
    if let Some(n) = cell.find_mut("multiContainer") {
        n.visible = true;
    }
    if let Some(n) = cell.find_mut("multiCounter") {
        n.caption = format!("x{copies}");
    }
}

fn show_addon(cell: &mut Node, addon: Addon) {
    let Some(n) = cell.find_mut("badge_add_on") else { return };
    let (asset, (width, height)) = match addon {
        Addon::Badge => ("catalog_icon_badge_included", (10, 10)),
        Addon::NinjaEffect => ("catalog_icon_ninja_effect_included", (11, 14)),
    };
    n.visible = true;
    n.resize(width, height);
    set_var(n, "asset_uri", asset);
}

fn group_colours(page: &mut Node) {
    let Some(grid) = page.find_mut("itemGridWidget") else { return };
    let (x, y, width) = (grid.rect.x, grid.rect.y, grid.rect.w);
    grid.resize(width, GROUPED_GRID_HEIGHT);
    let Some(colours) = page.find_mut("colourGridWidget") else { return };
    colours.visible = true;
    (colours.rect.x, colours.rect.y) = (x, y + GROUPED_GRID_HEIGHT + GROUPED_GAP);
    colours.resize(GROUPED_COLOURS.0, GROUPED_COLOURS.1);
    if let Some(first) = colours.children.first_mut() {
        first.resize(GROUPED_COLOURS.0, GROUPED_COLOURS.1);
    }
    if let Some(cells) = colours.find_mut("colourGrid") {
        cells.resize(GROUPED_COLOURS.0 - COLOUR_GRID_INSET, GROUPED_COLOURS.1 - COLOUR_GRID_INSET);
    }
}

impl CatalogView {
    fn page_template(&self, code: &str) -> Node {
        let code = layout_name(code);
        if let Some((_, page)) = self.templates.pages.iter().find(|(known, _)| *known == code) {
            return page.clone();
        }
        let mut page = self.templates.page.clone();
        if !GRID_LAYOUTS.contains(&code) {
            page.children.clear();
        }
        page
    }
    pub fn knows(&self, code: &str) -> bool {
        self.templates.pages.iter().any(|(known, _)| *known == code)
    }
    pub fn learn(&mut self, layouts: &CatalogLayouts, code: &'static str, root: Node) {
        self.templates.pages.push((code, assemble_page(layouts, root, self.builder)));
    }
    pub fn plain_cell(&self, name: &str, picture: Option<&str>, bundled: Option<usize>) -> Node {
        let mut node = self.templates.grid_plain.clone();
        node.name = name.into();
        for part in GRID_HIDDEN {
            if let Some(n) = node.find_mut(part) {
                n.visible = false;
            }
        }
        if let Some(hilight) = node.find_tag_mut("ITEM_HILIGHT") {
            hilight.visible = false;
        }
        if let Some(outline) = node.find_mut("border_outline") {
            outline.color = Some(SELECTED_OUTLINE);
        }
        show_picture(&mut node, format!("{name}:picture"), picture);
        if let Some(counter) = node.find_mut("bundleCounter") {
            counter.caption = bundled.map(|count| count.to_string()).unwrap_or_default();
        }
        node
    }
    pub fn group_colours(&mut self) {
        if let Some(page) = self.window.node_mut("layoutContainer") {
            group_colours(page);
        }
    }
    pub fn set_cards(&mut self, cards: &[OfferCard]) {
        let items: Vec<Node> = cards.iter().enumerate().map(|(i, card)| self.grid_item(i, card)).collect();
        if let Some(grid) = self.window.root.find_mut("itemGrid").and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = items;
        }
        self.window.arrange();
    }
    pub fn show_page(&mut self, code: &str, offers: &[OfferCard], teaser: Option<String>, description: &str) {
        let page = self.page_template(code);
        self.place_page(page);
        self.set_cards(offers);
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
    pub fn select_offer(&mut self, index: Option<usize>) {
        let Some(grid) = self.window.root.find_mut("itemGrid").and_then(|g| g.find_tag_mut("_ITEMGRID")) else { return };
        for (i, item) in grid.children.iter_mut().enumerate() {
            if let Some(hilight) = item.find_tag_mut("ITEM_HILIGHT") {
                hilight.visible = Some(i) == index;
            }
        }
    }
    pub(super) fn grid_item(&self, index: usize, card: &OfferCard) -> Node {
        let price = &card.price;
        let mut node = match (price.credits > 0, price.points > 0) {
            _ if self.builder => self.templates.grid_plain.clone(),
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
        if let Some(icon) = node.find_mut("clubLevelIcon") {
            show_club_level(icon, card.club_level);
        }
        if let Some(outline) = node.find_mut("border_outline") {
            outline.color = Some(SELECTED_OUTLINE);
        }
        if card.width == CellWidth::Wide {
            widen(&mut node);
        }
        show_picture(&mut node, offer_slot(index), card.picture.as_deref());
        match card.counter {
            Counter::Hidden => {}
            Counter::Copies(copies) => show_copies(&mut node, copies),
            Counter::Bundle(number) => {
                if let Some(n) = node.find_mut("bundleCounter") {
                    n.caption = number.to_string();
                }
            }
        }
        if let Some(addon) = card.addon {
            show_addon(&mut node, addon);
        }
        if let Some(limited) = &card.limited {
            self.show_limited(&mut node, limited);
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
                n.style = self.currency.style(price.points_type, false);
            }
        }
        node
    }
    fn show_limited(&self, cell: &mut Node, limited: &LimitedEdition) {
        if let Some(n) = cell.find_mut("unique_item_background_bitmap") {
            n.visible = true;
        }
        self.templates.overlays.mark_named(cell, "unique_item_overlay_container", Some(Mark::Limited { serial: limited.series_size, series: limited.series_size }));
        if let Some(n) = cell.find_mut("unique_item_sold_out_bitmap") {
            n.visible = limited.items_left == 0;
        }
    }
    pub fn set_product(&mut self, product: Option<&Product>) {
        self.set_product_view(product);
        self.set_simple_price(product);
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
    fn price_badge(&self, price: &Price) -> Node {
        let mut badge = self.templates.badge.clone();
        badge.name = "price_badge".into();
        badge.color = Some(badge_color(price));
        if let Some(holder) = badge.find_mut("price_box_new") {
            holder.children = vec![fill_price(&self.templates.price, price, &self.currency)];
        }
        badge
    }
    fn set_simple_price(&mut self, product: Option<&Product>) {
        self.anchor_badge(product, "simplePriceWidget", "fake_productimage", true);
        self.anchor_badge(product, TROPHY_WIDGET, PREVIEW, false);
    }
    pub fn price_teaser(&mut self, widget: &str, price: Option<&Price>, edge: PriceEdge) {
        let badge = price.map(|price| self.price_badge(price));
        let Some(widget) = self.window.root.find_mut(widget) else { return };
        widget.children.retain(|c| &*c.name != "price_badge");
        let (Some(mut badge), Some(teaser)) = (badge, widget.find(PREVIEW).map(|n| n.rect)) else { return };
        badge.rect.x = teaser.x + teaser.w - BADGE_MARGIN - badge.rect.w;
        badge.rect.y = match edge {
            PriceEdge::Top => teaser.y + BADGE_MARGIN,
            PriceEdge::Bottom => teaser.y + teaser.h - badge.rect.h - BADGE_MARGIN,
        };
        widget.children.push(badge);
        self.window.arrange();
    }
    fn anchor_badge(&mut self, product: Option<&Product>, widget: &str, anchor: &str, top: bool) {
        let badge = product.filter(|_| !self.builder).map(|p| self.price_badge(&p.price));
        let Some(widget) = self.window.root.find_mut(widget) else { return };
        widget.children.retain(|c| &*c.name != "price_badge");
        let Some(mut badge) = badge else { return };
        if let Some(anchor) = widget.find(anchor).map(|n| n.rect) {
            badge.rect.x = anchor.x + anchor.w - badge.rect.w;
            badge.rect.y = if top { anchor.y } else { anchor.y + anchor.h - badge.rect.h };
        }
        widget.children.push(badge);
    }
    fn set_product_view(&mut self, product: Option<&Product>) {
        let badge = product.filter(|p| p.price_on_product && !self.builder).map(|p| self.price_badge(&p.price));
        let Some(view) = product_view(&mut self.window.root) else { return };
        let image = match product.map(|p| &p.preview) {
            None => self.teaser.as_deref(),
            Some(Preview::Image(image)) => image.as_deref(),
            Some(Preview::Bundle) => Some(DEAL_BACKGROUND),
            Some(Preview::Item | Preview::Avatar(_) | Preview::Surface) => None,
        };
        if let Some(preview) = view.find_mut(PREVIEW) {
            match image {
                Some(asset) => set_var(preview, "asset_uri", asset),
                None => {
                    preview.vars.remove("asset_uri");
                }
            }
        }
        if let Some(grid) = view.find_mut("bundleGrid") {
            grid.visible = product.is_some_and(|p| p.preview == Preview::Bundle);
        }
        let (name, description) = match product {
            Some(p) => (p.name.clone(), p.description.clone()),
            None => (String::new(), self.page_description.clone()),
        };
        let room_canvas = view.find(ROOM).is_some();
        let in_room = room_canvas && product.is_some_and(|p| matches!(p.preview, Preview::Item | Preview::Avatar(_) | Preview::Surface));
        let worn = room_canvas && product.is_some_and(|p| matches!(p.preview, Preview::Avatar(_)));
        let rotates = worn || product.is_some_and(|p| p.preview == Preview::Item);
        let color = if in_room { PRODUCT_TEXT_ON_ROOM } else { PRODUCT_TEXT };
        for (field, text) in [("ctlg_product_name", name), ("ctlg_description", description)] {
            if let Some(n) = view.find_mut(field) {
                n.caption = text;
                set_var(n, "text_color", color);
            }
        }
        let shown = [(ROOM, in_room), (PREVIEW_ACTION, worn), (PREVIEW_ZOOM, worn)];
        for (name, shown) in shown.into_iter().chain(ROTATE.map(|name| (name, rotates))) {
            if let Some(n) = view.find_mut(name) {
                n.visible = shown;
            }
        }
        if let Some(main) = product_panel(view) {
            main.children.retain(|c| &*c.name != "price_badge");
            main.children.extend(badge);
        }
    }
    pub(super) fn place_badge(&mut self) {
        let Some(main) = product_view(&mut self.window.root).and_then(product_panel) else { return };
        let canvas = main.find(ROOM).map_or(main.rect, |c| c.rect);
        if let Some(badge) = main.children.iter_mut().find(|c| &*c.name == "price_badge") {
            badge.rect.x = canvas.x + canvas.w - BADGE_MARGIN - badge.rect.w;
            badge.rect.y = canvas.y + canvas.h - (badge.rect.h + BADGE_MARGIN);
        }
    }
    pub fn set_bundle_products(&mut self, products: &[(i32, Option<String>)]) {
        let items: Vec<Node> = products
            .iter()
            .enumerate()
            .map(|(i, (count, picture))| {
                let mut node = self.templates.grid_plain.clone();
                node.name = format!("bundle_item_{i}").into();
                for name in GRID_HIDDEN {
                    if let Some(n) = node.find_mut(name) {
                        n.visible = false;
                    }
                }
                if let Some(hilight) = node.find_tag_mut("ITEM_HILIGHT") {
                    hilight.visible = false;
                }
                show_picture(&mut node, bundle_slot(i), picture.as_deref());
                if *count > 1 {
                    show_copies(&mut node, *count);
                }
                node
            })
            .collect();
        if let Some(grid) = self.window.root.find_mut("bundleGrid").and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = items;
        }
        self.window.arrange();
    }
    pub fn has(&self, name: &str) -> bool {
        self.window.root.find(name).is_some()
    }
    pub fn has_room(&self) -> bool {
        self.has(ROOM)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    #[test]
    fn aliased_layouts_take_the_page_of_their_original() {
        assert_eq!(layout_name("niko"), "monkey");
        assert_eq!(layout_name("pets2"), "pets2");
        assert!(GRID_LAYOUTS.contains(&"sold_ltd_items") && !GRID_LAYOUTS.contains(&"pets"));
    }

    #[test]
    fn chat_styles_use_the_wide_half_of_the_cell() {
        let containers = vec![named("small_container", vec![named("image", Vec::new())]), named("wide_container", vec![named("image_wide", Vec::new())])];
        let mut cell = Node { width_limits: (53, 73), ..named("", containers) };
        cell.resize(53, 60);
        widen(&mut cell);
        show_picture(&mut cell, offer_slot(0), Some("style"));
        assert_eq!((cell.rect.w, cell.children[0].visible, cell.children[1].visible), (73, false, true));
        assert_eq!(cell.children[1].children[0].var("asset_uri"), Some("style"));
    }

    #[test]
    fn the_picture_and_the_copies_fill_their_places() {
        let mut cell = named("", vec![named("image", Vec::new()), named("multiContainer", vec![named("multiCounter", Vec::new())])]);
        show_picture(&mut cell, offer_slot(3), None);
        show_copies(&mut cell, 5);
        assert_eq!((&*cell.children[0].name, cell.children[0].var("asset_uri")), ("offer_icon_3", None));
        assert_eq!(cell.children[1].children[0].caption, "x5");
    }
}
