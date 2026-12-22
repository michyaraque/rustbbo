use ui::layout::{Node, localize};
use ui::skin::State;

use super::model::{Offered, Party, SilverFee, TradeState, TradingModel};
use super::offer::TradeGroup;
use crate::content::localization::Params;
use crate::imaging::product_icon::{Catalogue, ProductIcons};
use crate::modules::game_inventory::collectibles::thumb::{TokenFace, TokenThumb};
use crate::modules::game_inventory::model::Overlay;
use crate::modules::game_inventory::view::{InventoryView, Thumb};

pub const UI_SPACING: i32 = 7;
const ITEM_SIZE: i32 = 40;
const POST_IT: i32 = 5;
const LOCKED_ICON: &str = "inventory_trading_trading_locked_icon";
const UNLOCKED_ICON: &str = "inventory_trading_trading_unlocked_icon";
const COIN_ICON: &str = "inventory_furni_icon_credits";
const FEE_NOTE: &str = "inventory.trading.note_silver_fee";
const FREE_FEE_NOTE: &str = "inventory.trading.note_silver_fee_free_temporarily";
const OWN_ITEM: &str = "own_item_";
const OTHER_ITEM: &str = "other_item_";
const OWN_SLOT: &str = "trade_own_";
const OTHER_SLOT: &str = "trade_other_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Own,
    Other,
}

impl Side {
    fn grid_tag(self) -> &'static str {
        match self {
            Side::Own => "OWN_USER_GRID",
            Side::Other => "OTHER_USER_GRID",
        }
    }

    fn lock_tag(self) -> &'static str {
        match self {
            Side::Own => "OWN_USER_LOCK",
            Side::Other => "OTHER_USER_LOCK",
        }
    }

    fn info(self) -> (&'static str, &'static str) {
        match self {
            Side::Own => ("info_text_0", "item_grid_0"),
            Side::Other => ("info_text_1", "item_grid_1"),
        }
    }

    fn offer_info(self) -> (&'static str, &'static str) {
        match self {
            Side::Own => ("content_text_1_a", "content_text_1_b"),
            Side::Other => ("content_text_2_a", "content_text_2_b"),
        }
    }

    pub fn slot(self, index: usize) -> String {
        format!("{}{index}", if self == Side::Own { OWN_SLOT } else { OTHER_SLOT })
    }

    pub fn item(self, index: usize) -> String {
        format!("{}{index}", if self == Side::Own { OWN_ITEM } else { OTHER_ITEM })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeClick {
    Accept,
    Cancel,
    Continue,
    Silver { raise: bool },
    Item(Side, usize),
}

pub fn classify(path: &[String]) -> Option<TradeClick> {
    path.iter().rev().find_map(|p| match p.as_str() {
        "button_accept" => Some(TradeClick::Accept),
        "button_cancel" => Some(TradeClick::Cancel),
        "button_continue" => Some(TradeClick::Continue),
        "silver_minus_button" => Some(TradeClick::Silver { raise: false }),
        "silver_plus_button" => Some(TradeClick::Silver { raise: true }),
        _ => {
            let own = p.strip_prefix(OWN_ITEM).and_then(|i| i.parse().ok()).map(|i| TradeClick::Item(Side::Own, i));
            own.or_else(|| p.strip_prefix(OTHER_ITEM).and_then(|i| i.parse().ok()).map(|i| TradeClick::Item(Side::Other, i)))
        }
    })
}

fn show(node: &mut Node, name: &str, visible: bool) {
    if let Some(n) = node.find_mut(name) {
        n.visible = visible;
    }
}

fn text(node: &mut Node, name: &str, caption: String) {
    if let Some(n) = node.find_mut(name) {
        n.caption = caption;
        n.visible = true;
    }
}

fn enable(node: Option<&mut Node>, enabled: bool) {
    if let Some(n) = node {
        n.state = if enabled { State::Default } else { State::Disabled };
    }
}

pub fn group_count(group: &TradeGroup) -> i32 {
    if group.category == POST_IT {
        group.items.iter().map(|i| i.data.state.parse::<i32>().unwrap_or(0)).sum()
    } else {
        group.count() as i32
    }
}

pub struct Texts<F: Fn(&str) -> Option<String>>(pub F);

impl<F: Fn(&str) -> Option<String>> Texts<F> {
    pub fn get(&self, text: &str) -> String {
        localize(text, &self.0)
    }

    pub fn key(&self, key: &str) -> String {
        (self.0)(key).unwrap_or_else(|| key.to_string())
    }

    pub fn with(&self, key: &str, param: &str, value: &str) -> String {
        self.key(key).fill_param(param, value)
    }
}

pub fn setup(full: &mut Node) {
    for side in [Side::Own, Side::Other] {
        let (info, grid) = side.info();
        show(full, info, false);
        show(full, grid, true);
    }
}

pub fn notify(full: &mut Node, side: Side, caption: String) {
    let (info, grid) = side.info();
    text(full, info, caption);
    show(full, grid, false);
}

pub fn clear_grids(full: &mut Node) {
    for side in [Side::Own, Side::Other] {
        if let Some(grid) = full.find_tag_mut(side.grid_tag()) {
            for cell in &mut grid.children {
                cell.children.clear();
            }
        }
    }
}

pub struct CoinThumb(Node);

impl CoinThumb {
    pub fn new(mut thumb: Node) -> Self {
        for name in ["outline", "badge"] {
            show(&mut thumb, name, false);
        }
        if let Some(bitmap) = thumb.find_mut("bitmap") {
            bitmap.kind = "static_bitmap".into();
            bitmap.vars.insert("asset_uri".into(), COIN_ICON.into());
            bitmap.vars.insert("pivot_point".into(), "center".into());
        }
        Self(thumb)
    }

    fn node(&self, coins: i32) -> Node {
        let mut node = self.0.clone();
        if let Some(number) = node.find_mut("number") {
            number.caption = coins.to_string();
        }
        node
    }
}

pub struct Cells<'a> {
    pub inventory: &'a InventoryView,
    pub coins: &'a CoinThumb,
    pub tokens: &'a TokenThumb,
    pub icons: &'a mut ProductIcons,
    pub catalogue: &'a Catalogue<'a>,
}

