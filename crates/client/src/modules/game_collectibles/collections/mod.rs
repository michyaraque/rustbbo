mod detail;
mod order;
mod progress;

use proto::messages::{
    ClaimCollectionBonus, ClaimCollectionReward, CollectionClaimResult, GetNftCollections, NftCollection, Prize, Wallet, WalletAddresses,
};
use ui::layout::Node;

use self::detail::Detail;
use self::order::Order;
use super::navigation::Navigation;
use super::nodes;
use super::stage::{Slots, Stage, notify, text};
use crate::host::{Ctx, State};
use crate::imaging::turning::{LOADING, LOADING_SPEED, STAR, STAR_SPEED, Turning};
use crate::windows::view_panel::has;

pub const CONTAINER: &str = "collectionsContainer";
pub const WALLET_MENU: &str = "wallet_selection";
pub const SORT_MENU: &str = "sort_selection";
pub const SEARCH_FIELD: &str = "search_input";
const CONTENT: &str = "collection_content";
const ROW: &str = "collection:";
const COLLECTOR_WALLET: &str = "Collector Wallet";
const WALLET_LENGTH: usize = 19;
const DISABLED_MENU: u32 = 0xCC_CC_CC;
const ENABLED_MENU: u32 = 0xFF_FF_FF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrizeKind {
    Bonus,
    Reward,
}

impl PrizeKind {
    fn of(self, collection: &NftCollection) -> Option<&Prize> {
        match self {
            Self::Bonus => collection.bonus.as_ref(),
            Self::Reward => collection.reward.as_ref(),
        }
    }

    fn of_mut(self, collection: &mut NftCollection) -> Option<&mut Prize> {
        match self {
            Self::Bonus => collection.bonus.as_mut(),
            Self::Reward => collection.reward.as_mut(),
        }
    }
}

pub struct Collections {
    navigation: Navigation,
    detail: Detail,
    star: Turning,
    loading: Turning,
    all: Vec<NftCollection>,
    shown: Vec<usize>,
    order: Order,
    search: String,
    awaited: bool,
    ready: bool,
    active: Option<Wallet>,
}

pub fn shortened(address: &str, length: usize) -> String {
    match address.char_indices().nth(length) {
        Some((end, _)) => format!("{}...", &address[..end]),
        None => address.to_owned(),
    }
}

fn write_progress(row: &mut Node, collection: &NftCollection, hovered: bool) {
    let (collected, total) = (collection.collected(), collection.items.len());
    let started = collected > 0;
    nodes::show(row, "progress_container", started && hovered);
    nodes::show(row, "progress_color_hint", started);
    if !started {
        return;
    }
    let color = progress::color(collected, total);
    nodes::colorize(row, "progress_color_hint", color);
    if hovered {
        nodes::colorize(row, "progress_color", color);
        nodes::caption(row, "progress_text", format!("{}%", collected * 100 / total));
    }
}

impl Collections {
    pub fn new(stage: &mut Stage, state: &State) -> Option<Self> {
        let sorts =
            [("collectibles.sort.default", "Default"), ("collectibles.sort.progress", "Progress"), ("collectibles.sort.score", "Score")]
                .map(|(key, default)| state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_else(|| default.into()));
        let root = stage.root()?;
        let mut star = Turning::new(STAR, STAR_SPEED);
        let mut loading = Turning::new(LOADING, LOADING_SPEED);
        star.attach(root);
        loading.attach(root);
        if let Some(menu) = root.find_mut(SORT_MENU) {
            ui::dropmenu::populate(menu, sorts.into());
        }
        let navigation = Navigation::new(root, ROW)?;
        let detail = Detail::new(root.find_mut(CONTENT)?)?;
        stage.set_ready(false);
        Some(Self {
            navigation,
            detail,
            star,
            loading,
            all: Vec::new(),
            shown: Vec::new(),
            order: Order::default(),
            search: String::new(),
            awaited: false,
            ready: false,
            active: None,
        })
    }

