mod cells;
mod claims;
mod collections;
mod minting;
mod navigation;
mod nodes;
mod reload;
pub mod reward_box;
mod shop;
mod stage;
mod transfer;
mod treasure;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CollectionClaimResult, CollectorScore, GetCollectibleWalletAddresses, GetCollectorScore, GetNftCredits, GetSilver,
    GetUserNftWardrobe, NftCollection, Wallet, WalletAddresses, parse_mint_succeeded, parse_mint_token_offers, parse_mintable_items, parse_nft_claim_result, parse_nft_claims,
    parse_nft_collections, parse_nft_store_offers, parse_nft_transfer_result, parse_nft_wardrobe, parse_style_ids,
};
use proto::wire::{Reader, WireResult};
use ui::layout::Node;

use self::claims::Claims;
use self::collections::{Collections, PrizeKind};
use self::minting::Minting;
use self::reload::Reload;
use self::reload::news::{Kind, News};
use self::shop::Shop;
use self::stage::{Links, Stage, flag, text, write_html};
use self::transfer::Transfer;
use crate::engine::browser;
use crate::host::{Client, ConfirmAction, Ctx, Event, Focus, Frame, State};
use crate::modules::client_login::hotel;
use crate::session::activity_points::{EMERALD, SILVER};
use crate::session::unseen::UnseenCategory;
use crate::windows::dialog::{Caret, show_input};
use crate::windows::menu::{Choice, Menu, MenuClick};
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const NAME: &str = "game_collectibles";
const VIEW: &str = "collectible_view";
const OPEN_LINK: &str = "collectibles/open";
const TABS_CONTEXT: &str = "top_view_select_tab_context";
const TAB_BACKGROUND: &str = "tab_bg";
const TAB_BACKGROUND_FROM: i32 = 350;
const SELECTOR: &str = "tab_selector";
const HTML: &str = "html";
const MENUS: [&str; 4] = [collections::WALLET_MENU, collections::SORT_MENU, minting::OFFER_MENU, transfer::WALLET_MENU];
const BALANCES: [(&str, i32); 2] = [("emerald_currency_value", EMERALD), ("silver_currency_value", SILVER)];
const LEVEL_COLORS: [u32; 5] = [0x7C_8C_92, 0x26_99_0B, 0x00_7D_EA, 0xD3_00_F3, 0xED_9A_01];
const LEVELS_PER_COLOR: i32 = 5;
const CLAIM_PACKETS: [&str; 3] = ["CollectibleWalletAddresses", "NftClaims", "NftClaimResult"];
const ENABLED: [&str; 2] = ["classic.collectibles.hub.enabled", "collectibles.hub.enabled"];
const PURSE_PACKETS: [&str; 3] = ["CreditBalance", "ActivityPoints", "ActivityPointNotification"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Rewards,
    Collections,
    Shop,
    Minting,
    Transfer,
    Info,
    Profile,
    Levels,
}

impl Tab {
    const ALL: [Self; 8] =
        [Self::Rewards, Self::Collections, Self::Shop, Self::Minting, Self::Transfer, Self::Info, Self::Profile, Self::Levels];

    fn button(self) -> &'static str {
        match self {
            Self::Rewards => "top_view_rewards_button",
            Self::Collections => "top_view_collections_button",
            Self::Shop => "top_view_shop_button",
            Self::Minting => "top_view_minting_button",
            Self::Transfer => "top_view_transfer_button",
            Self::Info => "top_view_info_button",
            Self::Profile => "top_view_profile_button",
            Self::Levels => "top_view_levels_button",
        }
    }

    fn container(self) -> &'static str {
        match self {
            Self::Rewards => claims::CONTAINER,
            Self::Collections => collections::CONTAINER,
            Self::Shop => shop::CONTAINER,
            Self::Minting => minting::CONTAINER,
            Self::Transfer => transfer::CONTAINER,
            Self::Info => "infoContainer",
            Self::Profile => "collectorProfileContainer",
            Self::Levels => "levelsContainer",
        }
    }

    fn title(self) -> Option<&'static str> {
        Some(match self {
            Self::Rewards => "collectibles.claim.title",
            Self::Collections => "collectibles.collections.title",
            Self::Shop => "collectibles.shop.title",
            Self::Minting => "shop.minting.title",
            Self::Transfer => "collectibles.transfer",
            Self::Info => "collectibles.info.title",
            Self::Profile | Self::Levels => return None,
        })
    }

    fn switch(self) -> Option<&'static str> {
        match self {
            Self::Shop => Some("nft.shop.enabled"),
            Self::Minting => Some("nft.minting.enabled"),
            Self::Transfer => Some("collectibles.transfer.enabled"),
            _ => None,
        }
    }

    fn at(path: &[String]) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| has(path, tab.button()))
    }
}