impl Cells<'_> {
    fn thumb(&mut self, side: Side, index: usize, offered: Offered) -> Node {
        let (name, slot) = (side.item(index), side.slot(index));
        match offered {
            Offered::Coins(coins) => Node { name: name.into(), ..self.coins.node(coins) },
            Offered::Furni(group) => self.inventory.thumb_node(&Thumb {
                name,
                slot,
                count: Some(group_count(group)),
                selected: false,
                recyclable: false,
                unseen: false,
                overlay: Overlay::of(group.category, &group.peek().data),
                rent: None,
            }),
            Offered::Token(stack) => {
                let face = TokenFace { free: stack.assets.len(), selected: false, unseen: false };
                self.tokens.node(name, &slot, &stack.item, face, self.icons, self.catalogue)
            }
        }
    }
}

pub fn update_grid(full: &mut Node, cells: &mut Cells, side: Side, party: &Party) {
    let Some(grid) = full.find_tag_mut(side.grid_tag()) else { return };
    let mut offered = party.cells();
    for (i, cell) in grid.children.iter_mut().enumerate() {
        cell.children.clear();
        let Some(offered) = offered.next() else { continue };
        let mut thumb = cells.thumb(side, i, offered);
        thumb.resize(ITEM_SIZE, ITEM_SIZE);
        for child in &mut thumb.children {
            (child.rect.x, child.rect.y) = (0, 0);
            child.resize(ITEM_SIZE, ITEM_SIZE);
        }
        cell.children.push(thumb);
    }
}

fn offer_info(full: &mut Node, texts: &Texts<impl Fn(&str) -> Option<String>>, side: Side, items: i32, credits: i32) {
    let (count, value) = side.offer_info();
    if let Some(n) = full.find_mut(count) {
        n.caption = texts.with("inventory.trading.info.itemcount", "value", &items.to_string());
    }
    if let Some(n) = full.find_mut(value) {
        n.caption = texts.with("inventory.trading.info.creditvalue", "value", &credits.to_string());
    }
}

fn highlight(full: &mut Node, info: Option<String>) {
    show(full, "info_border_highlighted", info.is_some());
    if let Some(n) = full.find_mut("info_text_highlighted") {
        n.visible = info.is_some();
        if let Some(info) = info {
            n.caption = info;
        }
    }
}

fn silver_fee(full: &mut Node, model: &TradingModel, texts: &Texts<impl Fn(&str) -> Option<String>>, silver: i32) {
    let SilverFee { required, paid } = model.silver;
    show(full, "silver_container", model.trades_tokens());
    for (name, amount) in [("your_silver", paid.own), ("other_silver", paid.other)] {
        if let Some(label) = full.find_mut(name) {
            label.caption = amount.to_string();
        }
    }
    let changeable = matches!(model.state(), TradeState::Ready | TradeState::Running);
    enable(full.find_mut("silver_minus_button"), paid.own > 0 && changeable);
    enable(full.find_mut("silver_plus_button"), model.silver.total() < required && paid.own < silver && changeable);
    if model.trades_tokens()
        && let Some(info) = full.find_mut("silver_fee_info_text")
    {
        info.caption = texts.key(if required <= 0 { FREE_FEE_NOTE } else { FEE_NOTE });
    }
}

