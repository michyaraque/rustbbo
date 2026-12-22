use ahash::AHashMap;
use avatar::figure::parse_figure;
use proto::crypto::{OsRandom, Random};
use proto::messages::Friend;

use super::gift::{BOX_IMAGE, GiftClick, GiftDialog, MESSAGE_FIELD, MESSAGE_MAX, NAME_FIELD, NAME_MAX, Sender, Target};
use super::mode::CatalogType;
use super::product::alert;
use super::suggestions::Step;
use super::{Catalog, NAME};
use crate::imaging::furni_image::{FurniLook, Wrapped};
use crate::host::{AlertKind, Ctx, Focus, tab_next};
use crate::imaging::image_box;
use crate::imaging::portrait::Faces;

const MODERATOR: i32 = 5;
const KEY_UP: i32 = 38;
const KEY_DOWN: i32 = 40;
const GIFT_SHOP: &str = "gift_shop";
const TRACKING_CATEGORY: &str = "Catalog";
pub(super) const BUY_AS_GIFT: &str = "client.buy_as_gift.clicked";

pub(super) fn log_event(ctx: &mut Ctx, kind: &str, action: &str) {
    ctx.send("EventLog", |w| {
        w.str(TRACKING_CATEGORY).str(kind).str(action).str("").int(0);
    });
}

fn friend_names(friends: &AHashMap<i32, Friend>) -> impl Iterator<Item = &str> {
    let mut friends: Vec<&Friend> = friends.values().collect();
    friends.sort_unstable_by_key(|friend| friend.id);
    friends.into_iter().map(|friend| friend.name.as_str())
}

fn random_pick() -> usize {
    let mut bytes = [0; 4];
    OsRandom.fill(&mut bytes);
    u32::from_le_bytes(bytes) as usize
}

impl Catalog {
    pub(super) fn open_gift(&mut self, ctx: &mut Ctx) {
        let (Some(boot), Some(config)) = (ctx.state.boot.clone(), self.wrapping.as_ref()) else { return };
        let Some(confirmation) = self.confirmation.take() else { return };
        let p = confirmation.purchase;
        let (name, moderator) = ctx.state.me.as_ref().map_or((String::new(), false), |m| (m.name.clone(), m.security_level >= MODERATOR));
        let target = Target { page_id: p.page_id, offer_id: p.offer_id, extra: p.extra };
        let sender = Sender { name: &name, moderator };
        let mut dialog = GiftDialog::new(&boot.content.ui.catalog, config, &boot.gamedata, sender, target, random_pick());
        dialog.window.center(ctx.state.screen.size());
        let field = match &self.gift_receiver {
            Some(receiver) => {
                dialog.set_receiver(receiver.clone());
                MESSAGE_FIELD
            }
            None => NAME_FIELD,
        };
        self.gift = Some(dialog);
        ctx.state.focus = Some(Focus::new(NAME, field, ""));
        log_event(ctx, "clickConfirm", BUY_AS_GIFT);
    }

