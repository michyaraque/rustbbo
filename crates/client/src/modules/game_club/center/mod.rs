mod badge;
mod breakdown;
mod view;
mod views;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ClubGiftInfo, ClubOfferSource, GetClubGift, GetClubOffers, KickbackInfo, ScrGetKickbackInfo, parse_badges};
use proto::wire::Reader;
use render::Quad;

use self::badge::ClubBadge;
use self::breakdown::{Breakdown, BubblePress};
use self::view::{CenterView, Click, Facts, Payday, Writer};
use crate::host::{Client, Ctx, Event, Frame};
use crate::imaging::pet_image::place;
use crate::imaging::portrait::Faces;
use crate::session::club::{BUY_PAGE, GIFTS_PAGE};

const LINK_PREFIX: &str = "habboUI";
const LINK_OPEN: &str = "open";
const LINK_CENTER: &str = "hccenter";
const PAYDAY_LINK: &str = "habbopages/hcpayday";
const BENEFITS_LINK: &str = "habbopages/habboclub";
const ACTIVITY_ENABLED: &str = "hccenter.activity.enabled";
const UPDATE_INTERVAL: f64 = 10.0;
const PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: 4, head_only: false };
const AVATAR_SCALE: f32 = 2.0;

#[derive(Default)]
pub struct ClubCenter {
    view: Option<CenterView>,
    bubble: Option<Breakdown>,
    kickback: Option<KickbackInfo>,
    gifts: i32,
    badge: ClubBadge,
    requested: bool,
    updated_at: Option<f64>,
    composer: Composer,
    avatar: Vec<Quad>,
    figure: (String, Vec<FigureEntry>),
    swallow_click: bool,
}

impl ModuleDef<Client> for ClubCenter {
    const MANIFEST: Manifest = Manifest::new("game_club_center")
        .views(views::VIEWS)
        .describe("Club center with the membership status, the payday and the monthly gifts")
        .deps(&["game_club"])
        .autoload(41)
        .layer(113)
        .packets(&["ClubGiftInfo", "ScrSendKickbackInfo", "Badges"]);
}

fn opens_center(link: &str) -> bool {
    let mut parts = link.split('/');
    parts.next() == Some(LINK_PREFIX) && parts.next() == Some(LINK_OPEN) && parts.next() == Some(LINK_CENTER)
}

fn payday(ctx: &Ctx) -> Payday {
    let value = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(ACTIVITY_ENABLED)).unwrap_or_default();
    if matches!(value.as_str(), "" | "1" | "true") { Payday::Enabled } else { Payday::Disabled }
}

impl ClubCenter {
    fn show(&mut self, ctx: &mut Ctx) {
        if self.view.is_none() {
            let Some(boot) = ctx.state.boot.clone() else { return };
            let payday = payday(ctx);
            let mut writer = Writer { ui: &boot.content.ui, cache: &mut ctx.state.text, gamedata: &boot.gamedata };
            self.view = Some(CenterView::new(&mut writer, payday));
            ctx.post(&GetClubOffers { source: ClubOfferSource::QuickBuyDialog });
        }
        let stale = self.updated_at.is_none_or(|at| ctx.time() - at > UPDATE_INTERVAL);
        if stale && !self.requested {
            self.requested = true;
            ctx.send("GetBadges", |_| {});
            ctx.post(&GetClubGift);
            ctx.post(&ScrGetKickbackInfo);
        } else {
            self.populate(ctx);
        }
    }

    fn close(&mut self) {
        self.view = None;
        self.bubble = None;
        self.requested = false;
        self.avatar.clear();
    }