    pub fn show_wallets(stage: &mut Stage, wallets: &WalletAddresses) {
        let names: Vec<String> = wallets
            .all()
            .map(|wallet| if *wallet == wallets.collector { COLLECTOR_WALLET.into() } else { wallet.address().to_owned() })
            .collect();
        stage.change(|root| {
            nodes::enable(root, WALLET_MENU, !names.is_empty());
            nodes::colorize(root, WALLET_MENU, if names.is_empty() { DISABLED_MENU } else { ENABLED_MENU });
            if let Some(menu) = root.find_mut(WALLET_MENU).filter(|_| !names.is_empty()) {
                ui::dropmenu::populate(menu, names);
            }
        });
    }

    pub fn use_wallet(&mut self, ctx: &mut Ctx, stage: &mut Stage, index: usize, wallet: Option<&Wallet>) {
        stage.change(|root| {
            let Some(menu) = root.find_mut(WALLET_MENU).filter(|_| wallet.is_some()) else { return };
            ui::dropmenu::select(menu, index);
            menu.caption = shortened(&menu.items.get(index).cloned().unwrap_or_default(), WALLET_LENGTH);
        });
        self.active = wallet.cloned();
        self.ready = false;
        stage.set_ready(false);
        self.clear_list(stage);
        self.awaited = true;
        ctx.post(&GetNftCollections(wallet.cloned().unwrap_or_default()));
    }

    fn clear_list(&mut self, stage: &mut Stage) {
        self.shown.clear();
        let (navigation, detail) = (&mut self.navigation, &mut self.detail);
        stage.change(|root| {
            navigation.clear(root);
            detail.close(root);
        });
    }

    pub fn receive(&mut self, ctx: &mut Ctx, stage: &mut Stage, collections: Vec<NftCollection>) {
        if !self.awaited || self.navigation.len() != 0 {
            return;
        }
        self.awaited = false;
        self.all = collections;
        self.order = Order::default();
        stage.with(|root| root.find_mut(SORT_MENU).map(|menu| ui::dropmenu::select(menu, 0)));
        self.populate(ctx.state, stage);
        if !self.shown.is_empty() {
            self.activate(ctx, stage, 0);
        }
        self.ready = true;
        stage.set_ready(true);
        let any = !self.shown.is_empty();
        stage.change(|root| nodes::show(root, CONTENT, any));
    }

    fn populate(&mut self, state: &State, stage: &mut Stage) {
        self.clear_list(stage);
        self.shown = order::arrange(&self.all, self.order, platform::clock::unix_millis());
        let Self { navigation, all, shown, .. } = self;
        stage.change(|root| {
            for &index in shown.iter() {
                let collection = &all[index];
                navigation.push(root, name(state, collection), |row| write_progress(row, collection, false));
            }
        });
        self.filter(stage);
    }

    fn filter(&mut self, stage: &mut Stage) {
        let Self { navigation, all, shown, search, .. } = self;
        let wanted = search.to_lowercase();
        stage.change(|root| {
            for (row, &index) in shown.iter().enumerate() {
                if let Some(node) = navigation.row_mut(root, row) {
                    node.visible = wanted.is_empty() || all[index].name.to_lowercase().contains(&wanted);
                }
            }
            nodes::show(root, "search_icon", !wanted.is_empty());
            nodes::show(root, "search_placeholder", wanted.is_empty());
        });
    }

    pub fn search(&mut self, stage: &mut Stage, text: &str) {
        if self.search != text {
            text.clone_into(&mut self.search);
            stage.with(|root| nodes::caption(root, SEARCH_FIELD, text));
            self.filter(stage);
        }
    }

    pub fn search_text(&self) -> &str {
        &self.search
    }

    pub fn sort(&mut self, state: &State, stage: &mut Stage, selection: usize) {
        stage.with(|root| root.find_mut(SORT_MENU).map(|menu| ui::dropmenu::select(menu, selection)));
        self.order = Order::of(selection);
        self.populate(state, stage);
    }

    fn current(&self) -> Option<usize> {
        self.shown.get(self.navigation.active()?).copied()
    }

