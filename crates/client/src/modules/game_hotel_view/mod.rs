mod compose;
mod config;
mod count;
mod elements;
mod generic;
mod grid;
mod kit;
mod live;
mod movers;
mod parts;
mod portraits;
mod promos;
mod quest;
mod view;
mod views;
mod widget;

use assets::gamedata::Variables;
use avatar::compose::Composer;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ActivateQuest, CancelQuest, CommunityGoalVote, CurrentTimingCode, ForwardToRandomPromotedRoom, ForwardToSubmittableRoom,
    GetBonusRareInfo, GetCatalogPageWithEarliestExpiry, GetCommunityGoalHallOfFame, GetCommunityGoalProgress,
    GetConcurrentUsersGoalProgress, GetConcurrentUsersReward, GetCurrentTimingCode, GetExtendedProfile, GetIsUserPartOfCompetition,
    GetLimitedOfferAppearingNext, GetPromoArticles, GetSecondsUntil, NavigatorSettings, RequestBadge, RoomNetworkOpenConnection,
};
use proto::wire::Reader;
use render::Quad;

use self::config::{Identity, LandingConfig};
use self::kit::{Action, Env};
use self::live::{PACKETS, Reply, Request};
use self::view::LandingView;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::browser;
use crate::modules::game_snowwar::SnowWarEvent;
use crate::host::{Client, Ctx, Event, Frame, State, ToolbarIcon};
use crate::session::notification::HelpRequest;
use crate::session::{talents, wallet};
use crate::windows::{WindowPainter, autosize};

const NAVIGATOR_SETTINGS: &str = "NavigatorSettings";
const TIMING_CODE: &str = "CurrentTimingCode";
const NETWORK_ROOM: i32 = 1;
const PROMO_SOURCE: &str = "landingpagepromo";
const REBUILD_PAUSE: f64 = 5.0;

#[derive(Default)]
pub struct HotelView {
    view: Option<LandingView>,
    active: bool,
    ready: bool,
    composer: Composer,
    pointer: (i32, i32),
    is_outdated: bool,
    rebuilt: Option<f64>,
}

const fn packets() -> [&'static str; PACKETS.len() + 2] {
    let mut names = [NAVIGATOR_SETTINGS; PACKETS.len() + 2];
    names[1] = TIMING_CODE;
    let mut index = 0;
    while index < PACKETS.len() {
        names[index + 2] = PACKETS[index];
        index += 1;
    }
    names
}

impl ModuleDef<Client> for HotelView {
    const MANIFEST: Manifest = Manifest::new("game_hotel_view")
        .views(views::VIEWS)
        .describe("Hotel view shown outside rooms")
        .autoload(36)
        .packets(&packets())
        .layer(1);
}

fn landing_config(state: &State, variables: &Variables) -> LandingConfig {
    let identity = if state.hotel.is_new_identity(variables) { Identity::New } else { Identity::Old };
    LandingConfig::load(variables, identity)
}

fn landing_view(ctx: &mut Ctx) -> Option<LandingView> {
    let boot = ctx.state.boot.clone()?;
    let variables = &boot.gamedata.variables;
    let config = landing_config(ctx.state, variables);
    let ui = &boot.content.ui;
    let layout = config.layout.and_then(|layout| {
        let mut window = ctx.state.views.window(layout, ui, &boot.gamedata.texts, &mut ctx.state.text, &[])?;
        autosize(&mut window, ui, &mut ctx.state.text);
        Some(window.root.into_node())
    });
    Some(LandingView::new(layout.unwrap_or_else(|| ui.hotel_view.root.clone()), config, variables))
}

impl HotelView {
    fn follow_variables(&mut self, ctx: &mut Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let variables = &boot.gamedata.variables;
        self.is_outdated = !view.is_laid_out_as(&landing_config(ctx.state, variables), variables);
        if !self.is_outdated {
            view.renew_pictures(variables);
        }
    }

    fn rebuild(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        if !self.is_outdated || self.rebuilt.is_some_and(|before| now - before < REBUILD_PAUSE) {
            return;
        }
        (self.is_outdated, self.rebuilt, self.view) = (false, Some(now), None);
        if self.active && ctx.state.room.is_none() {
            self.activate(ctx);
        }
    }