pub fn update_action_state(
    full: &mut Node,
    model: &TradingModel,
    texts: &Texts<impl Fn(&str) -> Option<String>>,
    warning_enabled: bool,
    silver: i32,
) {
    if warning_enabled {
        let credits = model.credit_furni_present().then(|| texts.key("inventory.trading.warning.credits"));
        highlight(full, credits);
    }
    silver_fee(full, model, texts, silver);
    if warning_enabled {
        offer_info(full, texts, Side::Own, model.own.total_items(), model.own.num_credits);
        offer_info(full, texts, Side::Other, model.other.total_items(), model.other.num_credits);
    }
    let help = |full: &mut Node, key: &str| text(full, "help_text", texts.get(key));
    let caption = |full: &mut Node, caption: String| {
        if let Some(n) = full.find_mut("button_accept") {
            n.set_caption(&caption);
        }
    };
    let offered = model.can_accept();
    match model.state() {
        TradeState::Ready => {
            enable(full.find_mut("button_accept"), offered);
            caption(full, texts.get("${inventory.trading.accept}"));
        }
        TradeState::Running => {
            enable(full.find_mut("button_accept"), offered);
            let key = if model.own.accepts { "${inventory.trading.modify}" } else { "${inventory.trading.accept}" };
            caption(full, texts.get(key));
            help(full, "${inventory.trading.info.add}");
        }
        TradeState::Countdown => {
            enable(full.find_mut("button_accept"), false);
            caption(full, texts.with("inventory.trading.countdown", "counter", &model.counter().to_string()));
            help(full, "${inventory.trading.info.confirm}");
        }
        TradeState::Confirming => {
            enable(full.find_mut("button_accept"), true);
            caption(full, texts.get("${inventory.trading.confirm}"));
            help(full, "${inventory.trading.info.confirm}");
        }
        TradeState::Confirmed => {
            enable(full.find_mut("button_accept"), false);
            help(full, "${inventory.trading.info.waiting}");
        }
        TradeState::Completed => {
            enable(full.find_mut("button_accept"), false);
            caption(full, texts.get("${inventory.trading.accept}"));
            help(full, "${inventory.trading.info.confirm}");
        }
        TradeState::Cancelled => {}
    }
    enable(full.find_mut("button_cancel"), !model.confirming_tokens());
}

pub fn update_user_interface(
    full: &mut Node,
    model: &TradingModel,
    texts: &Texts<impl Fn(&str) -> Option<String>>,
    warning_enabled: bool,
    silver: i32,
) {
    update_action_state(full, model, texts, warning_enabled, silver);
    if let Some(n) = full.find_tag_mut("OTHER_USER_NAME") {
        n.caption = model.other.name.clone();
    }
    for (side, accepts) in [(Side::Own, model.own.accepts), (Side::Other, model.other.accepts)] {
        if let Some(n) = full.find_tag_mut(side.lock_tag()) {
            n.vars.insert("asset_uri".into(), if accepts { LOCKED_ICON } else { UNLOCKED_ICON }.into());
        }
    }
}

pub fn stack(full: &mut Node) {
    let mut y = 0;
    for child in full.children.iter_mut().filter(|c| c.visible && c.rect.h > 0) {
        child.rect.y = y;
        y += child.rect.h + UI_SPACING;
    }
    full.rect.h = lowest_point(full);
}

pub fn lowest_point(node: &Node) -> i32 {
    node.children.iter().filter(|c| c.visible && c.rect.h > 0).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_buttons_and_offered_items() {
        assert_eq!(
            classify(&path(&["inventoryBase", "subContentArea", "", "button_container", "button_accept"])),
            Some(TradeClick::Accept)
        );
        assert_eq!(classify(&path(&["", "offers_1", "item_grid_1", "", "other_item_4"])), Some(TradeClick::Item(Side::Other, 4)));
        assert_eq!(classify(&path(&["", "offers_0", "own_item_2"])), Some(TradeClick::Item(Side::Own, 2)));
        assert_eq!(classify(&path(&["", "help_text"])), None);
    }

    #[test]
    fn stacking_skips_hidden_children() {
        let mut root = Node::default();
        for (h, visible) in [(233, true), (59, false), (28, true), (32, true)] {
            let mut child = Node::default();
            child.rect.h = h;
            child.visible = visible;
            root.children.push(child);
        }
        stack(&mut root);
        let ys: Vec<i32> = root.children.iter().map(|c| c.rect.y).collect();
        assert_eq!((ys[0], ys[2], ys[3]), (0, 240, 275));
        assert_eq!(root.rect.h, 307);
    }
}
