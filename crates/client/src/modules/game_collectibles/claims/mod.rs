use std::collections::VecDeque;

use proto::messages::{ClaimNftClaims, GetNftClaims, NftClaim, Wallet, WalletAddresses};
use ui::layout::Node;

use super::cells::{Palette, Tone, tint};
use super::nodes;
use super::stage::{LOADED, LOADING_CONTENTS, Slots, Stage, notify, text, text_with, with_catalogue};
use crate::collectibles::names::{PET, item_name};
use crate::collectibles::preview::icon;
use crate::content::dates;
use crate::host::{Ctx, State};
use crate::imaging::product_icon::{Product, ProductIcons};
use crate::imaging::turning::{LOADING, LOADING_SPEED, Turning};
use crate::windows::lazy_list::LazyList;
use crate::windows::lists;
use crate::windows::view_panel::has;

pub const CONTAINER: &str = "rewardsContainer";
const LIST: &str = "itemlist";
const ROW: &str = "claim:";
const CLAIM: &str = "claim_button";
const REQUEST_INTERVAL: f64 = 0.6;
const SPACING: &str = "spacing";
const SUCCESS: i16 = 0;

pub struct Claims {
    template: Node,
    rows: LazyList,
    icons: ProductIcons,
    loading: Turning,
    claims: Vec<NftClaim>,
    queue: VecDeque<Wallet>,
    waited: f64,
    requested: bool,
    claiming: bool,
    ready: bool,
    hovered: Option<usize>,
    row_height: i32,
}

impl Claims {
    pub fn new(stage: &mut Stage) -> Option<Self> {
        let root = stage.root()?;
        let mut loading = Turning::new(LOADING, LOADING_SPEED);
        loading.attach(root);
        let items = lists::items_mut(root, LIST)?;
        let template = (!items.children.is_empty()).then(|| items.children.remove(0))?;
        let gap = items.vars.insert(SPACING.into(), "0".into()).and_then(|gap| gap.parse::<i32>().ok()).unwrap_or(0);
        let mut claims = Self {
            row_height: template.rect.h + gap,
            template,
            rows: LazyList::default(),
            icons: ProductIcons::default(),
            loading,
            claims: Vec::new(),
            queue: VecDeque::new(),
            waited: 0.0,
            requested: false,
            claiming: false,
            ready: false,
            hovered: None,
        };
        claims.set_ready(stage, false);
        claims.update_button(stage);
        Some(claims)
    }

    fn set_ready(&mut self, stage: &mut Stage, ready: bool) {
        self.ready = ready;
        let any = !self.claims.is_empty();
        stage.change(|root| {
            nodes::show(root, LOADED, ready && any);
            nodes::show(root, "no_content_container", ready && !any);
            nodes::show(root, LOADING_CONTENTS, !ready);
        });
    }

    fn update_button(&self, stage: &mut Stage) {
        let enabled = !self.claims.is_empty() && !self.claiming && !self.requested;
        stage.with(|root| nodes::enable(root, CLAIM, enabled));
    }

    pub fn use_wallets(&mut self, stage: &mut Stage, wallets: &WalletAddresses) {
        self.queue.extend(wallets.all().cloned());
        if wallets.all().next().is_none() {
            self.set_ready(stage, true);
            self.update_button(stage);
        }
    }

    pub fn settled(&self) -> Option<&[NftClaim]> {
        self.ready.then_some(&*self.claims)
    }

    pub fn receive(&mut self, stage: &mut Stage, claims: Vec<NftClaim>) {
        self.claims.extend(claims.into_iter().filter(|claim| claim.claimed < claim.limit));
        self.rows.set_heights(std::iter::repeat_n(self.row_height, self.claims.len()));
        self.requested = false;
        if self.queue.is_empty() {
            self.set_ready(stage, true);
            self.update_button(stage);
        }
    }

    pub fn finish(&mut self, ctx: &mut Ctx, stage: &mut Stage, result: i16) {
        let message = match result {
            SUCCESS => text(ctx.state, "collectibles.claiming.success"),
            code => text_with(ctx.state, "collectibles.claiming.failed", &[("id", &code.to_string())]),
        };
        notify(ctx, message);
        if result == SUCCESS {
            self.claims.clear();
            self.icons.clear();
            self.rows.set_heights([]);
            stage.panel.labels.retain(|slot| !slot.starts_with(ROW));
        }
        self.claiming = false;
        self.update_button(stage);
        self.set_ready(stage, true);
    }

