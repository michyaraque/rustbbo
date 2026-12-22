use proto::messages::{CatalogOffer, FrontPageTarget};
use ui::layout::localize;

use super::avatar_preview::{Outfit, Turn};
use super::price::Price;
use super::pictures::{Drawings, Picture, Pictures, Stance};
use super::product::{Pricing, WALL, addon, catalogue_url, furni_of, is_badge, is_chat_style, is_wall, main_product, offer_name, pricing, product_furni};
use super::product_images::product_image;
use super::search::{SEARCH_PAGE, results_page, search};
use super::shelf::Shelf;
use super::trophy::{COLOURS, TrophyPicker};
use super::view::{
    BUNDLE_SLOT, CatalogView, CellWidth, Counter, Featured, HEADER_DESCRIPTION, HEADER_IMAGE, Header, OfferCard, Preview, Product, RowView, SONG_WIDGET, TEASER, TROPHY_WIDGET,
    bundle_slot, image_field, offer_slot, text_field,
};
use super::{
    BUNDLE_SCROLL, Catalog, FLOOR_PATTERN, FRONT_LAYOUTS, IMAGE_LIBRARY, LANDSCAPE, PREVIEW_DIRECTION, SEARCH_HEADER, WALLPAPER, WALL_MIRRORED,
};
use crate::host::Ctx;
use crate::scene::preview::RoomPreview;
use crate::search::fuzzy::Query;

const SURFACES: [i32; 3] = [WALLPAPER, FLOOR_PATTERN, LANDSCAPE];
const BUILDER_ICON: &str = "icon_193.png";

fn preview_of(shelf: &Shelf, drawings: &mut Drawings, pictures: &Pictures, base: &str, offer: &CatalogOffer) -> Preview {
    if let Some(name) = product_image(&offer.localization) {
        return Preview::Image(Some(format!("{base}{name}.gif")));
    }
    let product = match pricing(offer) {
        Pricing::Bundle => return Preview::Bundle,
        Pricing::Unknown => None,
        Pricing::Single | Pricing::Multi => main_product(offer),
    };
    let Some(product) = product else { return Preview::Image(None) };
    match product_furni(pictures.furnidata(), product) {
        Some(_) if shelf.open_surface().is_some() => Preview::Image(None),
        Some(furni) if product.kind == WALL && SURFACES.contains(&furni.special_type) => Preview::Surface,
        Some(_) => Preview::Item,
        None => {
            let picture = pictures.preview(offer, Stance::Smiling);
            let asset = picture.asset().map(str::to_string);
            drawings.show(TEASER.to_string(), picture);
            Preview::Image(asset)
        }
    }
}

