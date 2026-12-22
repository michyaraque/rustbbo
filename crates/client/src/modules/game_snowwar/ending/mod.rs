mod background;
mod loading;
mod results;
mod rows;
mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use self::background::Background;
use self::loading::LoadingView;
use self::results::ResultsView;
use super::pictures::{set_picture, show, show_default_pictures};
use super::{ArenaChatKind, SnowWarEvent};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;
use crate::windows::autosize;
use crate::windows::panel::{clicked, has};

const VIEW: &str = "snowwar_ending";
const TALL_SCREEN: i32 = 685;
const TOP_ON_TALL_SCREEN: i32 = 115;
const TOP: i32 = 10;
const FRIEND_REQUEST_SENT: &str = "snowwar.friend_request.sent";
const LOG_FRIEND_REQUEST: [&str; 3] = ["GameFramework", "SnowStorm", "gameFramework.sendFriendRequest.rematchView"];

enum Content {
    Loading(LoadingView),
    Results(ResultsView),
}

struct View {
    window: Window,
    background: Background,
    content: Content,
    is_unsettled: bool,
}

#[derive(Default)]
pub struct Ending {
    view: Option<View>,
}

impl ModuleDef<Client> for Ending {
    const MANIFEST: Manifest = Manifest::new("game_snowwar_ending")
        .views(views::VIEWS)
        .describe("Loading screen, results and rematch lobby of the snowball fight game")
        .deps(&["game_snowwar"])
        .autoload(49)
        .layer(85);
}

fn arena_preview(root: &mut ui::layout::Node, field_type: i32) {
    super::pictures::picture(root, "arenaPreview", &format!("arena_{field_type}_preview"));
}

fn hide_scores(root: &mut ui::layout::Node) {
    for name in ["mostKillsContainer", "mostHitsContainer", "team1Score", "team2Score"] {
        show(root, name, false);
    }
}

impl View {
    fn open(state: &mut State, content: Content) -> Option<Self> {
        let mut root = state.instantiate(VIEW)?;
        show_default_pictures(&mut root);
        let background = Background::open(state)?;
        Some(Self { window: Window::new(root), background, content, is_unsettled: true })
    }

    fn refresh(&mut self, state: &mut State, now_ms: f64) {
        match &mut self.content {
            Content::Loading(view) => view.refresh(&mut self.window.root, state, now_ms),
            Content::Results(view) => view.refresh(&mut self.window, state, now_ms),
        }
        self.is_unsettled = true;
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        let (state, bus) = (&mut *ctx.state, &mut *ctx.bus);
        let session = &mut state.snow_war;
        let is_leaving = has(path, "leave_link_region");
        let Content::Results(view) = &mut self.content else {
            if is_leaving {
                session.leave_loading(bus);
            }
            return;
        };
        if is_leaving {
            session.leave_results(bus);
        } else if has(path, "button_rematch") {
            session.ask_for_rematch(bus);
        } else if has(path, "button_play_again") {
            session.play_again(bus);
            view.plays_again = true;
            self.refresh(ctx.state, ctx.bus.time * 1000.0);
        } else if has(path, "button_buy_games") || has(path, "statusContainer") {
            session.buy_more_games(bus);
        } else if let Some((id, name)) = view.rows.ask_friend(&mut self.window.root, path) {
            let sent = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(FRIEND_REQUEST_SENT));
            bus.emit(Event::AskForFriend { id, name });
            let [category, kind, action] = LOG_FRIEND_REQUEST;
            bus.outbox.send("EventLog", |w| {
                w.str(category).str(kind).str(action).str("").int(0);
            });
            session.show_chat(id, sent.unwrap_or_default(), ArenaChatKind::Notification, bus);
        }
    }

    fn hover(&mut self, state: &State, x: i32, y: i32) {
        self.window.hover(x, y, false);
        if let Content::Results(view) = &mut self.content {
            let path = self.window.hit(x, y).filter(|_| self.window.accepts(&state.ui, x, y)).unwrap_or_default();
            view.rows.hover_friend(&mut self.window.root, &path);
        }
    }

    fn draw(&mut self, state: &mut State, now_ms: f64, frame: &mut Frame) {
        let desktop = state.screen.size();
        let Some(boot) = state.boot.clone() else { return };
        self.background.draw(state, desktop, frame);
        let rows = match &mut self.content {
            Content::Loading(view) => {
                view.animate(&mut self.window.root, now_ms);
                &mut view.rows
            }
            Content::Results(view) => &mut view.rows,
        };
        rows.animate(&mut self.window.root, now_ms);
        rows.images.update(state);
        if std::mem::take(&mut self.is_unsettled) {
            autosize(&mut self.window, &boot.content.ui, &mut state.text);
        }
        let area = self.window.root.rect;
        let top = if desktop.1 > TALL_SCREEN { TOP_ON_TALL_SCREEN } else { TOP };
        self.window.origin = ((desktop.0 - area.w) / 2 - area.x, top - area.y);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&rows.images.bitmaps())
            .window(&mut self.window, &mut state.ui);
    }
}

impl Ending {
    fn open(&mut self, ctx: &mut Ctx, content: Content) {
        self.view = View::open(ctx.state, content);
        self.refresh(ctx);
    }

    fn refresh(&mut self, ctx: &mut Ctx) {
        if let Some(view) = self.view.as_mut() {
            view.refresh(ctx.state, ctx.bus.time * 1000.0);
        }
    }
}

impl Module<Client> for Ending {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::SnowWar(event) => match event {
                SnowWarEvent::LoadingOpened => self.open(ctx, Content::Loading(LoadingView::default())),
                SnowWarEvent::ResultsOpened => self.open(ctx, Content::Results(ResultsView::default())),
                SnowWarEvent::LoadingChanged | SnowWarEvent::ResultsChanged => self.refresh(ctx),
                SnowWarEvent::LoadingClosed if ctx.state.snow_war.results.is_none() => self.view = None,
                SnowWarEvent::ResultsClosed if ctx.state.snow_war.loading.is_none() => self.view = None,
                _ => {}
            },
            Event::Disconnected { .. } => self.view = None,
            Event::Hover { x, y } => {
                if let Some(view) = self.view.as_mut() {
                    view.hover(ctx.state, *x as i32, *y as i32);
                }
            }
            Event::Click { x, y } => {
                let Some(view) = self.view.as_mut() else { return };
                if let Some(path) = clicked(&view.window, &ctx.state.ui, *x as i32, *y as i32) {
                    view.click(ctx, &path);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(view) = self.view.as_mut() {
            view.draw(ctx.state, ctx.bus.time * 1000.0, frame);
        }
    }
}

fn set_first_picture(root: &mut ui::layout::Node, region: &str, asset: &str) {
    if let Some(image) = root.find_mut(region).and_then(|region| region.children.first_mut()) {
        set_picture(image, asset);
    }
}
