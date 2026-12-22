mod book;
mod browser;
mod bundle;
mod handler;
mod icons;
mod names;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CfhChatlog, CfhSanction, CloseIssueDefaultAction, CloseIssues, GetCfhChatlog, Issue, IssuePickFailed, ModToolPreferences,
    ModToolSanction, ModeratorUserInfo, PickIssues, ReleaseIssues, Resolution, SanctionSubject,
};
use proto::wire::{Reader, WireResult};

use self::book::{IssueBook, Order, Retry};
use self::browser::{Browser, BrowserClick, Glance};
use self::handler::{CALLER, Handler, HandlerClick, REPORTED, Side};
use self::icons::IconLoader;
use super::actions::alert;
use super::event::ModerationEvent;
use super::evidence::{self, Evidence, Outcome};
use super::look::Look;
use crate::windows::menu::{Menu, MenuClick};
use super::sanction::{TOPICS, chosen_topic, describe, list_topics};
use super::shelf::{Shelf, instantiate};
use super::user_panel::UserPanel;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::windows::WindowPainter;
use crate::windows::reading::Reading;
use crate::windows::panel::{self, Drag};

pub const NAME: &str = "game_moderation_issues";
const EVIDENCE_VIEW: &str = "evidence_frame";
const RESULTS: &str = "max.call_for_help.results";
const DEFAULT_RESULTS: usize = 200;
const REFRESH_SECONDS: f64 = 15.0;
const MOST_RETRIES: i32 = 10;
const USELESS_TOPIC: i32 = 27;
const AUTOMATIC_TOPIC: i32 = 28;
const AUTOMATIC_CATEGORY: i32 = 3;
const DEFAULT_TOPIC: i32 = 1;
const NO_TOPIC: i32 = -1;

#[derive(Default)]
pub struct Issues {
    book: IssueBook,
    browser: Option<Browser>,
    browsing: bool,
    drag: Drag,
    handlers: Shelf<Handler>,
    menu: Menu,
    reading: Reading,
    icons: IconLoader,
    refreshed_at: f64,
    raise: bool,
}

impl ModuleDef<Client> for Issues {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Calls for help: browser, bundles and handling")
        .deps(&["game_moderation"])
        .layer(150)
        .packets(&["IssueInfo", "IssueDeleted", "IssuePickFailed", "CfhChatlog", "CfhSanction", "ModeratorUserInfo"]);
}

fn own_id(state: &State) -> i32 {
    state.me.as_ref().map_or(0, |me| me.id)
}

fn now_ms(ctx: &Ctx) -> f64 {
    ctx.time() * 1000.0
}

fn limit(state: &State) -> usize {
    let configured = state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(RESULTS));
    configured.and_then(|limit| limit.trim().parse().ok()).unwrap_or(DEFAULT_RESULTS)
}

fn ask_sanction(ctx: &mut Ctx, issue_id: i32, topic_id: i32) {
    ctx.post(&ModToolSanction { subject: SanctionSubject::Issue(issue_id), topic_id });
}

impl Issues {
    fn refresh_browser(&mut self, ctx: &Ctx) {
        self.refreshed_at = ctx.time();
        if let Some(browser) = self.browser.as_mut().filter(|_| self.browsing) {
            let glance = Glance { book: &self.book, me: own_id(ctx.state), limit: limit(ctx.state), now_ms: now_ms(ctx) };
            browser.refresh(&glance);
        }
    }

    fn browse(&mut self, ctx: &mut Ctx) {
        if self.browser.is_none() {
            let Some(root) = instantiate(ctx, browser::VIEW) else { return };
            self.browser = Some(Browser::new(root, ctx.state.screen.size()));
            self.icons.start(ctx.state);
        }
        self.browsing = true;
        self.raise = true;
        self.refresh_browser(ctx);
    }

    fn receive(&mut self, ctx: &mut Ctx, issue: Issue) {
        let orders = self.book.update(issue, own_id(ctx.state), now_ms(ctx));
        self.obey(ctx, orders);
    }

    fn receive_arriving(&mut self, ctx: &mut Ctx) {
        for issue in std::mem::take(&mut ctx.state.moderation.arriving) {
            self.receive(ctx, issue);
        }
        self.refresh_browser(ctx);
    }

