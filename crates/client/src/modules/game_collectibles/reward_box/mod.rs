use std::collections::VecDeque;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{CollectibleItem, LootBoxResult, LootBoxState, RedeemNftLootBox};
use proto::wire::Reader;

use super::nodes;
use super::stage::{notify, text, text_with};
use super::treasure;
use crate::collectibles::names::{item_name, rarity_color};
use crate::collectibles::preview::ProductPreview;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};
use crate::imaging::turning::{STAR_SPEED, Turning};
use crate::modules::game_furni::widget::FurniWidget;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const VIEW: &str = "collectible_reward";
const PRODUCT: &str = "product_image";
const PREVIEW_SLOT: &str = "reward_preview";
const STAR: &str = "rotating_star";
const OK: &str = "ok_button";

struct Card {
    panel: Panel,
    preview: ProductPreview,
    star: Turning,
    drawn_at: f64,
}

#[derive(Default)]
pub struct RewardBoxes {
    card: Option<Card>,
    queue: VecDeque<CollectibleItem>,
}

impl ModuleDef<Client> for RewardBoxes {
    const MANIFEST: Manifest = Manifest::new("game_collectibles_reward_box")
        .describe("What is found inside the collectible reward boxes")
        .deps(&["game_collectibles"])
        .autoload(41)
        .packets(&["RedeemNftLootBoxState", "RedeemNftLootBoxResult"])
        .layer(195);
}

impl Card {
    fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?;
        let mut star = Turning::new(STAR, STAR_SPEED);
        star.attach(&mut panel.window.root);
        if let Some(widget) = panel.window.node_mut(PRODUCT) {
            ProductPreview::build(ctx.state, widget, PREVIEW_SLOT);
        }
        Some(Self { panel, preview: ProductPreview::new(PREVIEW_SLOT), star, drawn_at: ctx.time() })
    }

    fn show(&mut self, ctx: &mut Ctx, item: &CollectibleItem) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let color = rarity_color(&item.rarity);
        let root = &mut self.panel.window.root;
        root.colorize(color);
        nodes::colorize(root, "background", color);
        nodes::caption(root, "product_name", item_name(&boot.gamedata, item));
        nodes::caption(root, "rarity_text", item.rarity.to_uppercase());
        let found = self.preview.show(root, ctx.state, item);
        self.panel.resettle();
        treasure::report(ctx, found);
    }
}

impl RewardBoxes {
    fn next(&mut self, ctx: &mut Ctx) {
        let Some(item) = self.queue.pop_front() else {
            self.card = None;
            return;
        };
        if self.card.is_none() {
            self.card = Card::open(ctx);
        }
        if let Some(card) = self.card.as_mut() {
            card.show(ctx, &item);
        }
    }

    fn opened(&mut self, ctx: &mut Ctx, state: LootBoxState) {
        if state.started {
            return;
        }
        if ctx.state.me.as_ref().is_some_and(|me| me.id == state.opener_id) {
            self.queue.push_back(state.reward);
            if self.card.is_none() {
                self.next(ctx);
            }
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let someone = text(ctx.state, "generic.someone");
        let item = item_name(&boot.gamedata, &state.reward);
        let message = text_with(ctx.state, "collectibles.reward_box.notif.desc", &[("name", &someone), ("item", &item)]);
        let prize = NotificationIcon::Collectible(Box::new(state.reward));
        ctx.emit(Event::Notify(Notification::new(message, NotificationStyle::NftOpening).icon(prize)));
    }
}

impl Module<Client> for RewardBoxes {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "RedeemNftLootBoxState" {
            match LootBoxState::parse(r) {
                Ok(state) => self.opened(ctx, state),
                Err(e) => log::warn!("{name}: {e}"),
            }
            return;
        }
        let key = match LootBoxResult::parse(r) {
            Ok(LootBoxResult::Fail) => "generic.error",
            Ok(LootBoxResult::NotInCollectorWallet) => "collectibles.reward_box.wrong_wallet",
            Ok(LootBoxResult::Success | LootBoxResult::Other(_)) => return,
            Err(e) => return log::warn!("{name}: {e}"),
        };
        notify(ctx, text(ctx.state, key));
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::LootBox } => ctx.emit(Event::Alert(Alert {
                kind: AlertKind::ConfirmThen(ConfirmAction::OpenLootBox(furni_id)),
                title: "${collectibles.reward_box.confirm_title}".into(),
                summary: "${collectibles.reward_box.confirm_description}".into(),
            })),
            Event::Confirmed(ConfirmAction::OpenLootBox(furni_id)) => ctx.post(&RedeemNftLootBox(furni_id)),
            _ => {
                let path = self.card.as_mut().and_then(|card| card.panel.clicked(&ctx.state.ui, event));
                if path.is_some_and(|path| is_close(&path) || has(&path, OK)) {
                    self.next(ctx);
                }
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(card) = self.card.as_mut() else { return };
        let now = ctx.time();
        let elapsed = (now - std::mem::replace(&mut card.drawn_at, now)).max(0.0);
        card.star.advance(ctx.state, elapsed);
        card.preview.draw(ctx.state, now * 1000.0);
        let slots = [card.star.bitmap(), (card.preview.slot(), card.preview.quads())];
        card.panel.draw(ctx, frame, &slots);
    }
}
