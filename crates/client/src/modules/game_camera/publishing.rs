use proto::messages::{PhotoCompetition, PictureZoom, PublishPhoto, PurchasePhoto};

use super::purchase::{Loading, PurchaseDialog, Request, Sections, UNKNOWN_PRICES};
use super::tracking::Tracked;
use super::{ALERT_TITLE, Camera, EFFECTS_ENABLED, TOO_MUCH, alert, env, tracking};
use crate::host::{Boot, Ctx, Event, Flight, ToolbarIcon};
use crate::session::wallet::DUCKETS;

const PHOTO_URL_BASE: &str = "stories.image_url_base";
const URL_PREFIX: &str = "url.prefix";
const RENDER_LIMIT: &str = "${camera.render.count.info}";

impl Camera {
    pub(super) fn open_purchase(&mut self, ctx: &mut Ctx, boot: &Boot) {
        self.dialog = None;
        let effects_enabled = boot.gamedata.variables.boolean(EFFECTS_ENABLED);
        if ctx.state.me.as_ref().is_some_and(|me| me.account_safety_locked) {
            alert(ctx, ALERT_TITLE, "${notifications.text.safety_locked}");
            if !effects_enabled {
                self.close_lab(ctx);
            }
            return;
        }
        let Some(lab) = self.lab.as_mut() else { return };
        lab.window.visible = false;
        let ui = &boot.content.ui;
        let sections = Sections::configured(&boot.gamedata.variables);
        let screen = ctx.state.screen.size();
        let mut dialog = PurchaseDialog::new(&ui.camera.purchase.root, sections, self.prices, screen, ui, &mut ctx.state.text);
        let photo = lab.photo();
        let zoom = if photo.zoom == PictureZoom::Double { PictureZoom::Double } else { lab.zoom() };
        let sent = photo.picture.photo(&lab.filters(), zoom);
        ctx.state.ui.activate(dialog.window.id());
        tracking::log(ctx, Tracked::PurchaseOpened);
        match sent {
            Ok(photo) => ctx.post(&photo),
            Err(e) => {
                log::warn!("room picture: {e}");
                dialog.fail(&mut self.rendered, &mut ctx.state.assets);
                alert(ctx, ALERT_TITLE, TOO_MUCH);
            }
        }
        self.dialog = Some(dialog);
    }

    pub(super) fn request(&mut self, ctx: &mut Ctx, request: Request) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.clone()) else { return };
        if !dialog.accepts(request) {
            return;
        }
        let prices = self.prices.unwrap_or(UNKNOWN_PRICES);
        let (credits, duckets) = match request {
            Request::Purchase => (prices.credit_price, prices.ducket_price),
            Request::Publish => (0, prices.publish_ducket_price),
            Request::Compete => (0, 0),
        };
        if let Some(shortage) = ctx.state.wallet.shortage(credits, duckets, DUCKETS) {
            return ctx.emit(shortage.alert(&boot.gamedata));
        }
        dialog.begin(request, &boot.gamedata, &boot.content.ui, &mut ctx.state.text);
        match request {
            Request::Purchase => ctx.post(&PurchasePhoto),
            Request::Publish => ctx.post(&PublishPhoto),
            Request::Compete => ctx.post(&PhotoCompetition),
        }
    }

    pub(super) fn open_published_page(&self, ctx: &Ctx) {
        let (Some(dialog), Some(boot), Some(me)) = (self.dialog.as_ref(), ctx.state.boot.as_ref(), ctx.state.me.as_ref()) else { return };
        let prefix = boot.gamedata.variables.get(URL_PREFIX).unwrap_or_default();
        crate::engine::browser::open(&format!("{prefix}/profile/{}/photo/{}", me.name, dialog.extra_data_id()));
    }

    pub(super) fn storage_url(&mut self, ctx: &mut Ctx, url: &str) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.as_ref()) else { return };
        if url.is_empty() {
            dialog.fail(&mut self.rendered, &mut ctx.state.assets);
            return alert(ctx, ALERT_TITLE, RENDER_LIMIT);
        }
        let base = boot.gamedata.variables.get(PHOTO_URL_BASE).unwrap_or_default();
        dialog.load(&ctx.state.assets.http, &format!("{base}{url}"));
    }

    pub(super) fn purchased(&mut self, ctx: &mut Ctx) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.clone()) else { return };
        let icon = dialog.icon(&mut self.rendered, &mut ctx.state.assets);
        dialog.purchased(&boot.gamedata, &boot.content.ui, &mut ctx.state.text);
        if let Some((from, image)) = icon {
            ctx.emit(Event::FlyToIcon(Box::new(Flight { icon: ToolbarIcon::Inventory, from, image: vec![image] })));
        }
    }

    pub(super) fn poll_dialog(&mut self, ctx: &mut Ctx) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.clone()) else { return };
        let now_ms = ctx.time() * 1000.0;
        let loaded = dialog.poll(&mut self.rendered, &boot.gamedata, &mut env(ctx.state, now_ms), &boot.content.ui);
        if loaded == Some(Loading::Failed) {
            alert(ctx, ALERT_TITLE, RENDER_LIMIT);
        }
    }
}
