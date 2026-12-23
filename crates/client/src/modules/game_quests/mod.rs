mod completed;
pub mod daily_tasks;
mod details;
mod entry;
mod first_campaign;
mod list;
mod locale;
mod nodes;
mod progress;
pub mod reward_track;
pub mod room_competition;
mod rooms;
pub mod seasonal_calendar;
mod tracker;
mod tracker_title;
mod views;

use std::sync::Arc;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{QuestData, StartCampaign, parse_quest_cancelled, parse_quest_completed, parse_quests};
use proto::wire::Reader;
use render::Quad;

use self::completed::{CATALOG_LINK, MORE, NEXT, QuestCompleted, TWINKLE_CANVAS, TWINKLE_IMAGE_COUNT, twinkle_image};
use self::details::{DetailsClick, Link, Origin, QuestDetails};
use self::first_campaign::{Desk, FirstCampaign};
use self::list::{ListClick, Quest, QuestsList};
use self::locale::Locale;
use self::tracker::{MORE_INFO_REGION, QuestTracker, TrackerRequest};
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Alert, AlertKind, Boot, Client, Ctx, Event, Frame, ProgressionItem, ToolbarIcon};
use crate::session::notification::HelpRequest;
use crate::session::welcome::{Anchor, Side, WelcomePrompt};
use crate::windows::panel::{self, Drag};
use crate::windows::{self, WindowPainter};

const HOTEL_VIEW: &str = "hotel_view";
const CLUB_PAGE: &str = "hc_membership";
const SHOW_DETAILS_FOR_NEXT_QUEST: &str = "questing.showDetailsForNextQuest";
const REMINDER: WelcomePrompt =
    WelcomePrompt { anchor: Anchor::Icon(ToolbarIcon::Progression), text: "quests.rejectnotification", side: Side::Left, target: None };
const EXPIRED_TITLE: &str = "${quests.expired.title}";
const EXPIRED_BODY: &str = "${quests.expired.body}";
const MSECS: f64 = 1000.0;

const QUESTS_LINK: &str = "questengine/quests";
const ROOMS_LINK: &str = "questengine/gotorooms";
const CALENDAR_ENABLED: &str = "seasonalQuestCalendar.enabled";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestsEvent {
    ToggleCalendar,
    CloseCalendar,
    ShowDetails(Box<QuestData>),
}

fn opens(link: &str, pattern: &str) -> bool {
    link.split('/').take(2).eq(pattern.split('/'))
}

#[derive(Default)]
pub struct Quests {
    list: QuestsList,
    details: QuestDetails,
    completed: QuestCompleted,
    trackers: Vec<(String, QuestTracker)>,
    tracker_count: u32,
    in_room: bool,
    first: FirstCampaign,
    drags: [Drag; 3],
    twinkles: Vec<Quad>,
}

impl ModuleDef<Client> for Quests {
    const MANIFEST: Manifest = Manifest::new("game_quests").views(views::VIEWS)
        .describe("Quest list, details, in-room tracker and completion dialog")
        .autoload(41)
        .layer(110)
        .packets(&["Quests", "Quest", "QuestCompleted", "QuestCancelled"]);
}

fn boot(ctx: &Ctx) -> Option<Boot> {
    ctx.state.boot.clone()
}

impl Quests {
    fn tracker_mut(&mut self, chain: &str, create: bool) -> Option<&mut QuestTracker> {
        if create && !self.trackers.iter().any(|(c, _)| c == chain) {
            let tracker = QuestTracker::new(self.tracker_count);
            self.tracker_count += 1;
            self.trackers.push((chain.to_string(), tracker));
        }
        self.trackers.iter_mut().find(|(c, _)| c == chain).map(|(_, t)| t)
    }

    fn request_quests(&mut self, ctx: &mut Ctx) {
        ctx.send("GetQuests", |_| {});
    }