fn find_kind<'a>(node: &'a mut Node, kind: &str) -> Option<&'a mut Node> {
    if &*node.kind == kind {
        return Some(node);
    }
    node.children.iter_mut().find_map(|child| find_kind(child, kind))
}

fn collect_html(node: &mut Node, found: &mut Vec<(String, String)>) {
    if &*node.kind == HTML && !node.caption.is_empty() {
        if node.name.is_empty() {
            node.name = format!("html:{}", found.len()).into();
        }
        found.push((node.name.to_string(), node.caption.clone()));
    }
    for child in &mut node.children {
        collect_html(child, found);
    }
}

fn copies(collections: &[NftCollection]) -> impl Iterator<Item = String> + '_ {
    let items = collections.iter().flat_map(|collection| collection.items.iter().map(move |item| (&collection.id, item)));
    items.flat_map(|(id, item)| (0..item.amount).map(move |copy| format!("{id}/{}/{copy}", item.product_code)))
}

fn level_color(level: i32) -> u32 {
    let step = ((level - 1).max(0) / LEVELS_PER_COLOR) as usize;
    LEVEL_COLORS[step.min(LEVEL_COLORS.len() - 1)]
}

struct Hub {
    panel: Panel,
    visible: bool,
    tab: Tab,
    wallets: Option<WalletAddresses>,
    active: Option<Wallet>,
    menu: Menu,
    claims: Claims,
    collections: Collections,
    minting: Minting,
    shop: Shop,
    transfer: Transfer,
    reload: Reload,
    drawn_at: f64,
}

fn stage(panel: &mut Panel, tab: Tab) -> Stage<'_> {
    Stage { panel, container: tab.container() }
}

fn show_tab(panel: &mut Panel, shown: Tab) {
    for tab in Tab::ALL {
        panel.window.select(tab.button(), tab == shown);
        panel.window.show(tab.container(), tab == shown);
    }
    panel.resettle();
}

fn centre_tabs(state: &mut State, panel: &mut Panel) {
    panel.settle(state);
    let width = panel.window.root.rect.w;
    let Some(selector) = panel.window.node_mut(TABS_CONTEXT).and_then(|context| find_kind(context, SELECTOR)) else { return };
    let total: i32 = selector.children.iter().filter(|tab| tab.visible).map(|tab| tab.rect.w).sum();
    selector.rect.x = width / 2 - total / 2;
    panel.show(TAB_BACKGROUND, total > TAB_BACKGROUND_FROM);
}