    pub fn click(&mut self, ctx: &mut Ctx, stage: &mut Stage, path: &[String]) {
        if has(path, CLAIM) {
            self.claiming = true;
            self.update_button(stage);
            ctx.post(&ClaimNftClaims::default());
            self.set_ready(stage, false);
        }
    }

    pub fn hover(&mut self, stage: &mut Stage, path: &[String]) {
        let hovered = path.iter().find_map(|name| name.strip_prefix(ROW)?.parse().ok());
        if self.hovered == hovered {
            return;
        }
        let before = std::mem::replace(&mut self.hovered, hovered);
        for (index, tone) in [(before, Tone::Normal), (hovered, Tone::Hovered)] {
            if let Some(index) = index {
                stage.with(|root| root.find_mut(&format!("{ROW}{index}")).map(|row| tint(row, Palette::Missing, tone)));
            }
        }
    }

    pub fn ask(&mut self, ctx: &mut Ctx, elapsed: f64) {
        if self.queue.is_empty() {
            self.waited = 0.0;
            return;
        }
        self.waited += elapsed;
        if self.waited < REQUEST_INTERVAL {
            return;
        }
        self.waited = 0.0;
        if self.requested {
            return;
        }
        if let Some(wallet) = self.queue.pop_front() {
            ctx.post(&GetNftClaims(wallet));
            self.requested = true;
        }
    }

    fn build_rows(&mut self, state: &mut State, stage: &mut Stage) {
        let Self { template, rows, icons, claims, hovered, row_height, .. } = self;
        let mut built = Vec::new();
        let rebuilt = with_catalogue(state, |catalogue| {
            let list = stage.root().and_then(|root| lists::items_mut(root, LIST))?;
            Some(rows.refresh(list, |index, _| {
                if built.is_empty() {
                    icons.clear();
                }
                built.push(index);
                let claim = &claims[index];
                let mut row = template.clone();
                row.name = format!("{ROW}{index}").into();
                row.rect.h = *row_height;
                let product = if claim.item.product_type == PET { Product::Nothing } else { icon(&claim.item) };
                icons.fill_in(&mut row, &format!("{ROW}{index}:icon"), &product, catalogue);
                nodes::caption(&mut row, "item_name", item_name(catalogue.gamedata, &claim.item));
                nodes::caption(&mut row, "amount_text", format!("x{}", claim.limit - claim.claimed));
                nodes::caption(&mut row, "wallet_text", claim.wallet.address());
                let tone = if *hovered == Some(index) { Tone::Hovered } else { Tone::Normal };
                tint(&mut row, Palette::Missing, tone);
                for part in ["collection_text", "expires_text"] {
                    if let Some(node) = row.find_mut(part) {
                        node.name = format!("{part}:{index}").into();
                    }
                }
                row
            }))
        });
        if rebuilt.flatten() != Some(true) {
            return;
        }
        stage.panel.labels.retain(|slot| !slot.starts_with(ROW));
        for index in built {
            let claim = &self.claims[index];
            let set = text(state, &format!("collectibles.set.{}", claim.set_id));
            let set = if set.is_empty() { claim.set_name.clone() } else { set };
            let collection = format!("<b>{}</b> {set}", text(state, "collectibles.claim.collection"));
            let expires = format!("<b>{}</b> {}", text(state, "collectibles.claim.expiration"), dates::day(claim.valid_to_ms));
            stage.html(state, &format!("collection_text:{index}"), &format!("{ROW}{index}:collection"), &collection);
            stage.html(state, &format!("expires_text:{index}"), &format!("{ROW}{index}:expires"), &expires);
        }
        stage.panel.resettle();
    }

    pub fn draw(&mut self, state: &mut State, stage: &mut Stage, elapsed: f64) {
        if !self.ready {
            return self.loading.advance(state, elapsed);
        }
        self.build_rows(state, stage);
        self.icons.draw(state);
    }

    pub fn slots<'a>(&'a self, slots: &mut Slots<'a>) {
        if self.ready {
            slots.extend(self.icons.bitmaps());
        } else {
            slots.push(self.loading.bitmap());
        }
    }
}