    fn show_quests(&mut self, ctx: &mut Ctx) {
        if boot(ctx).is_some_and(|boot| boot.gamedata.variables.boolean(CALENDAR_ENABLED)) {
            ctx.emit(Event::Quests(QuestsEvent::ToggleCalendar));
            self.list.close();
            return;
        }
        if self.list.on_toolbar_click() {
            self.request_quests(ctx);
        }
    }

    fn reword(&mut self, ctx: &Ctx) {
        let Some(boot) = boot(ctx) else { return };
        let locale = Locale::new(&boot.gamedata);
        for (_, tracker) in &mut self.trackers {
            tracker.refresh_details(&locale, self.in_room);
        }
    }

    fn on_room_enter(&mut self, ctx: &Ctx) {
        self.in_room = true;
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        if ctx.state.hotel.is_new_identity(&boot.gamedata.variables) {
            self.first.newcomer_entered(&boot.gamedata.variables);
        }
    }

    fn start_first_campaign(&mut self, ctx: &mut Ctx, boot: &Boot, seconds: f64) {
        let desk = if ctx.state.ui.close_target().is_some() { Desk::Covered } else { Desk::Clear };
        if let Some(campaign) = self.first.due(seconds, desk, &boot.gamedata.variables) {
            self.details.open_for_next_quest = Locale::new(&boot.gamedata).flag(SHOW_DETAILS_FOR_NEXT_QUEST);
            ctx.post(&StartCampaign { campaign });
        }
    }

    fn on_quest(&mut self, ctx: &mut Ctx, q: QuestData) {
        let Some(boot) = boot(ctx) else { return };
        let (layouts, locale) = (&boot.content.ui.quests, Locale::new(&boot.gamedata));
        let in_room = self.in_room;
        self.first.quest_received(&q.campaign_chain_code(), &boot.gamedata.variables);
        let Some(tracker) = self.tracker_mut(&q.campaign_chain_code(), true) else { return };
        tracker.on_quest(q.clone(), layouts, &locale, in_room);
        self.details.on_quest(&q, layouts, &locale);
        self.completed.close();
    }

    fn on_completed(&mut self, ctx: &mut Ctx, q: QuestData, show_dialog: bool) {
        let Some(boot) = boot(ctx) else { return };
        let (layouts, locale) = (&boot.content.ui.quests, Locale::new(&boot.gamedata));
        let in_room = self.in_room;
        if let Some(tracker) = self.tracker_mut(&q.campaign_chain_code(), true) {
            tracker.on_completed(q.clone(), show_dialog, &locale, in_room);
            if locale.is_seasonal(&q) {
                tracker.close_after_animations();
            }
        }
        self.details.on_completed(&q);
        self.completed.on_completed(q, show_dialog, layouts, &locale);
    }

