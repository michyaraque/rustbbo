use proto::messages::{GetNftStoreOffers, NftStoreOffer, Wallet};

use super::cells::{Cells, Face, Mark, Palette};
use super::navigation::Navigation;
use super::nodes;
use super::stage::{Slots, Stage, text, with_catalogue};
use super::treasure;
use crate::collectibles::names::{CLOTHING, FLOOR_ITEM, PET, WALL_ITEM, item_name};
use crate::collectibles::preview::{ProductPreview, icon};
use crate::collectibles::purchase::CollectiblePurchase;
use crate::host::{Ctx, Event, State};
use crate::imaging::turning::{LOADING, LOADING_SPEED, STAR, STAR_SPEED, Turning};
use crate::session::activity_points::EMERALD;
use crate::session::wallet::Shortage;
use crate::windows::view_panel::has;

pub const CONTAINER: &str = "shopContainer";
const CONTENT: &str = "collection_content";
const ROW: &str = "shop_category:";
const CELL: &str = "shop_item:";
const GRID: &str = "itemgrid_shop";
const PREVIEW_SLOT: &str = "shop_preview";
const BUY: &str = "buy_button";
const DUCKETS: i32 = 0;

pub struct Shop {
    navigation: Navigation,
    cells: Cells,
    preview: ProductPreview,
    star: Turning,
    loading: Turning,
    offers: Vec<NftStoreOffer>,
    categories: Vec<Vec<usize>>,
    awaited: bool,
    ready: bool,
}

fn category(product_type: i16) -> &'static str {
    match product_type {
        FLOOR_ITEM | WALL_ITEM => "shop.furni.title",
        CLOTHING => "shop.clothes.title",
        PET => "shop.pets.title",
        _ => "product.type.other",
    }
}

fn categories(offers: &[NftStoreOffer], title: impl Fn(&str) -> String) -> Vec<(String, Vec<usize>)> {
    let mut found: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, offer) in offers.iter().enumerate() {
        let title = title(category(offer.item.product_type));
        match found.iter_mut().find(|(known, _)| *known == title) {
            Some((_, members)) => members.push(index),
            None => found.push((title, vec![index])),
        }
    }
    found
}

impl Shop {
    pub fn new(ctx: &mut Ctx, stage: &mut Stage) -> Option<Self> {
        let root = stage.root()?;
        let navigation = Navigation::new(root, ROW)?;
        let cells = Cells::new(root, GRID, CELL)?;
        let mut star = Turning::new(STAR, STAR_SPEED);
        let mut loading = Turning::new(LOADING, LOADING_SPEED);
        star.attach(root);
        loading.attach(root);
        ProductPreview::prepare(root, PREVIEW_SLOT);
        let mut preview = ProductPreview::new(PREVIEW_SLOT);
        preview.show_placeholder(root);
        stage.set_ready(false);
        ctx.post(&GetNftStoreOffers);
        Some(Self { navigation, cells, preview, star, loading, offers: Vec::new(), categories: Vec::new(), awaited: true, ready: false })
    }

    pub fn receive(&mut self, ctx: &mut Ctx, stage: &mut Stage, offers: Vec<NftStoreOffer>) {
        if !std::mem::take(&mut self.awaited) {
            return;
        }
        let found = categories(&offers, |key| text(ctx.state, key));
        self.offers = offers;
        let navigation = &mut self.navigation;
        self.categories = found
            .into_iter()
            .map(|(title, members)| {
                stage.with(|root| navigation.push(root, title, |_| {}));
                members
            })
            .collect();
        let any = !self.categories.is_empty();
        if any {
            self.activate(ctx, stage, 0);
        }
        self.ready = true;
        stage.set_ready(true);
        stage.change(|root| nodes::show(root, CONTENT, any));
    }

    fn members(&self) -> &[usize] {
        self.navigation.active().and_then(|index| self.categories.get(index)).map(Vec::as_slice).unwrap_or_default()
    }

    fn selected(&self) -> Option<&NftStoreOffer> {
        self.offers.get(*self.members().get(self.cells.selected()?)?)
    }

