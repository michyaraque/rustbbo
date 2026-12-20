mod hub;
mod loader;
mod model;
mod progress;
mod purchase;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{HabbiconData, HabbiconShopData, RoomUseHabbicon, UserHabbicon, UserHabbicons};
use proto::wire::Reader;

use self::hub::{HubAction, HubView};
use self::loader::Loader;
use self::model::{Entry, SetModel};
use self::purchase::{PurchaseAction, PurchaseView};
use crate::session::activity_points::flag;
use crate::habbicons::sections::{display_name, localized};
use crate::habbicons::{ENABLED, ImageKey, LINK_PREFIX, library};
use crate::host::{Client, Ctx, Event, Frame};
use crate::content::localization::Params;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

const NAME: &str = "game_habbicons";
const NEW_HABBICON: &str = "notification.new.habbicon";
const OPEN: &str = "open";

#[derive(Default)]
pub struct HabbiconsModule {
    configured: bool,
    loader: Loader,
    hub: Option<HubView>,
    purchase: Option<PurchaseView>,
    notify: Vec<i32>,
}

impl ModuleDef<Client> for HabbiconsModule {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("Habbicons: owned and shop data, the asset library, the habbicon hub and its purchase confirmation")
        .autoload(38)
        .layer(114)
        .packets(&[
            "UserHabbicons",
            "UserHabbiconStatusChanged",
            "HabbiconShopData",
            "HabbiconInfo",
            "RoomUseHabbicon",
            "PurchaseOK",
            "NotEnoughBalance",
            "PurchaseError",
            "PurchaseNotAllowed",
        ]);
}

pub fn texts(ctx: &Ctx) -> impl Fn(&str) -> Option<String> + use<> {
    let gamedata = ctx.state.boot.as_ref().map(|b| b.gamedata.clone());
    move |key: &str| gamedata.as_ref().and_then(|g| g.texts.get(key))
}

impl HabbiconsModule {
    fn configure(&mut self, ctx: &mut Ctx) {
        if self.configured {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.configured = true;
        let habbicons = &mut ctx.state.habbicons;
        habbicons.enabled = flag(&boot.gamedata.variables, ENABLED);
        if habbicons.enabled {
            habbicons.library.configure(library::configured_root(&boot.gamedata));
            habbicons.library.ensure_loaded();
        }
    }

    fn enabled(ctx: &Ctx) -> bool {
        ctx.state.habbicons.enabled
    }

    fn open_hub(&mut self, ctx: &mut Ctx) {
        if !Self::enabled(ctx) {
            return;
        }
        ctx.state.habbicons.store.reset_unseen();
        let Some(boot) = ctx.state.boot.clone() else { return };
        let hub = self.hub.get_or_insert_with(|| HubView::new(&boot.content.ui.habbicons.hub));
        hub.show(&mut ctx.state.ui);
    }

    fn notify_new(&mut self, ctx: &mut Ctx) {
        if self.notify.is_empty() {
            return;
        }
        let texts = texts(ctx);
        for id in std::mem::take(&mut self.notify) {
            let name = {
                let habbicons = &ctx.state.habbicons;
                match habbicons.library.name_key(id).filter(|k| !k.is_empty()) {
                    Some(_) => display_name(&habbicons.library, &texts, id),
                    None => id.to_string(),
                }
            };
            let text = localized(&texts, NEW_HABBICON, NEW_HABBICON).fill_param("habbicon_name", &name);
            let icon = {
                let state = &mut *ctx.state;
                state.habbicons.library.image(&mut state.assets, ImageKey::preview(id));
                notification_icon(id)
            };
            ctx.emit(Event::Notify(
                Notification::new(text, NotificationStyle::HabbiconReceived).icon(icon).link(crate::habbicons::OPEN_LINK),
            ));
        }
    }

    fn purchase_settled(&mut self, ctx: &mut Ctx, ok: bool, failed: bool) {
        if !ctx.state.habbicons.store.settle_purchase() {
            return;
        }
        if failed {
            if let Some(view) = self.purchase.as_mut() {
                view.purchase_failed(ctx.state.ui.time);
            }
            return;
        }
        self.purchase = None;
        if ok && ctx.state.habbicons.store.request_shop_data(true) {
            ctx.send("GetHabbiconShopData", |_| {});
        }
    }

    fn hub_action(&mut self, ctx: &mut Ctx, action: HubAction) {
        let store = &mut ctx.state.habbicons.store;
        match action {
            HubAction::Info(id) => ctx.send("GetHabbiconInfo", |w| {
                w.int(id);
            }),
            HubAction::Claim(id) => {
                store.begin_purchase();
                ctx.send("ClaimHabbicon", |w| {
                    w.int(id);
                });
            }
            HubAction::Favorite(id) => ctx.send("FavoriteHabbicon", |w| {
                w.int(id);
            }),
            HubAction::Unfavorite(id) => ctx.send("UnfavoriteHabbicon", |w| {
                w.int(id);
            }),
            HubAction::BuyEntry(entry) => self.open_purchase(ctx, PurchaseTarget::Entry(entry)),
            HubAction::BuySet(set) => self.open_purchase(ctx, PurchaseTarget::Set(set)),
        }
    }

    fn open_purchase(&mut self, ctx: &mut Ctx, target: PurchaseTarget) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let allowed = match &target {
            PurchaseTarget::Entry(e) => e.purchasable,
            PurchaseTarget::Set(s) => s.can_buy,
        };
        if !Self::enabled(ctx) || !allowed {
            return;
        }
        let texts = texts(ctx);
        let icons = crate::session::activity_points::CurrencyIcons::new(boot.gamedata.clone());
        let layout = &boot.content.ui.habbicons.purchase;
        let store = &ctx.state.habbicons.store;
        let mut view = match target {
            PurchaseTarget::Entry(entry) => PurchaseView::habbicon(layout, entry, store, &texts, &icons),
            PurchaseTarget::Set(set) => PurchaseView::set(layout, set, &texts, &icons),
        };
        crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
        self.purchase = Some(view);
    }