    pub(super) fn close_gift(&mut self, ctx: &mut Ctx) -> bool {
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, NAME_FIELD) || f.is(NAME, MESSAGE_FIELD)) {
            ctx.state.focus = None;
        }
        self.gift.take().is_some()
    }

    pub(super) fn gift_tab(&mut self, ctx: &mut Ctx, field: &str, backward: bool) {
        let Some(dialog) = self.gift.as_ref() else { return };
        let Some(next) = tab_next(&[NAME_FIELD, MESSAGE_FIELD], field, backward) else { return };
        let text = if next == NAME_FIELD { &dialog.name } else { &dialog.message };
        ctx.state.focus = Some(Focus::tabbed(NAME, next, text.clone()));
    }

    pub(super) fn gift_click(&mut self, ctx: &mut Ctx, click: GiftClick) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(dialog) = self.gift.as_mut() else { return };
        match click {
            GiftClick::Cancel => {
                self.close_gift(ctx);
            }
            GiftClick::Give => {
                if dialog.window.root.find("give_gift_button").is_some_and(|b| b.state == ui::skin::State::Disabled) {
                    return;
                }
                let gift = dialog.give();
                ctx.send("PurchaseFromCatalogAsGift", |w| gift.write(w));
                self.gift_receiver = None;
            }
            GiftClick::Name => {
                dialog.hide_suggestions();
                ctx.state.focus = Some(Focus::new(NAME, NAME_FIELD, dialog.name.clone()));
            }
            GiftClick::Message => ctx.state.focus = Some(Focus::new(NAME, MESSAGE_FIELD, dialog.message.clone())),
            GiftClick::Suggestion(row) => {
                if dialog.pick_suggestion(Some(row)) {
                    ctx.state.focus = Some(Focus::new(NAME, MESSAGE_FIELD, dialog.message.clone()));
                }
            }
            other => dialog.press(other, &boot.gamedata),
        }
    }

    pub(super) fn observe_gift(&mut self, ctx: &mut Ctx) {
        let Some(dialog) = self.gift.as_mut() else { return };
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let focus = ctx.state.focus.as_mut().filter(|f| f.owner == NAME);
        let field = focus.as_ref().map(|f| f.field);
        if let Some(f) = focus {
            let (target, max) = match f.field {
                NAME_FIELD => (&mut dialog.name, NAME_MAX),
                MESSAGE_FIELD => (&mut dialog.message, MESSAGE_MAX),
                _ => return dialog.set_texts(&boot.gamedata.texts, None),
            };
            if f.text.chars().count() > max {
                f.text = f.text.chars().take(max).collect();
            }
            target.clone_from(&f.text);
        }
        match field {
            Some(NAME_FIELD) if dialog.name_changed() => dialog.suggest(friend_names(&ctx.state.friends)),
            Some(MESSAGE_FIELD) => dialog.hide_suggestions(),
            _ => {}
        }
        dialog.set_texts(&boot.gamedata.texts, field);
    }

    pub(super) fn submit_gift_name(&mut self, ctx: &mut Ctx) {
        if let Some(dialog) = self.gift.as_mut()
            && dialog.pick_suggestion(None)
        {
            ctx.state.focus = Some(Focus::new(NAME, MESSAGE_FIELD, dialog.message.clone()));
        }
    }

    pub(super) fn gift_name_key(&mut self, ctx: &mut Ctx, code: i32) {
        let Some(dialog) = self.gift.as_mut() else { return };
        match code {
            KEY_UP => dialog.step_suggestion(Step::Previous),
            KEY_DOWN => {
                dialog.step_suggestion(Step::Next);
                dialog.suggest_everyone(friend_names(&ctx.state.friends));
            }
            _ => {}
        }
    }

    pub(super) fn give_gift_to(&mut self, ctx: &mut Ctx, receiver: Option<&str>) {
        if let Some(receiver) = receiver {
            self.gift_receiver = Some(receiver.to_string());
        }
        self.open_catalog_page(ctx, GIFT_SHOP, CatalogType::Normal);
    }

    pub(super) fn gift_receiver_not_found(&mut self, ctx: &mut Ctx) {
        let Some(dialog) = self.gift.as_mut() else { return };
        dialog.enable_give(true);
        ctx.emit(alert(
            AlertKind::Alert,
            "${catalog.gift_wrapping.receiver_not_found.title}",
            "${catalog.gift_wrapping.receiver_not_found.info}",
        ));
    }

    pub(super) fn draw_gift_images(&mut self, ctx: &mut Ctx) {
        self.gift_box.clear();
        self.gift_head.clear();
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(dialog) = self.gift.as_mut() else { return };
        if let (Some(look), Some(rect)) = (dialog.look.as_ref(), dialog.window.rect_of(BOX_IMAGE)) {
            let wrapped = Wrapped { direction: look.direction, frames: look.frames, center: [0.0, 0.0] };
            let furni = FurniLook { class: &look.class, state: 0, color: look.color };
            self.images.wrapped(&mut ctx.state.assets, &boot.gamedata, furni, wrapped, &mut self.gift_box);
            image_box::centre(&mut self.gift_box, (rect.w, rect.h));
        }
        if !dialog.show_face {
            return;
        }
        let Some(me) = ctx.state.me.as_ref() else { return };
        if self.figure.0 != me.figure {
            self.figure = (me.figure.clone(), parse_figure(&me.figure));
        }
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut ctx.state.assets };
        let size = faces.head(&mut self.composer, &self.figure.1, &mut self.gift_head);
        dialog.show_head(size);
    }
}