    fn activate(&mut self, ctx: &mut Ctx) {
        if !ctx.state.net.login_actions.is_empty() {
            return;
        }
        if self.view.is_none() {
            self.view = landing_view(ctx);
        }
        let Some(view) = self.view.as_mut() else { return };
        self.active = true;
        view.activate(ctx.time(), ctx.state.screen.size());
        if let Some(at) = view.navigator_position() {
            ctx.emit(Event::OpenNavigator { at: Some(at) });
        }
        self.flush(ctx);
    }

    fn flush(&mut self, ctx: &mut Ctx) {
        for request in self.view.as_mut().map(LandingView::take_requests).unwrap_or_default() {
            Self::send(ctx, request);
        }
    }

    fn send(ctx: &mut Ctx, request: Request) {
        match request {
            Request::TimingCode(scheduling) => ctx.post(&GetCurrentTimingCode(scheduling)),
            Request::SecondsUntil(time) => ctx.post(&GetSecondsUntil(time)),
            Request::BonusRare => ctx.post(&GetBonusRareInfo),
            Request::Goal => ctx.post(&GetCommunityGoalProgress),
            Request::HallOfFame(code) => ctx.post(&GetCommunityGoalHallOfFame(code)),
            Request::Vote(option) => ctx.post(&CommunityGoalVote(option)),
            Request::DailyQuest(wanted) => ctx.post(&wanted),
            Request::ActivateQuest(id) => ctx.post(&ActivateQuest(id)),
            Request::CancelQuest => ctx.post(&CancelQuest),
            Request::ExpiringPage => ctx.post(&GetCatalogPageWithEarliestExpiry),
            Request::NextLimited => ctx.post(&GetLimitedOfferAppearingNext),
            Request::Articles => ctx.post(&GetPromoArticles),
            Request::AllowRoomCompetition => ctx.emit(Event::RoomCompetitionAllowed),
            Request::Competition(goal) => ctx.post(&GetIsUserPartOfCompetition(goal)),
            Request::SubmittableRoom => ctx.post(&ForwardToSubmittableRoom),
            Request::CompetitionRoom(room) => ctx.post(&room),
            Request::ConcurrentUsers => ctx.post(&GetConcurrentUsersGoalProgress),
            Request::ConcurrentUsersReward => ctx.post(&GetConcurrentUsersReward),
            Request::Profile(user_id) => ctx.post(&GetExtendedProfile { user_id, open: true }),
            Request::Room(id) => ctx.send("GetGuestRoom", |w| {
                w.int(id).int(0).int(1);
            }),
            Request::Perform(action) => Self::perform(ctx, action),
        }
    }

    fn perform(ctx: &mut Ctx, action: Action) {
        match action {
            Action::Catalog(page) => ctx.emit(Event::OpenCatalogPage(page)),
            Action::CatalogOffer { page_id, offer_id } => ctx.emit(Event::OpenCatalogPageById { page_id, offer_id }),
            Action::ClientLink(link) => ctx.emit(Event::ClientLink(link)),
            Action::WebLink(url) => browser::open_page(ctx, &url),
            Action::WebPage(url) => browser::open(&url),
            Action::Credits => {
                if let Some(boot) = ctx.state.boot.as_ref() {
                    wallet::open_shop(&boot.gamedata.variables);
                }
            }
            Action::PromotedRoom(category) => ctx.post(&ForwardToRandomPromotedRoom(category)),
            Action::RequestBadge(code) => ctx.post(&RequestBadge(code)),
            Action::HomeRoom => ctx.emit(Event::Toolbar(ToolbarIcon::Home)),
            Action::RoomNetwork(network_id) => {
                ctx.emit(Event::RoomSessionStarted { room_id: NETWORK_ROOM });
                ctx.post(&RoomNetworkOpenConnection { network_id, room_id: 0 });
            }
            Action::Talents => talents::open_track(ctx, talents::current_track(ctx.state), PROMO_SOURCE),
            Action::WayBooklet => ctx.emit(Event::Help(HelpRequest::Way)),
            Action::SafetyBooklet => ctx.emit(Event::Help(HelpRequest::SafetyBooklet)),
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_mut() else { return };
        let Some(path) = view.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)).and_then(|w| w.hit(x, y)) else { return };
        match view.actions.find(&path).cloned() {
            Some(action) => Self::perform(ctx, action),
            None => {
                view.click(&path, ctx.time());
                self.flush(ctx);
            }
        }
    }

    fn portray(&mut self, ctx: &mut Ctx) {
        let (Some(view), Some(me)) = (self.view.as_mut(), ctx.state.me.as_mut()) else { return };
        let figure = std::mem::take(&mut me.figure);
        for seat in view.seats() {
            seat.show(&mut self.composer, ctx.state, &figure);
        }
        if let Some(me) = ctx.state.me.as_mut() {
            me.figure = figure;
        }
    }
}