    fn purchase_action(&mut self, ctx: &mut Ctx, action: PurchaseAction) {
        match action {
            PurchaseAction::Close => self.purchase = None,
            PurchaseAction::BuyHabbicon(id) => {
                ctx.state.habbicons.store.begin_purchase();
                ctx.send("BuyHabbicon", |w| {
                    w.int(id);
                });
            }
            PurchaseAction::BuyCollection(id) => {
                ctx.state.habbicons.store.begin_purchase();
                ctx.send("BuyHabbiconCollection", |w| {
                    w.int(id);
                });
            }
        }
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(view) = self.purchase.as_mut()
            && let Some(action) = view.press(&ctx.state.ui, x, y)
        {
            self.purchase_action(ctx, action);
            return;
        }
        let Some(hub) = self.hub.as_mut() else { return };
        let now = ctx.state.ui.time;
        if let Some(action) = hub.press(&ctx.state.ui, x, y, now) {
            self.hub_action(ctx, action);
        }
    }
}

enum PurchaseTarget {
    Entry(Entry),
    Set(SetModel),
}

pub fn notification_icon(id: i32) -> NotificationIcon {
    let mut key = String::new();
    ImageKey::preview(id).write_into(&mut key);
    NotificationIcon::Asset(key)
}

impl Module<Client> for HabbiconsModule {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        self.configure(ctx);
        if !Self::enabled(ctx) {
            return;
        }
        match name {
            "UserHabbicons" => {
                let Ok(message) = UserHabbicons::parse(r) else { return };
                let fresh = ctx.state.habbicons.store.user_habbicons(message);
                self.notify.extend(fresh);
            }
            "UserHabbiconStatusChanged" => {
                let Ok(changed) = UserHabbicon::parse(r) else { return };
                let fresh = ctx.state.habbicons.store.status_changed(changed.habbicon_id, changed.state);
                self.notify.extend(fresh);
            }
            "HabbiconShopData" => {
                let Ok(data) = HabbiconShopData::parse(r) else { return };
                ctx.state.habbicons.store.shop_data(data);
            }
            "HabbiconInfo" => {
                let Ok(data) = HabbiconData::parse(r) else { return };
                ctx.state.habbicons.store.info(data);
            }
            "RoomUseHabbicon" => {
                let Ok(used) = RoomUseHabbicon::parse(r) else { return };
                ctx.emit(Event::UseHabbicon { room_index: used.room_index, habbicon_id: used.habbicon_id });
            }
            "PurchaseOK" => self.purchase_settled(ctx, true, false),
            "NotEnoughBalance" => self.purchase_settled(ctx, false, false),
            "PurchaseError" | "PurchaseNotAllowed" => self.purchase_settled(ctx, false, true),
            _ => {}
        }
        self.notify_new(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) => {
                self.configure(ctx);
                let Some(rest) = link.strip_prefix(LINK_PREFIX) else { return };
                if Self::enabled(ctx) && rest.split('/').next() == Some(OPEN) {
                    self.open_hub(ctx);
                }
            }
            Event::Press { x, y } => self.press(ctx, *x as i32, *y as i32),
            Event::Hover { x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                if let Some(view) = self.purchase.as_mut() {
                    view.window.hover(x, y, false);
                }
                if let Some(hub) = self.hub.as_mut() {
                    hub.hover(x, y);
                }
            }
            Event::Release { .. } => {
                if let Some(hub) = self.hub.as_mut() {
                    hub.release();
                }
            }
            Event::Wheel { steps, x, y } => {
                if let Some(hub) = self.hub.as_mut() {
                    hub.wheel(*x as i32, *y as i32, *steps);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.configure(ctx);
        if !Self::enabled(ctx) {
            return;
        }
        let state = &mut *ctx.state;
        if self.loader.pump(&state.assets.http, &mut state.habbicons.library) {
            state.habbicons.store.assets_loaded();
        }
        if let Some(view) = self.purchase.as_mut() {
            view.tick(state.ui.time);
        }
        if let Some(hub) = self.hub.as_mut() {
            hub.update(dt);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !Self::enabled(ctx) {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = texts(ctx);
        let state = &mut *ctx.state;
        if let Some(hub) = self.hub.as_mut() {
            hub.draw(&boot, state, &texts, frame);
        }
        if let Some(view) = self.purchase.as_mut() {
            view.draw(&boot, state, frame);
        }
    }
}