impl Hub {
    fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?;
        let state = &mut *ctx.state;
        for tab in Tab::ALL {
            if let Some(title) = tab.title() {
                panel.caption(tab.button(), text(state, title));
            }
            if let Some(switch) = tab.switch() {
                panel.show(tab.button(), flag(state, switch));
            }
        }
        panel.caption("level_title", text(state, "collectibles.level").to_uppercase());
        let mut html = Vec::new();
        collect_html(&mut panel.window.root, &mut html);
        for (name, text) in html {
            write_html(&mut panel, state, &[&name], &name, &text, Links::Styled);
        }
        let claims = Claims::new(&mut stage(&mut panel, Tab::Rewards))?;
        ctx.post(&GetCollectibleWalletAddresses);
        ctx.post(&GetUserNftWardrobe);
        let collections = Collections::new(&mut stage(&mut panel, Tab::Collections), ctx.state)?;
        let minting = Minting::new(ctx, &mut stage(&mut panel, Tab::Minting))?;
        let shop = Shop::new(ctx, &mut stage(&mut panel, Tab::Shop))?;
        let transfer = Transfer::new(ctx, &mut stage(&mut panel, Tab::Transfer))?;
        Reload::attach(&mut panel, ctx.state);
        show_tab(&mut panel, Tab::Rewards);
        centre_tabs(ctx.state, &mut panel);
        let mut hub = Self {
            panel,
            visible: true,
            tab: Tab::Rewards,
            wallets: None,
            active: None,
            menu: Menu::default(),
            claims,
            collections,
            minting,
            shop,
            transfer,
            reload: Reload::default(),
            drawn_at: ctx.time(),
        };
        hub.update_balances(ctx.state);
        Some(hub)
    }

    fn load_again(&mut self, ctx: &mut Ctx) {
        let Some(mut fresh) = Self::open(ctx) else { return };
        fresh.panel.window.origin = self.panel.window.origin;
        fresh.tab = self.tab;
        fresh.reload = self.reload.again();
        show_tab(&mut fresh.panel, fresh.tab);
        fresh.collections.search(&mut stage(&mut fresh.panel, Tab::Collections), self.collections.search_text());
        *self = fresh;
        ctx.post(&GetNftCredits);
        ctx.post(&GetSilver);
        ctx.emit(Event::CollectiblesReloaded);
    }

    fn update_balances(&mut self, state: &State) {
        for (name, currency) in BALANCES {
            self.panel.caption(name, state.wallet.points(currency).to_string());
        }
        self.transfer.update_silver(state, &mut stage(&mut self.panel, Tab::Transfer));
    }

    fn receive_wallets(&mut self, ctx: &mut Ctx, wallets: WalletAddresses) {
        Collections::show_wallets(&mut stage(&mut self.panel, Tab::Collections), &wallets);
        self.transfer.use_wallets(&mut stage(&mut self.panel, Tab::Transfer), &wallets);
        self.claims.use_wallets(&mut stage(&mut self.panel, Tab::Rewards), &wallets);
        self.wallets = Some(wallets);
        self.use_wallet(ctx, 0);
    }

    fn use_wallet(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(wallets) = self.wallets.as_ref() else { return };
        let wallet = wallets.all().nth(index).cloned();
        if wallets.all().next().is_some() && (wallet.is_none() || wallet == self.active) {
            return;
        }
        self.active = wallet;
        self.minting.use_wallet(ctx, &mut stage(&mut self.panel, Tab::Minting), self.active.as_ref());
        self.collections.use_wallet(ctx, &mut stage(&mut self.panel, Tab::Collections), index, self.active.as_ref());
        if let Some(wallet) = self.active.clone() {
            ctx.post(&GetCollectorScore(wallet));
        }
    }

    fn show_score(&mut self, score: CollectorScore) {
        for (name, value) in
            [("collector_level", score.level), ("current_score_value", score.score), ("current_hiscore_value", score.highest)]
        {
            self.panel.caption(name, value.to_string());
        }
        for name in ["collector_level_bg", "collector_level_bg2"] {
            nodes::colorize(&mut self.panel.window.root, name, level_color(score.level));
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, news: &mut News, name: &str, r: &mut Reader) -> WireResult<()> {
        let panel = &mut self.panel;
        match name {
            "CollectibleWalletAddresses" => {
                let wallets = WalletAddresses::parse(r)?;
                self.receive_wallets(ctx, wallets);
            }
            "NftCollectionsScore" => self.show_score(CollectorScore::parse(r)?),
            "NftCollections" => {
                let collections = parse_nft_collections(r)?;
                if self.wallets.as_ref().is_some_and(|wallets| wallets.all().next() == self.active.as_ref()) {
                    news.learn(Kind::Collectible, copies(&collections));
                }
                self.collections.receive(ctx, &mut stage(panel, Tab::Collections), collections);
            }
            "NftBonusItemClaimResult" | "NftRewardItemClaimResult" => {
                let kind = if name == "NftBonusItemClaimResult" { PrizeKind::Bonus } else { PrizeKind::Reward };
                let result = CollectionClaimResult::parse(r)?;
                self.collections.finish_claim(ctx, &mut stage(panel, Tab::Collections), kind, &result);
            }
            "CollectibleMintTokenCount" => self.minting.receive_tokens(ctx, &mut stage(panel, Tab::Minting), r.int()?),
            "CollectibleMintingEnabled" => self.minting.receive_enabled(ctx, &mut stage(panel, Tab::Minting), r.bool()?),
            "CollectableMintableItemTypes" => {
                self.minting.receive_items(ctx, &mut stage(panel, Tab::Minting), parse_mintable_items(r)?);
            }
            "CollectibleMintTokenOffers" => {
                self.minting.receive_offers(ctx.state, &mut stage(panel, Tab::Minting), parse_mint_token_offers(r)?);
            }
            "CollectibleMintableItemResult" => {
                self.minting.finish_minting(ctx, &mut stage(panel, Tab::Minting), parse_mint_succeeded(r)?);
            }
            "NftStoreOffers" => self.shop.receive(ctx, &mut stage(panel, Tab::Shop), parse_nft_store_offers(r)?),
            "NftTransferFee" => self.transfer.receive_fee(&mut stage(panel, Tab::Transfer), r.int()?),
            "NftTransferAssetsResult" => {
                self.transfer.finish(ctx, &mut stage(panel, Tab::Transfer), parse_nft_transfer_result(r)?);
            }
            "NftClaims" => self.claims.receive(&mut stage(panel, Tab::Rewards), parse_nft_claims(r)?),
            "NftClaimResult" => self.claims.finish(ctx, &mut stage(panel, Tab::Rewards), parse_nft_claim_result(r)?),
            name if PURSE_PACKETS.contains(&name) => self.update_balances(ctx.state),
            _ => {}
        }
        if CLAIM_PACKETS.contains(&name)
            && let Some(claims) = self.claims.settled()
        {
            news.learn(Kind::Reward, claims.iter().map(|claim| format!("{}/{}", claim.claim_id, claim.product_code)));
        }
        Ok(())
    }

    fn choose(&mut self, ctx: &mut Ctx, Choice { menu, index, .. }: Choice) {
        let panel = &mut self.panel;
        match menu {
            collections::WALLET_MENU => self.use_wallet(ctx, index),
            collections::SORT_MENU => self.collections.sort(ctx.state, &mut stage(panel, Tab::Collections), index),
            minting::OFFER_MENU => self.minting.choose_offer(ctx.state, &mut stage(panel, Tab::Minting), index),
            _ => self.transfer.choose(&mut stage(panel, Tab::Transfer), index),
        }
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String], at: (i32, i32)) {
        if is_close(path) {
            self.visible = false;
            return;
        }
        if let Some(tab) = Tab::at(path) {
            self.tab = tab;
            show_tab(&mut self.panel, tab);
            return;
        }
        if has(path, reload::BUTTON) {
            if self.reload.press(ctx.time()) {
                self.load_again(ctx);
            }
            return;
        }
        if let Some(menu) = MENUS.into_iter().find(|menu| has(path, menu)) {
            return self.menu.open(ctx, &self.panel.window, menu);
        }
        if has(path, collections::SEARCH_FIELD) {
            ctx.state.focus = Some(Focus::new(NAME, collections::SEARCH_FIELD, self.collections.search_text()));
            return;
        }
        let stage = &mut stage(&mut self.panel, self.tab);
        match self.tab {
            Tab::Rewards => self.claims.click(ctx, stage, path),
            Tab::Collections => {
                self.collections.click(ctx, stage, path);
                if self.collections.search_text().is_empty()
                    && let Some(focus) = ctx.state.focus.as_mut().filter(|focus| focus.owner == NAME)
                {
                    focus.text.clear();
                    focus.selection = Default::default();
                }
            }
            Tab::Shop => self.shop.click(ctx, stage, path, self.active.as_ref()),
            Tab::Minting => self.minting.click(ctx, stage, path),
            Tab::Transfer => self.transfer.click(ctx, stage, path),
            Tab::Info => {
                if let (Some(link), Some(boot)) = (self.panel.labels.link_at(&self.panel.window, at.0, at.1), ctx.state.boot.as_ref()) {
                    browser::open_link(&boot.gamedata.variables, &link);
                }
            }
            Tab::Profile | Tab::Levels => {}
        }
    }

    fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let window = &self.panel.window;
        let path = window.accepts(&ctx.state.ui, x, y).then(|| window.hit(x, y)).flatten().unwrap_or_default();
        self.reload.hover(has(&path, reload::BUTTON));
        let stage = &mut stage(&mut self.panel, self.tab);
        match self.tab {
            Tab::Rewards => self.claims.hover(stage, &path),
            Tab::Collections => self.collections.hover(stage, &path),
            Tab::Shop => self.shop.hover(stage, &path),
            Tab::Minting => self.minting.hover(stage, &path),
            Tab::Transfer | Tab::Info | Tab::Profile | Tab::Levels => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.menu.track(event);
        let window = &self.panel.window;
        match self.menu.click(event, |_, menu| window.rect_of(menu)) {
            MenuClick::Chosen(choice) => return self.choose(ctx, choice),
            MenuClick::Dismissed => return,
            MenuClick::Elsewhere => {}
        }
        if let Event::Hover { x, y } = *event {
            self.hover(ctx, x as i32, y as i32);
        }
        if let (Some(path), &Event::Click { x, y }) = (self.panel.clicked(&ctx.state.ui, event), event) {
            self.click(ctx, &path, (x as i32, y as i32));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        let elapsed = (now - std::mem::replace(&mut self.drawn_at, now)).max(0.0);
        let focus = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, collections::SEARCH_FIELD));
        let (caret, typed) = (Caret::of(focus), focus.map(|focus| focus.text.clone()));
        let stage = &mut stage(&mut self.panel, self.tab);
        match self.tab {
            Tab::Rewards => self.claims.draw(ctx.state, stage, elapsed),
            Tab::Collections => {
                if let Some(typed) = typed {
                    self.collections.search(stage, &typed);
                }
                self.collections.draw(ctx, stage, elapsed);
            }
            Tab::Shop => self.shop.draw(ctx.state, stage, elapsed, now * 1000.0),
            Tab::Minting => self.minting.draw(ctx.state, stage, elapsed, now * 1000.0),
            Tab::Transfer => self.transfer.draw(ctx.state, elapsed),
            Tab::Info | Tab::Profile | Tab::Levels => {}
        }
        let language = ctx.state.language_hotel().map_or("", hotel::environment);
        self.reload.show(&mut self.panel, now, language);
        show_input(&mut self.panel.window, collections::SEARCH_FIELD, self.collections.search_text(), caret);
        let mut slots = Vec::new();
        match self.tab {
            Tab::Rewards => self.claims.slots(&mut slots),
            Tab::Collections => self.collections.slots(&mut slots),
            Tab::Shop => self.shop.slots(&mut slots),
            Tab::Minting => self.minting.slots(&mut slots),
            Tab::Transfer => self.transfer.slots(&mut slots),
            Tab::Info | Tab::Profile | Tab::Levels => {}
        }
        self.panel.draw(ctx, frame, &slots);
        self.menu.draw(ctx, frame);
    }
}