    fn activate(&mut self, ctx: &mut Ctx, stage: &mut Stage, row: usize) {
        let navigation = &mut self.navigation;
        if !stage.with(|root| navigation.activate(root, row)).unwrap_or_default() {
            return;
        }
        if let Some(collection) = self.current().map(|index| &self.all[index]) {
            self.detail.open(ctx, stage, collection);
        }
    }

    pub fn finish_claim(&mut self, ctx: &mut Ctx, stage: &mut Stage, kind: PrizeKind, result: &CollectionClaimResult) {
        let key = if result.success { "collectibles.claiming.success" } else { "collectibles.claiming.failed" };
        notify(ctx, text(ctx.state, key));
        if self.active.as_ref() != Some(&result.wallet) {
            return;
        }
        let Some(index) = self.shown.iter().copied().find(|&index| self.all[index].id == result.collection_id) else { return };
        if let Some(prize) = kind.of_mut(&mut self.all[index]) {
            prize.finish(result.success);
        }
        if self.current() == Some(index) {
            self.detail.claim_finished(ctx, stage, &self.all[index]);
        }
    }

    fn claim(&mut self, ctx: &mut Ctx, stage: &mut Stage) {
        let (Some(wallet), Some(index), Some(kind)) = (self.active.clone(), self.current(), self.detail.offered()) else { return };
        let collection = &mut self.all[index];
        let collection_id = collection.id.clone();
        if let Some(prize) = kind.of_mut(collection) {
            prize.claiming = true;
        }
        match kind {
            PrizeKind::Bonus => ctx.post(&ClaimCollectionBonus { collection_id, wallet }),
            PrizeKind::Reward => ctx.post(&ClaimCollectionReward { collection_id, wallet }),
        }
        notify(ctx, text(ctx.state, "collectibles.claiming.wait"));
        stage.with(|root| nodes::enable(root, detail::CLAIM_BUTTON, false));
    }

    pub fn click(&mut self, ctx: &mut Ctx, stage: &mut Stage, path: &[String]) {
        if has(path, "search_clear_button") {
            self.search(stage, "");
        } else if has(path, detail::CLAIM_BUTTON) {
            self.claim(ctx, stage);
        } else if let Some(row) = self.navigation.index_of(path) {
            self.activate(ctx, stage, row);
        } else if let (Some(item), Some(index)) = (self.detail.cells.index_of(path), self.current()) {
            self.detail.select(ctx, stage, &self.all[index], item);
        }
    }

    pub fn hover(&mut self, stage: &mut Stage, path: &[String]) {
        let Self { navigation, detail, all, shown, .. } = self;
        let row = navigation.index_of(path);
        let changed = stage.with(|root| {
            let changed = navigation.hover(root, row);
            for index in changed.into_iter().flatten().flatten() {
                let hovered = navigation.is_hovered(index);
                if let (Some(node), Some(&collection)) = (navigation.row_mut(root, index), shown.get(index)) {
                    write_progress(node, &all[collection], hovered);
                }
            }
            detail.hover(root, path);
            changed.is_some()
        });
        if changed == Some(true) {
            stage.panel.resettle();
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, stage: &mut Stage, elapsed: f64) {
        if !self.ready {
            self.loading.advance(ctx.state, elapsed);
            return;
        }
        self.star.advance(ctx.state, elapsed);
        let collection = self.current().map(|index| &self.all[index]);
        self.detail.draw(ctx, stage, collection, elapsed);
    }

    pub fn slots<'a>(&'a self, slots: &mut Slots<'a>) {
        if self.ready {
            slots.push(self.star.bitmap());
            self.detail.slots(slots);
        } else {
            slots.push(self.loading.bitmap());
        }
    }
}

fn name(state: &State, collection: &NftCollection) -> String {
    let key = format!("collectibles.set.{}", collection.id);
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(&key)).unwrap_or_else(|| collection.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_addresses_are_cut() {
        assert_eq!(shortened("0x00000000000000000001", 19), "0x00000000000000000...");
        assert_eq!(shortened("Collector Wallet", 19), "Collector Wallet");
    }
}