    fn populate(&mut self, ctx: &mut Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.clone()) else { return };
        let now = ctx.time();
        let state = &mut *ctx.state;
        let facts = Facts { kickback: self.kickback.as_ref(), purse: &state.club.purse, gifts: self.gifts, badge: self.badge.code(), now };
        let mut writer = Writer { ui: &boot.content.ui, cache: &mut state.text, gamedata: &boot.gamedata };
        view.populate(&mut writer, &facts);
    }

    fn open_breakdown(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(anchor) = self.view.as_ref().and_then(CenterView::breakdown_anchor) else { return };
        let Some(info) = self.kickback.as_ref() else { return };
        let width = ctx.state.screen.size().0;
        let bubble = Breakdown::new(&boot.content.ui, &mut ctx.state.text, &boot.gamedata.texts, info, anchor, width);
        ctx.state.ui.activate(bubble.id());
        self.bubble = Some(bubble);
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        self.swallow_click = false;
        if let Some(press) = self.bubble.as_ref().and_then(|b| b.press(&ctx.state.ui, x, y)) {
            if press == BubblePress::LearnMore {
                ctx.emit(Event::ClientLink(PAYDAY_LINK.into()));
            }
            self.bubble = None;
            self.swallow_click = true;
            return;
        }
        if let Some(view) = self.view.as_mut() {
            view.dialog.press(&ctx.state.ui, x, y);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if std::mem::take(&mut self.swallow_click) {
            return;
        }
        self.bubble = None;
        let Some(view) = self.view.as_ref() else { return };
        if let Some(link) = view.link_at(&ctx.state.ui, x, y) {
            ctx.emit(Event::ClientLink(link));
            return;
        }
        match view.click(&ctx.state.ui, x, y) {
            Some(Click::Close) => self.close(),
            Some(Click::Payday) => ctx.emit(Event::ClientLink(PAYDAY_LINK.into())),
            Some(Click::Breakdown) => self.open_breakdown(ctx),
            Some(Click::Benefits) => ctx.emit(Event::ClientLink(BENEFITS_LINK.into())),
            Some(Click::Gifts) => ctx.emit(Event::OpenCatalogPage(GIFTS_PAGE.into())),
            Some(Click::Buy) => ctx.emit(Event::OpenCatalogPage(BUY_PAGE.into())),
            None => {}
        }
    }

    fn draw_avatar(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let (Some(boot), Some(me)) = (state.boot.as_ref(), state.me.as_ref()) else { return };
        if self.figure.0 != me.figure {
            self.figure = (me.figure.clone(), parse_figure(&me.figure));
        }
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        faces.at_origin(&mut self.composer, &self.figure.1, PORTRAIT, &mut self.avatar);
        place(&mut self.avatar, 0.0, 0.0, AVATAR_SCALE);
    }
}

impl Module<Client> for ClubCenter {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "ClubGiftInfo" => {
                let Ok(info) = ClubGiftInfo::parse(r) else { return };
                self.gifts = info.available;
                self.populate(ctx);
            }
            "ScrSendKickbackInfo" => {
                let Ok(info) = KickbackInfo::parse(r) else { return };
                self.kickback = Some(info);
                self.requested = false;
                self.updated_at = Some(ctx.time());
                self.populate(ctx);
            }
            _ => {
                if let Ok(fragment) = parse_badges(r) {
                    self.badge.receive(fragment);
                }
            }
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ClientLink(ref link) if opens_center(link) => self.show(ctx),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Release { .. } => {
                if let Some(view) = self.view.as_mut() {
                    view.dialog.release();
                }
            }
            Event::Hover { x, y } => {
                if let Some(view) = self.view.as_mut()
                    && view.dialog.hover(x as i32, y as i32)
                {
                    self.bubble = None;
                }
                if let Some(bubble) = self.bubble.as_mut() {
                    bubble.hover(x as i32, y as i32);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.view.is_none() {
            return;
        }
        self.draw_avatar(ctx);
        let (Some(boot), Some(view)) = (ctx.state.boot.clone(), self.view.as_mut()) else { return };
        view.dialog.place(ctx);
        view.draw(&boot.content.ui, ctx.state, frame, &self.avatar);
        if let Some(bubble) = self.bubble.as_mut() {
            bubble.draw(&boot.content.ui, ctx.state, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::club::CENTER_LINK;

    #[test]
    fn only_the_center_link_opens_the_window() {
        assert!(opens_center(CENTER_LINK));
        assert!(opens_center("habboUI/open/hccenter/extra"));
        assert!(!opens_center("habboUI/open/vault"));
        assert!(!opens_center("habboUI/open"));
    }
}