    fn obey(&mut self, ctx: &mut Ctx, orders: impl IntoIterator<Item = Order>) {
        for order in orders {
            match order {
                Order::Pick { issues, retry, reason } if !issues.is_empty() => {
                    let Retry { enabled, count } = retry;
                    ctx.post(&PickIssues { issues: &issues, retry_enabled: enabled, retry_count: count, reason: &reason });
                }
                Order::Pick { .. } => {}
                Order::Release(issues) => ctx.post(&ReleaseIssues(&issues)),
                Order::Handle(bundle) => self.handle_bundle(ctx, bundle),
                Order::Drop(bundle) => {
                    self.handlers.close(&bundle);
                }
                Order::Refresh(bundle) => {
                    if let (Some(handler), Some(bundle)) = (self.handlers.find_mut(&bundle), self.book.bundle(bundle)) {
                        handler.refresh(bundle, now_ms(ctx));
                    }
                }
            }
        }
    }

    fn handle_bundle(&mut self, ctx: &mut Ctx, bundle_id: i32) {
        let Some(root) = instantiate(ctx, handler::VIEW) else { return };
        let rows = instantiate(ctx, EVIDENCE_VIEW).and_then(|mut evidence| Evidence::take_templates(&mut evidence));
        let Some(bundle) = self.book.bundle(bundle_id) else { return };
        let mut handler = Handler::new(root, rows, bundle, ctx.time(), ctx.state.moderation.preferences);
        if let Some(first) = bundle.first().map(|case| &case.issue) {
            ask_sanction(ctx, first.id, NO_TOPIC);
            let topics = &ctx.state.moderation.topics;
            let position = |wanted: i32| topics.iter().position(|topic| *topic == wanted);
            let automatic = first.category_id == AUTOMATIC_CATEGORY && first.reported_category_id == AUTOMATIC_TOPIC;
            let chosen = match automatic {
                true => Some(position(DEFAULT_TOPIC).unwrap_or(0)),
                false => position(first.reported_category_id),
            };
            if first.reported_category_id == USELESS_TOPIC {
                handler.window.enable(TOPICS, false);
            } else {
                list_topics(&mut handler.window, ctx.state, chosen);
            }
            if let Some(host) = handler.window.node_mut(CALLER) {
                handler.caller = Some(UserPanel::load(ctx, host, first.reporter_id, Some(first.id)));
            }
            if automatic {
                let topic = chosen_topic(&handler.window, &ctx.state.moderation.topics).unwrap_or(NO_TOPIC);
                ask_sanction(ctx, first.id, topic);
                ask_sanction(ctx, first.id, DEFAULT_TOPIC);
            }
            match handler.window.node_mut(REPORTED) {
                Some(host) if bundle.reported_id > 0 => {
                    handler.reported = Some(UserPanel::load(ctx, host, bundle.reported_id, Some(first.id)));
                }
                _ => handler.hide_reported(),
            }
            ctx.post(&GetCfhChatlog(first.id));
            handler.refresh(bundle, now_ms(ctx));
        }
        Handler::open(&mut self.handlers, handler, ctx.state.screen.size());
        self.book.handled(bundle_id);
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "IssueInfo" => {
                let issue = Issue::parse(r)?;
                if !self.book.knows(issue.id) && !self.browsing {
                    ctx.emit(Event::Sound(SoundRequest::Play(Cue::CallForHelp)));
                }
                self.receive(ctx, issue);
                self.refresh_browser(ctx);
            }
            "IssueDeleted" => {
                self.book.forget(r.int()?);
                self.refresh_browser(ctx);
            }
            "IssuePickFailed" => self.pick_failed(ctx, &IssuePickFailed::parse(r)?),
            "CfhChatlog" => {
                let log = CfhChatlog::parse(r)?;
                self.handlers.iter_mut().for_each(|handler| handler.receive_chat(&log));
            }
            "CfhSanction" => {
                let sanction = CfhSanction::parse(r)?;
                if sanction.issue_id > 0 {
                    let text = describe(&sanction);
                    for bundle in self.book.holding(sanction.issue_id) {
                        if let Some(handler) = self.handlers.find_mut(&bundle.id) {
                            handler.show_sanction(sanction.account_id, &text);
                        }
                    }
                }
            }
            _ => {
                let info = ModeratorUserInfo::parse(r)?;
                self.handlers.iter_mut().for_each(|handler| handler.receive_user(&info));
            }
        }
        Ok(())
    }

    fn pick_failed(&mut self, ctx: &mut Ctx, failed: &IssuePickFailed) {
        let me = own_id(ctx.state);
        let orders = self.book.pick_failed(&failed.issues);
        self.obey(ctx, orders);
        let taken = failed.issues.iter().any(|pick| pick.is_taken_by_other(me));
        if taken && failed.retry_enabled && failed.retry_count < MOST_RETRIES {
            self.pick_next(ctx, "pick failed retry", Retry { enabled: true, count: failed.retry_count });
        } else {
            alert(ctx, "Error", "Issue picking failed");
        }
    }

    fn pick_next(&mut self, ctx: &mut Ctx, reason: &str, retry: Retry) {
        let order = self.book.pick_next(reason, retry);
        self.obey(ctx, order);
    }

    fn click_browser(&mut self, ctx: &mut Ctx, click: BrowserClick) {
        let order = match click {
            BrowserClick::Close => {
                self.browsing = false;
                None
            }
            BrowserClick::Tab(tab) => {
                if let Some(browser) = self.browser.as_mut() {
                    browser.select(tab);
                }
                self.refresh_browser(ctx);
                None
            }
            BrowserClick::PickNext => self.book.pick_next("issue browser pick next", Retry::default()),
            BrowserClick::ReleaseAll => self.book.release_all(own_id(ctx.state)),
            BrowserClick::Pick(bundle) => self.book.pick(bundle, "pick button", Retry::default()),
            BrowserClick::Handle(bundle) => Some(Order::Handle(bundle)),
            BrowserClick::Release(bundle) => self.book.release(bundle),
        };
        self.obey(ctx, order);
    }

    fn finish(&mut self, ctx: &mut Ctx, index: usize) {
        let next = self.handlers.get(index).is_some_and(Handler::takes_next);
        self.handlers.remove(index);
        if next {
            self.pick_next(ctx, "issue handler pick next", Retry::default());
        }
    }

    fn close_as(&mut self, ctx: &mut Ctx, index: usize, resolution: Resolution) {
        let Some(bundle) = self.handlers.get(index).and_then(|handler| self.book.bundle(handler.bundle_id)) else { return };
        ctx.post(&CloseIssues { issues: &bundle.ids(), resolution });
        self.finish(ctx, index);
    }

    fn close_with_sanction(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(handler) = self.handlers.get(index) else { return };
        let topic_id = chosen_topic(&handler.window, &ctx.state.moderation.topics).unwrap_or(NO_TOPIC);
        let Some(bundle) = self.book.bundle(handler.bundle_id) else { return };
        let Some(first) = bundle.first().map(|case| &case.issue) else { return };
        if topic_id <= 0 && first.reported_category_id == AUTOMATIC_TOPIC {
            return alert(ctx, "Topic missing", "You need to select the topic first.");
        }
        let mut others = bundle.ids();
        others.retain(|issue| *issue != first.id);
        ctx.post(&CloseIssueDefaultAction { issue_id: first.id, others: &others, topic_id });
        self.finish(ctx, index);
    }

    fn select_issue(&mut self, ctx: &mut Ctx, index: usize, issue_id: i32) {
        let Some(handler) = self.handlers.get_mut(index) else { return };
        let Some(reporter) = handler.select_issue(issue_id) else { return };
        if let Some(host) = handler.window.node_mut(CALLER) {
            handler.caller = Some(UserPanel::load(ctx, host, reporter, Some(issue_id)));
        }
        ctx.post(&GetCfhChatlog(issue_id));
    }

    fn click_handler(&mut self, ctx: &mut Ctx, index: usize, click: HandlerClick) {
        let Some(handler) = self.handlers.get_mut(index) else { return };
        match click {
            HandlerClick::Close => self.handlers.remove(index),
            HandlerClick::Useless => self.close_as(ctx, index, Resolution::Useless),
            HandlerClick::Resolved => self.close_as(ctx, index, Resolution::Resolved),
            HandlerClick::Sanction => self.close_with_sanction(ctx, index),
            HandlerClick::Release => {
                let order = self.book.release(handler.bundle_id);
                self.obey(ctx, order);
                self.finish(ctx, index);
            }
            HandlerClick::Topics => self.menu.open(ctx, &handler.window, TOPICS),
            HandlerClick::Next => handler.toggle_next(),
            HandlerClick::Issue(issue_id) => self.select_issue(ctx, index, issue_id),
            HandlerClick::User(side, action) => {
                let user = match side {
                    Side::Caller => &handler.caller,
                    Side::Reported => &handler.reported,
                };
                if let Some(user) = user {
                    user.act(ctx, action, handler.anchor());
                }
            }
            HandlerClick::Evidence(chosen) => {
                let outcome = evidence::perform(ctx, chosen, Some(handler.issue_id), handler.chat_bounds(), None);
                if outcome == Outcome::Closed {
                    handler.close_chat();
                }
            }
        }
    }

    fn choose_topic(&mut self, ctx: &mut Ctx, owner: ui::window::WindowId, index: usize) {
        let Some(handler) = self.handlers.iter_mut().find(|handler| handler.window.id() == owner) else { return };
        if let Some(menu) = handler.window.node_mut(TOPICS) {
            ui::dropmenu::select(menu, index);
        }
        let topic = chosen_topic(&handler.window, &ctx.state.moderation.topics).unwrap_or(NO_TOPIC);
        if let Some(first) = self.book.bundle(handler.bundle_id).and_then(|bundle| bundle.first()) {
            ask_sanction(ctx, first.issue.id, topic);
        }
    }

    fn browser_input(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(browser) = self.browser.as_mut().filter(|_| self.browsing) else { return };
        let window = &mut browser.window;
        match *event {
            Event::Press { x, y } => {
                self.drag.press(window, &ctx.state.ui, x as i32, y as i32);
            }
            Event::Hover { x, y } => self.drag.hover(window, x as i32, y as i32),
            Event::Release { .. } => self.drag.release(),
            Event::Wheel { steps, x, y } if window.accepts(&ctx.state.ui, x as i32, y as i32) => {
                panel::wheel(window, steps, x as i32, y as i32);
            }
            Event::Click { x, y } => {
                let path = panel::clicked(window, &ctx.state.ui, x as i32, y as i32);
                if let Some(click) = path.and_then(|path| browser::classify(&path)) {
                    self.click_browser(ctx, click);
                }
            }
            _ => {}
        }
    }

    fn input(&mut self, ctx: &mut Ctx, event: &Event) {
        self.menu.track(event);
        let handlers = &mut self.handlers;
        let owner = |id, menu: &str| handlers.iter_mut().find(|handler| handler.window.id() == id)?.window.rect_of(menu);
        match self.menu.click(event, owner) {
            MenuClick::Chosen(choice) => return self.choose_topic(ctx, choice.owner, choice.index),
            MenuClick::Dismissed => return,
            MenuClick::Elsewhere => {}
        }
        if let &Event::Press { x, y } = event {
            let at = (x as i32, y as i32);
            if let Some(handler) = self.handlers.iter_mut().find(|handler| handler.window.accepts(&ctx.state.ui, at.0, at.1)) {
                self.reading.press(ctx.module, &handler.window, at, &mut ctx.state.focus);
            }
        }
        if let Some(click) = self.handlers.handle(&ctx.state.ui, event) {
            let Some(boot) = ctx.state.boot.clone() else { return };
            let chosen = self.handlers.get(click.index).and_then(|handler| handler.click(&click.path, &boot.gamedata.variables));
            if let Some(chosen) = chosen {
                self.click_handler(ctx, click.index, chosen);
            }
            return;
        }
        self.browser_input(ctx, event);
    }

    fn draw_browser(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(browser) = self.browser.as_mut().filter(|_| self.browsing) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let glance = Glance { book: &self.book, me: own_id(ctx.state), limit: 0, now_ms: self.refreshed_at * 1000.0 };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        browser.prepare(&glance, &mut Look { ui, texts: &boot.gamedata.texts, cache: &mut state.text });
        if std::mem::take(&mut self.raise) {
            state.ui.activate(browser.window.id());
        }
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut browser.window, &mut state.ui);
    }
}

impl Module<Client> for Issues {
    fn load(&mut self, ctx: &mut Ctx) {
        self.receive_arriving(ctx);
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(error) = self.handle(ctx, name, r) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Moderation(ModerationEvent::Ready) => self.receive_arriving(ctx),
            Event::Moderation(ModerationEvent::ShowIssues) => self.browse(ctx),
            _ => self.input(ctx, event),
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time();
        for handler in self.handlers.iter_mut() {
            if let Some(placed) = handler.moved(now) {
                ctx.state.moderation.preferences = placed;
                ctx.post(&ModToolPreferences { x: placed.x, y: placed.y, width: placed.width, height: placed.height });
            }
        }
        if !self.browsing {
            return;
        }
        if let (Some(icons), Some(browser)) = (self.icons.poll(), self.browser.as_mut()) {
            browser.set_icons(icons);
        }
        if now - self.refreshed_at >= REFRESH_SECONDS {
            self.refresh_browser(ctx);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_browser(ctx, frame);
        for handler in self.handlers.iter_mut() {
            self.reading.sync(ctx.module, &mut handler.window, ctx.state.focus.as_ref());
        }
        self.handlers.draw(ctx, frame);
        self.menu.draw(ctx, frame);
    }
}