#[derive(Default)]
pub struct Collectibles {
    hub: Option<Hub>,
    unseen: Option<u32>,
    news: News,
}

impl ModuleDef<Client> for Collectibles {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Collector hub: collections, shop, minting, transfers and rewards")
        .autoload(40)
        .packets(&[
            "EmeraldBalance",
            "SilverBalance",
            "CreditBalance",
            "ActivityPoints",
            "ActivityPointNotification",
            "CollectibleWalletAddresses",
            "NftCollectionsScore",
            "NftCollections",
            "NftBonusItemClaimResult",
            "NftRewardItemClaimResult",
            "CollectibleMintTokenCount",
            "CollectibleMintingEnabled",
            "CollectableMintableItemTypes",
            "CollectibleMintTokenOffers",
            "CollectibleMintableItemResult",
            "NftStoreOffers",
            "NftTransferFee",
            "NftTransferAssetsResult",
            "NftClaims",
            "NftClaimResult",
            "UserNftWardrobe",
            "UserNftChatStyles",
        ])
        .layer(88);
}

impl Collectibles {
    fn show(&mut self, ctx: &mut Ctx) {
        match self.hub.as_mut() {
            Some(hub) => {
                if !std::mem::replace(&mut hub.visible, true) {
                    hub.drawn_at = ctx.time();
                }
                ctx.state.ui.activate(hub.panel.window.id());
            }
            None => self.hub = Hub::open(ctx),
        }
        if ctx.state.unseen.reset_category(UnseenCategory::Collectibles) {
            ctx.send("ResetUnseenItems", |w| {
                w.int(UnseenCategory::Collectibles.id());
            });
        }
    }