    fn activate(&mut self, ctx: &mut Ctx, stage: &mut Stage, row: usize) {
        let navigation = &mut self.navigation;
        if !stage.with(|root| navigation.activate(root, row)).unwrap_or_default() {
            return;
        }
        let faces = self.members().iter().map(|&index| {
            let offer = &self.offers[index];
            Face { product: icon(&offer.item), caption: offer.emeralds.to_string(), palette: Palette::Missing, mark: Mark::Plain }
        });
        let faces: Vec<Face> = faces.collect();
        let any = !faces.is_empty();
        self.cells.fill(faces);
        if any {
            self.select(ctx, stage, 0);
        }
    }

    fn select(&mut self, ctx: &mut Ctx, stage: &mut Stage, index: usize) {
        let cells = &mut self.cells;
        stage.with(|root| cells.select(root, Some(index)));
        let (Some(offer), Some(boot)) = (self.selected().cloned(), ctx.state.boot.clone()) else { return };
        let title = item_name(&boot.gamedata, &offer.item);
        stage.change(|root| {
            nodes::caption(root, "preview_furni_name", title);
            nodes::caption(root, "price_text", offer.emeralds.to_string());
            nodes::show(root, "mintlimit_container", offer.mint_limit > 0);
            if offer.mint_limit > 0 {
                nodes::caption(root, "mintlimit_text", format!("{}/{}", offer.minted, offer.mint_limit));
            }
            nodes::enable(root, BUY, offer.available());
        });
        let preview = &mut self.preview;
        let found = stage.with(|root| preview.show(root, ctx.state, &offer.item));
        treasure::report(ctx, found.flatten());
    }

    fn buy(&self, ctx: &mut Ctx, wallet: Option<&Wallet>) {
        let Some(offer) = self.selected() else { return };
        if ctx.state.wallet.points(EMERALD) < offer.emeralds {
            if let Some(boot) = ctx.state.boot.clone() {
                ctx.emit(Shortage::Points(DUCKETS).alert(&boot.gamedata));
            }
            return;
        }
        let wallet = wallet.cloned().unwrap_or_default();
        ctx.emit(Event::BuyCollectible(Box::new(CollectiblePurchase::Product { offer: offer.clone(), wallet })));
    }

    pub fn click(&mut self, ctx: &mut Ctx, stage: &mut Stage, path: &[String], wallet: Option<&Wallet>) {
        if has(path, BUY) {
            self.buy(ctx, wallet);
        } else if let Some(row) = self.navigation.index_of(path) {
            self.activate(ctx, stage, row);
        } else if let Some(index) = self.cells.index_of(path) {
            self.select(ctx, stage, index);
        }
    }

    pub fn hover(&mut self, stage: &mut Stage, path: &[String]) {
        let Self { navigation, cells, .. } = self;
        stage.with(|root| {
            navigation.hover(root, navigation.index_of(path));
            cells.hover(root, cells.index_of(path));
        });
    }

    pub fn draw(&mut self, state: &mut State, stage: &mut Stage, elapsed: f64, now_ms: f64) {
        if !self.ready {
            return self.loading.advance(state, elapsed);
        }
        self.star.advance(state, elapsed);
        let cells = &mut self.cells;
        let rebuilt = with_catalogue(state, |catalogue| stage.with(|root| cells.refresh(root, catalogue)));
        if rebuilt.flatten() == Some(true) {
            stage.panel.resettle();
        }
        self.cells.draw(state);
        self.preview.draw(state, now_ms);
    }

    pub fn slots<'a>(&'a self, slots: &mut Slots<'a>) {
        if self.ready {
            slots.extend([self.star.bitmap(), (self.preview.slot(), self.preview.quads())]);
            slots.extend(self.cells.bitmaps());
        } else {
            slots.push(self.loading.bitmap());
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::CollectibleItem;

    use super::*;

    #[test]
    fn offers_are_grouped_in_the_order_their_category_appears() {
        let offer = |product_type| NftStoreOffer {
            item: CollectibleItem { product_type, ..CollectibleItem::default() },
            ..NftStoreOffer::default()
        };
        let offers = [offer(PET), offer(FLOOR_ITEM), offer(4), offer(WALL_ITEM), offer(CLOTHING)];
        let found = categories(&offers, str::to_owned);
        let expected = [
            ("shop.pets.title", vec![0]),
            ("shop.furni.title", vec![1, 3]),
            ("product.type.other", vec![2]),
            ("shop.clothes.title", vec![4]),
        ];
        assert_eq!(found, expected.map(|(title, members)| (title.to_owned(), members)));
    }
}