impl Catalog {
    pub(super) fn load_page(&mut self, ctx: &mut Ctx, page_id: i32, offer_id: i32) {
        if self.page.as_ref().is_some_and(|p| p.page_id == page_id) || self.loading == Some(page_id) {
            if offer_id > -1
                && let Some(index) = self.page.as_ref().and_then(|p| p.offers.iter().position(|o| o.id == offer_id))
            {
                self.select(ctx, Some(index));
            }
            return;
        }
        if super::market::pages::private_page(page_id).is_some() {
            self.loading = None;
            self.page = Some(super::market::pages::private_catalog_page(page_id, self.mode.wire()));
            self.show_page(ctx);
            return;
        }
        self.request_page(ctx, page_id, offer_id);
    }
    pub(super) fn navigate(&mut self, ctx: &mut Ctx, page: Option<i32>) {
        if let Some(page) = page {
            self.load_page(ctx, page, -1);
        }
        self.refresh_tree(ctx);
    }
    pub(super) fn open_page(&mut self, ctx: &mut Ctx, name: &str) {
        let Some(nav) = self.navigation.as_mut() else { return };
        let page = match nav.find(|n| n.visible && n.page_name == name) {
            Some(path) => nav.open_at(&path),
            None => self.tab_index(0).and_then(|tab| self.navigation.as_mut()?.select_tab(tab)),
        };
        self.navigate(ctx, page);
    }
    pub(super) fn follow(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(item) = self.front_items.get(index) else { return };
        let target = item.target.clone();
        let Some(nav) = self.navigation.as_mut() else { return };
        let (path, offer) = match target {
            FrontPageTarget::Page(name) => (nav.find(|n| n.visible && n.page_name == name), -1),
            FrontPageTarget::Offer(id) => (nav.find(|n| n.visible && n.offer_ids.contains(&id)), id),
            FrontPageTarget::Product(_) | FrontPageTarget::Unknown(_) => (None, -1),
        };
        let Some(page) = path.and_then(|p| nav.open_at(&p)) else { return };
        self.load_page(ctx, page, offer);
        self.refresh_tree(ctx);
    }
    pub(super) fn refresh_tree(&mut self, ctx: &Ctx) {
        let (Some(nav), Some(view), Some(boot)) = (self.navigation.as_ref(), self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let base = catalogue_url(&boot.gamedata);
        self.rows = nav.rows();
        let rows: Vec<RowView> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let node = nav.node(&row.path)?;
                Some(RowView {
                    row: row.clone(),
                    title: node.localization.clone(),
                    icon: (node.icon > 0).then(|| format!("{base}icon_{}.png", node.icon)),
                    hovered: self.hovered == Some(i),
                })
            })
            .collect();
        view.set_rows(&rows);
        view.select_tab(nav.tab());
    }
    pub(super) fn rebuild_tabs(&mut self, ctx: &Ctx) {
        let (Some(nav), Some(view)) = (self.navigation.as_ref(), self.view.as_mut()) else { return };
        let titles: Vec<String> = nav.tabs().map(|(_, t)| t.localization.clone()).collect();
        view.set_tabs(&titles);
        self.refresh_tree(ctx);
    }
    pub(super) fn tab_index(&self, visible_index: usize) -> Option<usize> {
        self.navigation.as_ref()?.tabs().nth(visible_index).map(|(i, _)| i)
    }
    pub(super) fn show_page(&mut self, ctx: &mut Ctx) {
        let (Some(page), Some(view), Some(boot)) = (self.page.as_ref(), self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let (layout, page_id) = (page.layout.clone(), page.page_id);
        if let Some((code, name)) = super::special::layout(&layout).or_else(|| super::widgets::layout(&layout)).filter(|(code, _)| !view.knows(code))
            && let Some(root) = ctx.state.views.root(name, &boot.content.ui, &boot.gamedata.texts, &mut ctx.state.text, &[])
        {
            view.learn(&boot.content.ui.catalog, code, root);
        }
        let base = catalogue_url(&boot.gamedata);
        let image = |i: usize| page.images.get(i).filter(|n| !n.is_empty()).map(|n| format!("{base}{n}.gif"));
        let text = |i: usize| page.texts.get(i).map(|t| t.replace("\r\n", "\n")).unwrap_or_default();
        let node = self.navigation.as_ref().and_then(|nav| nav.page_node(page.page_id));
        let texts = &boot.gamedata.texts;
        let local = |t: &str| localize(t, |k| texts.get(k));
        let searching = page.page_id == SEARCH_PAGE;
        let title = match node {
            Some(n) => n.localization.clone(),
            None if searching => local(SEARCH_HEADER),
            None => String::new(),
        };
        let icon = match self.mode {
            super::mode::CatalogType::Builder => node.map(|_| format!("{base}{BUILDER_ICON}")),
            super::mode::CatalogType::Normal => node.filter(|n| n.icon > 0).map(|n| format!("{base}icon_{}.png", n.icon)),
        };
        let front = FRONT_LAYOUTS.contains(&page.layout.as_str());
        let code = page.layout.as_str();
        let header_text = text_field(code, 0) == Some(HEADER_DESCRIPTION);
        let description = match (front || !header_text, searching) {
            (true, _) => String::new(),
            (false, true) => self.search.describe(&local(&text(0))),
            (false, false) => text(0),
        };
        let header_image = image(0).filter(|_| image_field(code, 0) == Some(HEADER_IMAGE));
        view.set_header(Header { title: &title, icon, description: &description, image: header_image });
        if front {
            let items: Vec<Featured> = self
                .front_items
                .iter()
                .map(|i| Featured { title: i.name.clone(), image: (!i.image.is_empty()).then(|| format!("{IMAGE_LIBRARY}{}", i.image)) })
                .collect();
            view.show_front_page(&items, &text(1));
        } else {
            self.shelf = Shelf::new(code, &page.offers, &boot.gamedata);
            view.show_page(code, &[], image(1), &text(1));
            if let Some(root) = view.window.node_mut("layoutContainer") {
                super::widgets::pets::prune(root, &page.offers);
            }
            if self.shelf.groups_colours() {
                view.group_colours();
            }
            view.localize(code, &page.texts, &page.images, |name| format!("{base}{name}.gif"));
        }
        self.selected = None;
        self.extra.clear();
        self.fill_shelf(ctx);
        let (Some(page), Some(view)) = (self.page.as_ref(), self.view.as_mut()) else { return };
        let single_bundle = view.has(BUNDLE_SCROLL) && page.offers.len() == 1;
        if let Some(mut songs) = self.songs.take() {
            songs.stop(ctx);
        }
        if view.has(SONG_WIDGET) {
            view.prepare_songs();
            self.songs = Some(super::song_preview::SongPreview::default());
        }
        self.trophies = view.has(TROPHY_WIDGET).then(|| TrophyPicker::new(page.offers.iter().map(|o| o.localization.as_str())));
        self.recolor = view.has(super::recolor::WIDGET).then(super::recolor::Recolor::default);
        if self.recolor.is_some() && !page.offers.is_empty() {
            self.select(ctx, Some(0));
        } else if let Some(picker) = self.trophies.as_ref() {
            view.set_models(page.offers.len() > 1);
            view.set_colours(&COLOURS, picker.grade());
            view.set_inscription("", false);
            let selected = picker.selected();
            self.select(ctx, selected);
        } else if let Some(group) = self.shelf.open_surface() {
            self.show_surface(ctx, group);
        } else if page.offer_id > -1 {
            let index = page.offers.iter().position(|o| o.id == page.offer_id);
            self.select(ctx, index);
        } else if single_bundle {
            self.select(ctx, Some(0));
        }
        if let Some(view) = self.view.as_mut() {
            self.market.open(ctx, &layout, page_id, &mut view.window);
            if self.mode == super::mode::CatalogType::Normal {
                self.club.open(ctx, &layout, page_id, &mut view.window);
                self.special.open(ctx, view);
            }
        }
        if let Some(view) = self.view.as_mut().filter(|v| v.has(super::room_ad::WIDGET)) {
            self.room_ads.open(ctx, &mut view.window);
        }
        if self.mode == super::mode::CatalogType::Normal {
            self.open_widgets(ctx);
        }
        self.builder_page_shown(ctx);
        self.market.changed = false;
        self.dirty = true;
    }
    fn card(&mut self, pictures: &Pictures, cell: usize, bundles: &mut usize) -> Option<OfferCard> {
        let page = self.page.as_ref()?;
        let offer = page.offers.get(self.shelf.offer_at(cell)?)?;
        let picture = if page.page_id == SEARCH_PAGE { pictures.search_result(offer) } else { pictures.offer(offer) };
        let counter = match pricing(offer) {
            Pricing::Multi => Counter::Copies(main_product(offer).map_or(1, |p| p.count)),
            Pricing::Bundle => {
                *bundles += 1;
                Counter::Bundle(*bundles)
            }
            Pricing::Single | Pricing::Unknown => Counter::Hidden,
        };
        let limited = main_product(offer).filter(|_| matches!(counter, Counter::Hidden | Counter::Copies(_))).and_then(|p| p.limited.clone());
        let card = OfferCard {
            price: Price::of(offer),
            club_level: offer.club_level,
            selected: false,
            picture: picture.asset().map(str::to_string),
            counter,
            addon: addon(offer),
            limited,
            width: if is_chat_style(offer) { CellWidth::Wide } else { CellWidth::Narrow },
        };
        self.drawings.show(offer_slot(cell), picture);
        Some(card)
    }

    fn fill_shelf(&mut self, ctx: &mut Ctx) {
        self.drawings.clear();
        let Some(boot) = ctx.state.boot.clone() else { return };
        let pictures = Pictures::new(&boot, &ctx.state.assets.aliases);
        let mut bundles = 0;
        let cards: Vec<OfferCard> = (0..self.shelf.cells().len()).filter_map(|cell| self.card(&pictures, cell, &mut bundles)).collect();
        for picture in cards.iter().filter_map(|card| card.picture.as_deref()) {
            ctx.state.assets.retry(picture);
        }
        if let Some(view) = self.view.as_mut() {
            view.set_cards(&cards);
        }
    }

    pub(super) fn select(&mut self, ctx: &Ctx, index: Option<usize>) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let Some(page) = self.page.as_ref() else { return };
        let offer = index.and_then(|i| page.offers.get(i));
        self.selected = index.filter(|_| offer.is_some());
        if let Some(index) = self.selected {
            self.shelf.remember_surface(index);
        }
        let pictures = Pictures::new(boot, &ctx.state.assets.aliases);
        self.drawings.remove(TEASER);
        self.drawings.remove(BUNDLE_SLOT);
        let worn = offer.filter(|_| self.view.as_ref().is_some_and(CatalogView::has_room)).and_then(|o| Outfit::of(&boot.gamedata.furnidata, o));
        match worn {
            Some(_) => self.widgets.avatar.redress(),
            None => self.widgets.avatar.reset(),
        }
        let worn = worn.map(Preview::Avatar);
        self.preview = worn.or_else(|| offer.map(|o| preview_of(&self.shelf, &mut self.drawings, &pictures, &catalogue_url(&boot.gamedata), o)));
        let Some(view) = self.view.as_mut() else { return };
        let multiple = super::amount::flag(&boot.gamedata, super::MULTIPLE_PURCHASE) && self.mode != super::mode::CatalogType::Builder;
        self.bundle = multiple && offer.is_some_and(|o| o.bundle_allowed) && view.window.root.find("totalPriceWidget").is_some();
        self.quantity.reset(self.ruleset.as_ref());
        view.select_offer(self.selected.and_then(|i| self.shelf.cell_of(i)));
        self.direction = PREVIEW_DIRECTION;
        let always_turns = matches!(self.preview, Some(Preview::Avatar(_))) || offer.is_some_and(is_wall);
        self.rotatable = always_turns.then_some(true);
        if let Some(product) = offer.filter(|o| is_wall(o)).and_then(main_product) {
            self.extra = product.extra.clone();
        }
        let product = offer.zip(self.preview.clone()).map(|(o, preview)| {
            let furni = furni_of(&boot.gamedata, o).filter(|_| pricing(o) != Pricing::Bundle);
            Product {
                name: offer_name(&boot.gamedata, &boot.content.products, o),
                description: furni.map(|f| f.description.to_string()).unwrap_or_default(),
                price: Price::of(o),
                giftable: o.giftable,
                rent: o.rent,
                preview,
                price_on_product: !self.bundle,
            }
        });
        if offer.is_some() && view.has(TROPHY_WIDGET) {
            view.clear_teaser();
        }
        view.set_product(product.as_ref());
        view.show_extra(offer.and_then(|o| pictures.extra(o)).as_ref());
        if let (Some(songs), Some(offer)) = (self.songs.as_mut(), offer) {
            let extra = main_product(offer).map_or("", |product| product.extra.as_str());
            if !extra.is_empty() {
                view.offer_song();
            }
            songs.pick(extra);
        }
        if view.has(BUNDLE_SCROLL) || self.preview == Some(Preview::Bundle) {
            let bundled = offer.into_iter().flat_map(|o| o.products.iter().filter(|p| !is_badge(p)));
            let cells: Vec<(i32, Picture)> = bundled.map(|p| (p.count, pictures.product(p))).collect();
            let products: Vec<(i32, Option<String>)> =
                cells.iter().map(|(count, picture)| (*count, picture.asset().map(str::to_string))).collect();
            view.set_bundle_products(&products);
            for (i, (_, picture)) in cells.into_iter().enumerate() {
                self.drawings.show(bundle_slot(i), picture);
            }
        }
        self.recolor_offer(ctx);
        self.show_colour_group();
        self.refresh_bundle(ctx);
        self.widgets_selected(ctx);
        self.refresh_builder_widget(ctx);
    }

    pub(super) fn show_surface(&mut self, ctx: &mut Ctx, group: usize) {
        let picked = self.shelf.show_surface(group);
        if let Some(view) = self.view.as_mut() {
            view.select_surface(group);
        }
        self.fill_shelf(ctx);
        self.select(ctx, picked);
        self.dirty = true;
    }

    fn show_colour_group(&mut self) {
        let (Some(palette), Some(view)) = (self.shelf.palette(self.selected), self.view.as_mut()) else { return };
        let cells = super::view::Cells { assets: super::recolor::CELL_ASSETS, size: Some(super::recolor::CELL_SIZE) };
        view.set_colour_cells(&palette.colours, Some(palette.chosen), cells);
    }

    pub(super) fn pick_group_colour(&mut self, ctx: &mut Ctx, colour: usize) {
        let Some(picked) = self.selected.and_then(|offer| self.shelf.pick_colour(offer, colour)) else { return };
        self.fill_shelf(ctx);
        self.select(ctx, Some(picked));
        self.dirty = true;
    }

    fn recolor_offer(&mut self, ctx: &Ctx) {
        let (Some(recolor), Some(page), Some(boot)) = (self.recolor.as_mut(), self.page.as_ref(), ctx.state.boot.as_ref()) else { return };
        let gamedata = &boot.gamedata;
        let offer = self.selected.and_then(|i| page.offers.get(i));
        let class = offer.and_then(|o| furni_of(gamedata, o)).map(|f| f.classname.clone());
        let colours = class.map_or_else(Vec::new, |c| crate::imaging::recolor_palette::palette(&gamedata.variables, &c));
        if recolor.offer(colours).is_some() {
            self.extra = recolor.extra_for(&recolor.colours).unwrap_or_default();
        } else if !offer.is_some_and(is_wall) {
            self.extra.clear();
        }
        self.show_palette();
    }

    pub(super) fn pick_colour(&mut self, index: usize) {
        let Some(recolor) = self.recolor.as_mut() else { return };
        if recolor.pick(index).is_some() {
            self.extra = recolor.extra_for(&recolor.colours).unwrap_or_default();
        }
        self.show_palette();
        self.dirty = true;
    }

    fn show_palette(&mut self) {
        let (Some(recolor), Some(view)) = (self.recolor.as_ref(), self.view.as_mut()) else { return };
        let cells = super::view::Cells { assets: super::recolor::CELL_ASSETS, size: Some(super::recolor::CELL_SIZE) };
        view.set_colour_cells(&recolor.colours, recolor.chosen(), cells);
    }

    pub(super) fn press_offer(&mut self, ctx: &mut Ctx, cell: usize) {
        let (Some(page), Some(index)) = (self.page.as_ref(), self.shelf.offer_at(cell)) else { return };
        let Some(offer_id) = page.offers.get(index).map(|o| o.id) else { return };
        if page.page_id != SEARCH_PAGE || self.search.is_resolved(offer_id) {
            self.select(ctx, Some(index));
            return;
        }
        self.selected = Some(index);
        if let Some(view) = self.view.as_mut() {
            view.select_offer(Some(cell));
        }
        if self.search.request(offer_id) {
            ctx.send("GetProductOffer", |w| {
                w.int(offer_id);
            });
        }
    }
    pub(super) fn run_search(&mut self, ctx: &mut Ctx, typed: &str) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(nav) = self.navigation.as_mut() else { return };
        let builder = self.mode == super::mode::CatalogType::Builder;
        let mut query = Query::new(typed);
        let results = search(&boot.gamedata.furnidata, &boot.content.products, nav, &mut query, builder);
        nav.filter(&mut query, &results.lines, &results.pages);
        if let Some(current) = self.page.as_ref().map(|p| p.page_id).filter(|&id| super::market::has_layout(id) && id != 0) {
            self.search.previous_page = Some(current);
        }
        self.search.found(results.hits.len(), typed);
        self.loading = None;
        self.page = Some(results_page(&results.hits, self.mode.wire()));
        self.show_page(ctx);
        self.refresh_tree(ctx);
    }
    pub(super) fn clear_search(&mut self, ctx: &mut Ctx) {
        let Some(previous) = self.search.previous_page.take() else { return };
        let Some(nav) = self.navigation.as_mut() else { return };
        let page = nav.find(|n| n.page_id == previous).and_then(|path| nav.open_at(&path));
        self.navigate(ctx, page);
    }
    pub(super) fn rotate(&mut self, ctx: &mut Ctx, left: bool) {
        if self.turn_avatar(if left { Turn::Left } else { Turn::Right }) {
            return;
        }
        let (Some(page), Some(boot)) = (self.page.as_ref(), ctx.state.boot.clone()) else { return };
        let Some(offer) = self.selected.and_then(|i| page.offers.get(i)) else { return };
        if is_wall(offer) {
            self.direction = if self.direction == WALL_MIRRORED { PREVIEW_DIRECTION } else { WALL_MIRRORED };
            return;
        }
        let Some(kind) = furni_of(&boot.gamedata, offer) else { return };
        let allowed = RoomPreview::allowed_directions(&mut ctx.state.assets, &boot.gamedata, &kind.classname);
        self.direction = assets::furni::rotate_direction(&allowed, self.direction, left);
    }
}