    fn hide(&mut self, state: &mut State) {
        if state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
            state.focus = None;
        }
    }
}

impl Module<Client> for Collectibles {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let balance = match name {
            "EmeraldBalance" => Some(EMERALD),
            "SilverBalance" => Some(SILVER),
            _ => None,
        };
        if let Some(currency) = balance {
            match r.int() {
                Ok(amount) => ctx.state.wallet.set_points(currency, amount),
                Err(e) => log::warn!("{name}: {e}"),
            }
            return;
        }
        let result = match name {
            "UserNftWardrobe" => parse_nft_wardrobe(r).map(|avatars| self.news.learn(Kind::Avatar, avatars.into_iter().map(|avatar| avatar.token_id))),
            "UserNftChatStyles" => parse_style_ids(r).map(|styles| self.news.learn(Kind::Style, styles.iter().map(i32::to_string))),
            _ => self.hub.as_mut().map_or(Ok(()), |hub| hub.packet(ctx, &mut self.news, name, r)),
        };
        if let Err(e) = result {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::CollectiblesReloaded => self.news.start(ctx.time()),
            Event::Authenticated { .. } => {
                self.news = News::default();
                ctx.post(&GetNftCredits);
                ctx.post(&GetSilver);
            }
            Event::ClientLink(link) if link.split('/').take(2).eq(OPEN_LINK.split('/')) => self.show(ctx),
            Event::Confirmed(action @ (ConfirmAction::MintCollectible | ConfirmAction::TransferCollectibles)) => {
                let Some(hub) = self.hub.as_mut() else { return };
                if *action == ConfirmAction::MintCollectible {
                    hub.minting.collect(ctx, &mut stage(&mut hub.panel, Tab::Minting));
                } else {
                    hub.transfer.send(ctx, &mut stage(&mut hub.panel, Tab::Transfer));
                }
            }
            Event::Dismissed(action @ (ConfirmAction::MintCollectible | ConfirmAction::TransferCollectibles)) => {
                let Some(hub) = self.hub.as_mut() else { return };
                if *action == ConfirmAction::MintCollectible {
                    hub.minting.cancel_collect(ctx.state, &mut stage(&mut hub.panel, Tab::Minting));
                } else {
                    hub.transfer.cancel(&mut stage(&mut hub.panel, Tab::Transfer));
                }
            }
            _ => {
                let Some(hub) = self.hub.as_mut().filter(|hub| hub.visible) else { return };
                hub.event(ctx, event);
                if !hub.visible {
                    self.hide(ctx.state);
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if let Some(hub) = self.hub.as_mut() {
            hub.claims.ask(ctx, f64::from(dt));
        }
        if ctx.state.boot.is_some() && self.unseen != Some(ctx.state.unseen.revision()) {
            self.unseen = Some(ctx.state.unseen.revision());
            let is_reachable = ENABLED.into_iter().all(|key| flag(ctx.state, key));
            let count = if is_reachable { ctx.state.unseen.count(UnseenCategory::Collectibles) } else { 0 };
            self.news.arrive(Kind::Collectible, count.saturating_sub(ctx.state.pending.collectibles() as usize));
            ctx.state.pending.set_collectibles(count as i32);
        }
        if let Some(outcome) = self.news.finish(ctx.time()) {
            let language = ctx.state.language_hotel().map_or("", hotel::environment);
            if let Some(news) = reload::told(outcome, language) {
                stage::notify(ctx, news);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(hub) = self.hub.as_mut().filter(|hub| hub.visible) {
            hub.draw(ctx, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collectors_change_colour_every_five_levels() {
        assert_eq!([0, 1, 5].map(level_color), [8_162_450; 3]);
        assert_eq!([6, 11, 16, 21, 90].map(level_color), [2_529_547, 32_234, 13_828_339, 15_571_457, 15_571_457]);
    }

    #[test]
    fn every_tab_is_found_by_its_button() {
        for tab in Tab::ALL {
            assert_eq!(Tab::at(&["window".into(), tab.button().into()]), Some(tab));
        }
        assert_eq!(Tab::at(&["window".into()]), None);
    }
}
