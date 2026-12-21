mod bonus_rare;
mod compose;
mod config;
mod content;
mod countdown;
mod elements;
mod generic;
mod grid;
mod kit;
mod movers;
mod timer;
mod view;
mod widget;
mod views;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BonusRareInfo, CurrentTimingCode, ForwardToRandomPromotedRoom, GetBonusRareInfo, GetCurrentTimingCode, GetSecondsUntil, NavigatorSettings,
    RequestBadge, SecondsUntil,
};
use proto::wire::Reader;
use render::Quad;

use self::kit::{Action, Env, Request};
use self::view::LandingView;
use self::widget::AVATAR_IMAGE;
use crate::engine::browser;
use crate::host::{Client, Ctx, Event, Frame};
use crate::imaging::portrait::Faces;
use crate::session::wallet;
use crate::windows::WindowPainter;

const SOUTH_EAST: u8 = 2;

#[derive(Default)]
pub struct HotelView {
    view: Option<LandingView>,
    active: bool,
    ready: bool,
    composer: Composer,
    avatar: Vec<Quad>,
    pointer: (i32, i32),
}

impl ModuleDef<Client> for HotelView {
    const MANIFEST: Manifest = Manifest::new("game_hotel_view").views(views::VIEWS)
        .describe("Hotel view shown outside rooms")
        .autoload(36)
        .packets(&["NavigatorSettings", "CurrentTimingCode", "SecondsUntil", "BonusRareInfo"])
        .layer(1);
}

impl HotelView {
    fn activate(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.active = true;
        let view = self.view.get_or_insert_with(|| LandingView::new(&boot.content.ui.hotel_view.root, &boot.gamedata.variables));
        view.activate();
        Self::send(ctx, view.take_requests());
    }

    fn send(ctx: &mut Ctx, requests: Vec<Request>) {
        for request in requests {
            match request {
                Request::TimingCode(scheduling) => ctx.post(&GetCurrentTimingCode(scheduling)),
                Request::SecondsUntil(time) => ctx.post(&GetSecondsUntil(time)),
                Request::BonusRare => ctx.post(&GetBonusRareInfo),
            }
        }
    }

    fn perform(ctx: &mut Ctx, action: Action) {
        match action {
            Action::Catalog(page) => ctx.emit(Event::OpenCatalogPage(page)),
            Action::ClientLink(link) => ctx.emit(Event::ClientLink(link)),
            Action::WebLink(url) => browser::open_page(ctx, &url),
            Action::Credits => {
                if let Some(boot) = ctx.state.boot.as_ref() {
                    wallet::open_shop(&boot.gamedata.variables);
                }
            }
            Action::PromotedRoom(category) => ctx.post(&ForwardToRandomPromotedRoom(category)),
            Action::RequestBadge(code) => ctx.post(&RequestBadge(code)),
        }
    }

    fn draw_avatar(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let (Some(boot), Some(view)) = (state.boot.clone(), self.view.as_mut()) else { return };
        let Some(me) = state.me.as_ref() else { return };
        let figure = parse_figure(&me.figure);
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
        self.avatar.clear();
        if let Some(tex) = faces.avatar_image(&mut self.composer, &mut state.compositions, &figure, portrait, false, None) {
            self.avatar.push(Quad::sprite(tex, 0.0, 0.0, false));
            view.set_avatar_size((tex.w as i32, tex.h as i32));
        }
    }
}

fn assets_settled(assets: &crate::engine::assets::AssetStore, uri: &str) -> bool {
    assets.peek_image(uri).is_some() || assets.is_failed(uri)
}

impl Module<Client> for HotelView {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "NavigatorSettings" => {
                if let Ok(s) = NavigatorSettings::parse(r)
                    && s.room_to_enter <= 0
                {
                    self.activate(ctx);
                }
            }
            "CurrentTimingCode" => {
                let (Ok(timing), Some(boot), Some(view)) = (CurrentTimingCode::parse(r), ctx.state.boot.as_ref(), self.view.as_mut())
                else {
                    return;
                };
                view.on_timing_code(&boot.gamedata.variables, &timing.scheduling, &timing.code);
            }
            "SecondsUntil" => {
                let now = ctx.time();
                if let (Ok(reply), Some(view)) = (SecondsUntil::parse(r), self.view.as_mut()) {
                    view.on_seconds_until(&reply, now);
                }
            }
            "BonusRareInfo" => {
                if let (Ok(info), Some(view)) = (BonusRareInfo::parse(r), self.view.as_mut()) {
                    view.on_bonus_rare(&info);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(view) = self.view.as_mut().filter(|_| self.active && ctx.state.room.is_none()) else { return };
        let assets = &ctx.state.assets;
        view.update_movers(dt as f64 * 1000.0, |uri| assets.peek_image(uri).map(|t| (t.w as i32, t.h as i32)));
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } => self.active = false,
            Event::RoomLeft => self.activate(ctx),
            Event::Hover { x, y } if self.active => {
                self.pointer = (x as i32, y as i32);
                if let Some(window) = self.view.as_mut().and_then(|v| v.window.as_mut()) {
                    window.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } if self.active && ctx.state.room.is_none() => {
                let Some(view) = self.view.as_ref() else { return };
                let Some(window) = view.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x as i32, y as i32)) else { return };
                let Some(path) = window.hit(x as i32, y as i32) else { return };
                if let Some(action) = view.actions.find(&path).cloned() {
                    Self::perform(ctx, action);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.active || ctx.state.room.is_some() || self.view.is_none() {
            return;
        }
        self.draw_avatar(ctx);
        let now = ctx.time();
        let state = &mut *ctx.state;
        let (Some(boot), Some(view)) = (state.boot.clone(), self.view.as_mut()) else { return };
        let assets = &state.assets;
        view.fit_images(|uri| assets.peek_image(uri).map(|t| (t.w as i32, t.h as i32)));
        let screen = state.screen.size();
        let env = Env {
            ui: &boot.content.ui,
            variables: &boot.gamedata.variables,
            texts: &boot.gamedata.texts,
            products: &boot.content.products,
            text: &mut state.text,
            now,
        };
        view.prepare(env, screen, self.pointer);
        let requests = view.take_requests();
        let Some(window) = view.window.as_mut() else { return };
        let slots = [(AVATAR_IMAGE, self.avatar.as_slice())];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .without_placeholders()
            .window(window, &mut state.ui);
        let settled = !self.ready && view.settled(|uri| assets_settled(&state.assets, uri));
        Self::send(ctx, requests);
        if settled {
            self.ready = true;
            ctx.emit(Event::HotelViewReady);
        }
    }
}