fn is_settled(ui: &UiContent, assets: &AssetStore, uri: &str) -> bool {
    let asset = ui.sprite(uri).map_or(uri, |sprite| &*sprite.sheet);
    assets.peek_image(asset).is_some() || assets.is_failed(asset)
}

impl Module<Client> for HotelView {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now = ctx.time();
        match name {
            NAVIGATOR_SETTINGS => {
                if NavigatorSettings::parse(r).is_ok_and(|settings| settings.room_to_enter <= 0) {
                    self.activate(ctx);
                }
            }
            TIMING_CODE => {
                let (Ok(timing), Some(boot), Some(view)) = (CurrentTimingCode::parse(r), ctx.state.boot.as_ref(), self.view.as_mut())
                else {
                    return;
                };
                view.on_timing_code(&boot.gamedata.variables, timing.scheduling, timing.code, now);
                self.flush(ctx);
            }
            _ => {
                let Some(view) = self.view.as_mut() else { return };
                if let Some(reply) = Reply::parse(name, r) {
                    view.receive(&reply, now);
                    self.flush(ctx);
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.rebuild(ctx);
        let Some(view) = self.view.as_mut().filter(|_| self.active && ctx.state.room.is_none()) else { return };
        let assets = &ctx.state.assets;
        view.update_movers(dt as f64 * 1000.0, |uri| assets.peek_image(uri).map(|t| (t.w as i32, t.h as i32)));
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::VariablesChanged => self.follow_variables(ctx),
            Event::RoomEntered { .. } | Event::SnowWar(SnowWarEvent::ArenaEntered) => self.active = false,
            Event::RoomLeft if ctx.state.snow_war.is_in_arena() => self.active = false,
            Event::SnowWar(SnowWarEvent::ArenaLeft) if ctx.state.snow_war.is_game_starting() => {}
            Event::RoomLeft | Event::OnboardingFinished | Event::SnowWar(SnowWarEvent::ArenaLeft) => self.activate(ctx),
            Event::Hover { x, y } if self.active => {
                self.pointer = (x as i32, y as i32);
                if let Some(view) = self.view.as_mut() {
                    view.hover(x as i32, y as i32);
                }
            }
            Event::Click { x, y } if self.active && ctx.state.room.is_none() => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.active || ctx.state.room.is_some() || self.view.is_none() {
            return;
        }
        self.portray(ctx);
        let now = ctx.time();
        let state = &mut *ctx.state;
        let (Some(boot), Some(view)) = (state.boot.clone(), self.view.as_mut()) else { return };
        let env = Env {
            ui: &boot.content.ui,
            variables: &boot.gamedata.variables,
            texts: &boot.gamedata.texts,
            products: &boot.content.products,
            assets: &state.assets,
            views: &mut state.views,
            text: &mut state.text,
            now,
        };
        view.prepare(env, state.screen.size(), self.pointer);
        let Some(mut window) = view.window.take() else { return };
        let slots: Vec<(&str, &[Quad])> = view.seats().filter_map(|seat| seat.bitmap()).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .without_placeholders()
            .window(&mut window, &mut state.ui);
        view.window = Some(window);
        let settled = !self.ready && view.settled(|uri| is_settled(&boot.content.ui, &state.assets, uri));
        self.flush(ctx);
        if settled {
            self.ready = true;
            ctx.emit(Event::HotelViewReady);
        }
    }
}