    fn on_cancelled(&mut self, ctx: &mut Ctx, q: QuestData, expired: bool) {
        let Some(boot) = boot(ctx) else { return };
        let locale = Locale::new(&boot.gamedata);
        let chain = q.campaign_chain_code();
        if let Some(tracker) = self.tracker_mut(&chain, false) {
            tracker.on_cancelled(&locale);
        }
        self.details.on_cancelled(&chain);
        self.completed.close();
        if expired {
            ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: EXPIRED_TITLE.into(), summary: EXPIRED_BODY.into() }));
        }
    }

    fn on_room_exit(&mut self) {
        self.list.close();
        for (_, t) in &mut self.trackers {
            t.on_room_exit();
        }
        self.details.close();
        self.in_room = false;
    }

    fn show_details(&mut self, ctx: &Ctx, q: QuestData) {
        let Some(boot) = boot(ctx) else { return };
        self.details.show(q, &boot.content.ui.quests, &Locale::new(&boot.gamedata));
    }

    fn show_calendar_details(&mut self, ctx: &mut Ctx, q: &QuestData) {
        let Some(boot) = boot(ctx) else { return };
        self.details.open(q.clone(), Origin::Calendar, &boot.content.ui.quests, &Locale::new(&boot.gamedata));
        if let Some(window) = self.details.window.as_ref() {
            ctx.state.ui.activate(window.id());
        }
    }

    fn open_catalog(ctx: &mut Ctx, q: &QuestData) {
        ctx.emit(Event::OpenCatalogPage(q.catalog_page_name.clone()));
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let frame = &ctx.state.ui;
        let windows = [self.completed.window.as_ref(), self.details.window.as_ref(), self.list.window.as_ref()];
        for (drag, window) in self.drags.iter_mut().zip(windows) {
            if let Some(w) = window
                && drag.press(w, frame, x, y)
            {
                return;
            }
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        let windows = [self.completed.window.as_mut(), self.details.window.as_mut(), self.list.window.as_mut()];
        for (drag, window) in self.drags.iter().zip(windows) {
            if let Some(w) = window.filter(|w| w.visible) {
                drag.hover(w, x, y);
            }
        }
        for (_, t) in &mut self.trackers {
            if let Some(w) = t.window.as_mut().filter(|w| w.visible) {
                w.hover(x, y, false);
            }
        }
    }

    fn remind(&mut self, ctx: &mut Ctx) {
        let is_new = ctx.state.boot.as_ref().is_some_and(|boot| ctx.state.hotel.is_new_identity(&boot.gamedata.variables));
        if is_new && self.list.take_reminder() {
            ctx.emit(Event::Help(HelpRequest::Welcome(REMINDER)));
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(path) = self.completed.window.as_ref().and_then(|w| panel::clicked(w, &ctx.state.ui, x, y)) {
            self.click_completed(ctx, &path);
            return;
        }
        if let Some(path) = self.details.window.as_ref().and_then(|w| panel::clicked(w, &ctx.state.ui, x, y)) {
            self.click_details(ctx, &path);
            return;
        }
        if let Some(path) = self.list.window.as_ref().and_then(|w| panel::clicked(w, &ctx.state.ui, x, y)) {
            match self.list.click(&path) {
                Some(ListClick::Close) => {
                    self.list.close();
                    self.remind(ctx);
                }
                Some(ListClick::Accept(id)) => ctx.send("AcceptQuest", |w| {
                    w.int(id);
                }),
                Some(ListClick::Reject(id)) => ctx.send("RejectQuest", |w| {
                    w.int(id);
                }),
                Some(ListClick::GetClub) => ctx.emit(Event::OpenCatalogPage(CLUB_PAGE.into())),
                None => {}
            }
            return;
        }
        let quest = self.trackers.iter().find_map(|(_, t)| {
            let path = t.window.as_ref().and_then(|w| panel::clicked(w, &ctx.state.ui, x, y))?;
            panel::has(&path, MORE_INFO_REGION).then(|| t.quest().cloned()).flatten()
        });
        if let Some(q) = quest {
            self.show_details(ctx, q);
        }
    }

    fn click_completed(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(boot) = boot(ctx) else { return };
        let locale = Locale::new(&boot.gamedata);
        if panel::is_close(path) || panel::has(path, NEXT) {
            self.completed.close();
            self.details.open_for_next_quest = locale.flag(SHOW_DETAILS_FOR_NEXT_QUEST);
            ctx.send("OpenQuestTracker", |_| {});
        } else if panel::has(path, MORE) {
            self.completed.close();
            self.list.set_open_on_quests_event();
            self.request_quests(ctx);
        } else if panel::has(path, CATALOG_LINK)
            && let Some(q) = self.completed.quest.clone()
        {
            Self::open_catalog(ctx, &q);
        }
    }

    fn click_details(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(boot) = boot(ctx) else { return };
        let locale = Locale::new(&boot.gamedata);
        if let Some(link) = self.details.link_at(path, &locale) {
            match (link, self.details.quest.clone()) {
                (Link::Catalog, Some(q)) => Self::open_catalog(ctx, &q),
                (Link::Room, _) => rooms::visit_any(ctx),
                (Link::Navigator, Some(q)) => {
                    ctx.emit(Event::NavigatorSearchFilter { code: HOTEL_VIEW, filter: format!("tag:{}", locale.search_tag(&q)) });
                }
                (Link::Catalog | Link::Navigator, None) => {}
            }
            return;
        }
        match self.details.click(path) {
            Some(DetailsClick::Close) => self.details.close(),
            Some(DetailsClick::Accept(id)) => {
                let composer = if self.in_room { "AcceptQuest" } else { "ActivateQuest" };
                ctx.send(composer, |w| {
                    w.int(id);
                });
                self.details.close();
                ctx.emit(Event::Quests(QuestsEvent::CloseCalendar));
                let seasonal = self.details.quest.as_ref().is_some_and(|q| locale.is_seasonal(q));
                if seasonal && self.details.origin == Origin::Calendar {
                    rooms::visit_any(ctx);
                }
            }
            Some(DetailsClick::Reject(id)) => ctx.send("RejectQuest", |w| {
                w.int(id);
            }),
            None => {}
        }
    }

    fn draw_list(&mut self, ctx: &mut Ctx, boot: &Arc<crate::content::ClientContent>, gamedata: &assets::gamedata::Gamedata) {
        let ui = &boot.ui;
        if self.list.dirty {
            let has_club = ctx.state.me.as_ref().is_some_and(|m| m.has_club());
            let now = ctx.time();
            self.list.rebuild(&ui.quests, &Locale::new(gamedata), has_club, now);
            if let Some(w) = self.list.window.as_mut() {
                windows::autosize(w, ui, &mut ctx.state.text);
            }
            self.list.arrange();
        }
        if !self.list.centered
            && let Some(w) = self.list.window.as_mut()
        {
            let s = &ctx.state.screen;
            w.origin = nodes::center((w.root.rect.w, w.root.rect.h), (s.width, s.height));
            self.list.centered = true;
        }
    }

    fn draw_details(&mut self, ctx: &mut Ctx, ui: &crate::content::UiContent) {
        if !self.details.layout_pending {
            return;
        }
        let Some(w) = self.details.window.as_mut() else { return };
        windows::autosize(w, ui, &mut ctx.state.text);
        let height = self.details.hint().map_or(0, |hint| windows::text_height(ui, &mut ctx.state.text, hint));
        self.details.fit(height);
        if !self.details.centered
            && let Some(w) = self.details.window.as_mut()
        {
            let s = &ctx.state.screen;
            w.origin = nodes::center((w.root.rect.w, w.root.rect.h), (s.width, s.height));
            self.details.centered = true;
        }
    }

    fn draw_completed(&mut self, ctx: &mut Ctx, ui: &crate::content::UiContent, locale: &Locale) {
        if self.completed.layout_pending
            && let Some(w) = self.completed.window.as_mut()
        {
            windows::autosize(w, ui, &mut ctx.state.text);
            let height = w.root.find(completed::DESC).map_or(0, |n| windows::text_height(ui, &mut ctx.state.text, n));
            self.completed.fit_description(height);
            if let Some(w) = self.completed.window.as_mut() {
                w.arrange();
            }
        }
        if std::mem::take(&mut self.completed.center_pending)
            && let Some(w) = self.completed.window.as_mut()
        {
            let s = &ctx.state.screen;
            w.origin = nodes::center((w.root.rect.w, w.root.rect.h), (s.width, s.height));
        }
        self.twinkles.clear();
        for (frame, (x, y)) in self.completed.twinkle.sprites() {
            let url = twinkle_image(locale, frame.min(TWINKLE_IMAGE_COUNT));
            if let Some(tex) = ctx.state.assets.image(&url, || ui.url(&url)) {
                self.twinkles.push(Quad::sprite(tex, x as f32, y as f32, false));
            }
        }
    }

    fn draw_trackers(&mut self, ctx: &mut Ctx, ui: &crate::content::UiContent, frame: &mut Frame) {
        let state = &mut *ctx.state;
        for (_, t) in &mut self.trackers {
            let id = Extension::QuestTracker(t.id);
            let Some(w) = t.window.as_mut().filter(|w| w.visible) else {
                state.extensions.detach(id);
                continue;
            };
            t.title.fit(&mut w.root, state.text.epoch(), |header| windows::fitting_width(ui, &mut state.text, header));
            windows::autosize(w, ui, &mut state.text);
            t.place_progress_text();
            let Some(w) = t.window.as_mut() else { continue };
            w.arrange();
            state.extensions.attach(id, w.root.rect.h);
            let Some(top) = state.extensions.top(id) else { continue };
            w.origin = (Extensions::left(state.screen.width) + t.x, top);
            w.anchored = true;
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(w, &mut state.ui);
        }
    }
}

impl Module<Client> for Quests {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "Quests" => {
                let Ok(list) = parse_quests(r) else { return };
                let Some(boot) = boot(ctx) else { return };
                let now = ctx.time();
                let quests = list.quests.into_iter().map(|data| Quest { data, received: now }).collect();
                self.list.on_quests(quests, &Locale::new(&boot.gamedata));
            }
            "Quest" => {
                if let Ok(q) = QuestData::parse(r) {
                    self.on_quest(ctx, q);
                }
            }
            "QuestCompleted" => {
                if let Ok(done) = parse_quest_completed(r) {
                    self.on_completed(ctx, done.quest, done.show_dialog);
                }
            }
            "QuestCancelled" => {
                if let Ok(cancelled) = parse_quest_cancelled(r) {
                    self.on_cancelled(ctx, cancelled.quest, cancelled.expired);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ClientLink(ref link) if opens(link, QUESTS_LINK) => self.show_quests(ctx),
            Event::ClientLink(ref link) if opens(link, ROOMS_LINK) => rooms::visit_any(ctx),
            Event::Quests(QuestsEvent::ShowDetails(ref quest)) => self.show_calendar_details(ctx, quest),
            Event::Progression(ProgressionItem::Quests) if !self.list.is_visible() => self.show_quests(ctx),
            Event::RoomEntered { .. } => self.on_room_enter(ctx),
            Event::LanguageChanged => self.reword(ctx),
            Event::RoomLeft => self.on_room_exit(),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Hover { x, y } => self.hover(x as i32, y as i32),
            Event::Release { .. } => {
                for d in &mut self.drags {
                    d.release();
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Wheel { steps, x, y } => {
                if let Some(w) = self.list.window.as_mut().filter(|w| w.visible) {
                    panel::wheel(w, steps, x as i32, y as i32);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(boot) = boot(ctx) else { return };
        let locale = Locale::new(&boot.gamedata);
        let ms = dt as f64 * MSECS;
        if self.first.is_waiting() {
            self.start_first_campaign(ctx, &boot, dt.into());
        }
        self.completed.update(ms);
        let mut open_tracker = false;
        for (_, t) in &mut self.trackers {
            open_tracker |= t.update(ms, &locale) == Some(TrackerRequest::OpenQuestTracker);
        }
        if open_tracker {
            ctx.send("OpenQuestTracker", |_| {});
        }
        for id in self.list.tick(ms, ctx.time()) {
            ctx.send("RejectQuest", |w| {
                w.int(id);
            });
        }
        let state = &mut *ctx.state;
        self.trackers.retain(|(_, t)| {
            let keep = !t.can_be_disposed();
            if !keep {
                state.extensions.detach(Extension::QuestTracker(t.id));
            }
            keep
        });
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = boot(ctx) else { return };
        let content = boot.content.clone();
        let ui = &content.ui;
        let locale = Locale::new(&boot.gamedata);
        self.draw_trackers(ctx, ui, frame);
        self.draw_list(ctx, &content, &boot.gamedata);
        self.draw_details(ctx, ui);
        self.draw_completed(ctx, ui, &locale);
        let state = &mut *ctx.state;
        let twinkles = [(TWINKLE_CANVAS, self.twinkles.as_slice())];
        for window in [self.list.window.as_mut(), self.details.window.as_mut(), self.completed.window.as_mut()].into_iter().flatten() {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&twinkles)
                .window(window, &mut state.ui);
        }
    }
}
