use proto::messages::{GetNftTransferFee, NftTransferAssets, Wallet, WalletAddresses};

use super::collections::shortened;
use super::nodes;
use super::stage::{Slots, Stage, notify, text, text_with};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event, State};
use crate::imaging::turning::{LOADING, LOADING_SPEED, Turning};
use crate::session::activity_points::SILVER;
use crate::windows::view_panel::has;

pub const CONTAINER: &str = "transferContainer";
pub const WALLET_MENU: &str = "transfer_wallet_selection";
const TRANSFER: &str = "transfer_button";
const WALLET_LENGTH: usize = 32;
const DISABLED_MENU: u32 = 0xCC_CC_CC;
const ENABLED_MENU: u32 = 0xFF_FF_FF;
const SUCCESS: i16 = 0;

pub struct Transfer {
    loading: Turning,
    fee: Option<i32>,
    wallets: Option<Vec<Wallet>>,
    chosen: Option<usize>,
    can_send: bool,
    transferring: bool,
    silver: i32,
}

impl Transfer {
    pub fn new(ctx: &mut Ctx, stage: &mut Stage) -> Option<Self> {
        let mut loading = Turning::new(LOADING, LOADING_SPEED);
        loading.attach(stage.root()?);
        ctx.post(&GetNftTransferFee);
        let silver = ctx.state.wallet.points(SILVER);
        let transfer = Self { loading, fee: None, wallets: None, chosen: None, can_send: false, transferring: false, silver };
        transfer.update(stage);
        Some(transfer)
    }

    fn is_ready(&self) -> bool {
        self.fee.is_some() && self.wallets.is_some()
    }

    fn selected(&self) -> Option<&Wallet> {
        self.wallets.as_ref()?.get(self.chosen?)
    }

    fn update(&self, stage: &mut Stage) {
        let enabled = self.fee.unwrap_or_default() <= self.silver && self.can_send && !self.transferring && self.selected().is_some();
        stage.set_ready(self.is_ready());
        stage.with(|root| nodes::enable(root, TRANSFER, enabled));
    }

    pub fn use_wallets(&mut self, stage: &mut Stage, wallets: &WalletAddresses) {
        self.can_send = !wallets.collector.is_empty();
        let linked: Vec<Wallet> = wallets.all().filter(|wallet| **wallet != wallets.collector).cloned().collect();
        let any = !linked.is_empty();
        let names = linked.iter().map(|wallet| wallet.address().to_owned()).collect();
        stage.change(|root| {
            nodes::enable(root, WALLET_MENU, any);
            nodes::colorize(root, WALLET_MENU, if any { ENABLED_MENU } else { DISABLED_MENU });
            if let Some(menu) = root.find_mut(WALLET_MENU) {
                ui::dropmenu::populate(menu, names);
            }
        });
        self.wallets = Some(linked);
        self.chosen = None;
        if any {
            self.choose(stage, 0);
        }
        self.update(stage);
    }

    pub fn choose(&mut self, stage: &mut Stage, index: usize) {
        self.chosen = Some(index);
        let caption = self.selected().map(|wallet| shortened(wallet.address(), WALLET_LENGTH)).unwrap_or_default();
        stage.change(|root| {
            if let Some(menu) = root.find_mut(WALLET_MENU) {
                ui::dropmenu::select(menu, index);
                menu.caption = caption;
            }
        });
    }

    pub fn receive_fee(&mut self, stage: &mut Stage, fee: i32) {
        self.fee = Some(fee);
        stage.change(|root| {
            nodes::caption(root, "transfer_fee_text", fee.to_string());
            for part in ["transfer_fee_text", "transfer_fee_icon"] {
                nodes::show(root, part, fee > 0);
            }
        });
        self.update(stage);
    }

    pub fn update_silver(&mut self, state: &State, stage: &mut Stage) {
        self.silver = state.wallet.points(SILVER);
        self.update(stage);
    }

    pub fn click(&mut self, ctx: &mut Ctx, stage: &mut Stage, path: &[String]) {
        if !has(path, TRANSFER) {
            return;
        }
        stage.with(|root| nodes::enable(root, TRANSFER, false));
        ctx.emit(Event::Alert(Alert {
            kind: AlertKind::ConfirmThen(ConfirmAction::TransferCollectibles),
            title: "${collectibles.transfer}".into(),
            summary: "${collectibles.transfer.confirm}".into(),
        }));
    }

    pub fn send(&mut self, ctx: &mut Ctx, stage: &mut Stage) {
        if let Some(wallet) = self.selected().cloned() {
            self.transferring = true;
            ctx.post(&NftTransferAssets(wallet));
        }
        self.update(stage);
    }

    pub fn cancel(&self, stage: &mut Stage) {
        self.update(stage);
    }

    pub fn finish(&mut self, ctx: &mut Ctx, stage: &mut Stage, result: i16) {
        let message = match result {
            SUCCESS => text(ctx.state, "collectibles.transfer.success"),
            code => text_with(ctx.state, "collectibles.transfer.error", &[("id", &code.to_string())]),
        };
        notify(ctx, message);
        self.transferring = false;
        self.update(stage);
    }

    pub fn draw(&mut self, state: &mut State, elapsed: f64) {
        if !self.is_ready() {
            self.loading.advance(state, elapsed);
        }
    }

    pub fn slots<'a>(&'a self, slots: &mut Slots<'a>) {
        if !self.is_ready() {
            slots.push(self.loading.bitmap());
        }
    }
}
