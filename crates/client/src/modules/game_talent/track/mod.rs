mod meter;
mod panes;
mod task;
mod texts;
mod views;

use ahash::AHashMap;
use avatar::compose::{Composer, Portrait, Scale};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ChangeEmail, EmailStatus, GetBadgePointLimits, GetEmailStatus, GetGroupDetails, GroupDetails, GuideAdvertisementRead, GuideTicket,
    TALENT_CITIZENSHIP, TalentState, TalentTrack, parse_badge_point_limits,
};
use proto::wire::Reader;
use render::Quad;
use ui::hscroll::{self, HPart, HRange};
use ui::skin::State as Look;

use self::meter::{Jump, Progress};
use self::panes::{PANORAMA, SCROLL_BAR, STRIP};
use self::task::{Click, EMAIL_FIELD, Errand, TaskDialog};
use self::texts::Texts;
use crate::host::{Client, Ctx, Event, Focus, Frame, State};
use crate::imaging::likeness::{Cut, Likeness};
use crate::session::notification::HelpRequest;
use crate::session::talents;
use crate::widgets::badge;
use crate::windows::dialog::Caret;
use crate::windows::modal;
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const NAME: &str = "game_talent_track";
const VIEW: &str = "talent_track";
const METER: &str = "progress_container";
const AVATAR: &str = "avatar_image";
const NEEDLE: &str = "progress_needle";
const SIDE_MARGIN: i32 = 100;
const PANE_MARGIN: i32 = 20;
const WHEEL_STEP: i32 = 25;
const SOUTH_EAST: u8 = 2;
const GUIDE_GROUP: &str = "guide.help.alpha.groupid";
const EMAIL_CHANGE: &str = "talent.progress.emailchange.enabled";
const GUIDES_ENABLED: &str = "guides.enabled";

struct Open {
    talent: TalentTrack,
    panel: Panel,
    progress: Progress,
    scroll: i32,
    lift: Option<i32>,
    laid_out: Option<((i32, i32), (i32, i32))>,
    body: Likeness,
    face: Likeness,
}

impl Open {
    fn width(&self) -> i32 {
        modal::dialog(&self.panel.window).map_or(0, |dialog| dialog.rect.w)
    }

    fn range(&self) -> HRange {
        let width = |name: &str| self.panel.window.root.find(name).map_or(0, |node| node.rect.w);
        HRange { visible: width(PANORAMA), extent: width(STRIP), scroll: self.scroll }
    }

    fn scroll_to(&mut self, scroll: i32) {
        let range = self.range();
        self.scroll = range.clamp(scroll);
        if let Some(strip) = self.panel.window.node_mut(STRIP) {
            strip.rect.x = -self.scroll;
        }
        if let Some(bar) = self.panel.window.node_mut(SCROLL_BAR) {
            hscroll::sync(bar, HRange { scroll: self.scroll, ..range });
        }
    }

    fn show_level(&mut self, level: usize) {
        let pane = self.panel.window.root.find(STRIP).and_then(|strip| strip.find(&panes::pane_name(level))).map(|pane| pane.rect.x);
        match pane {
            _ if level == 0 => self.scroll_to(0),
            Some(x) => self.scroll_to(x - PANE_MARGIN),
            None => {}
        }
    }

    fn lay_out(&mut self, state: &mut State) {
        let layout = (state.screen.size(), self.face.size());
        if self.laid_out == Some(layout) {
            return;
        }
        let first = self.laid_out.replace(layout).is_none();
        let width = (layout.0.0 - 2 * SIDE_MARGIN).max(0);
        if let Some(dialog) = modal::dialog_mut(&mut self.panel.window) {
            dialog.resize(width, dialog.rect.h);
        }
        panes::stretch(&mut self.panel.window.root, width);
        self.panel.resettle();
        self.panel.settle(state);
        meter::place(&mut self.panel.window.root, self.progress, width, layout.1);
        if first {
            let ongoing = self.talent.levels.iter().rposition(|level| level.state == TalentState::Ongoing).unwrap_or(0);
            self.show_level(ongoing);
        } else {
            self.scroll_to(self.scroll);
        }
    }

    fn portray(&mut self, composer: &mut Composer, state: &mut State) {
        let figure = state.me.as_mut().map(|me| std::mem::take(&mut me.figure)).unwrap_or_default();
        self.body.show(composer, state, &figure);
        self.face.show(composer, state, &figure);
        if let Some(me) = state.me.as_mut() {
            me.figure = figure;
        }
    }

    fn press(&mut self, x: i32, y: i32) {
        let window = &self.panel.window;
        let (Some(bar), Some(at)) = (window.root.find(SCROLL_BAR), window.rect_of(SCROLL_BAR)) else { return };
        if !at.contains(x, y) || bar.state == Look::Disabled {
            return;
        }
        match hscroll::part(bar, (at.x - bar.rect.x, at.y - bar.rect.y), (x, y)) {
            Some(HPart::Lift { grab }) => self.lift = Some(grab),
            Some(part) => {
                if let Some(scroll) = hscroll::press(bar, part, self.range()) {
                    self.scroll_to(scroll);
                }
            }
            None => {}
        }
    }

    fn drag(&mut self, x: i32) {
        let window = &self.panel.window;
        let (Some(grab), Some(bar), Some(at)) = (self.lift, window.root.find(SCROLL_BAR), window.rect_of(SCROLL_BAR)) else { return };
        let Some(track) = hscroll::track_origin(bar, (at.x - bar.rect.x, at.y - bar.rect.y)) else { return };
        if let Some(scroll) = hscroll::drag(bar, grab, x - track, self.range()) {
            self.scroll_to(scroll);
        }
    }

    fn jump(&mut self, x: i32) {
        let Some(at) = self.panel.window.rect_of(METER) else { return };
        match self.progress.jump(x - at.x, self.width()) {
            Jump::Start => self.scroll_to(0),
            Jump::End => self.scroll_to(self.range().max()),
            Jump::Level(level) => self.show_level(level),
        }
    }
}

#[derive(Default)]
pub struct Track {
    open: Option<Open>,
    dialog: Option<TaskDialog>,
    limits: AHashMap<String, i32>,
    guide_group: Option<i32>,
    composer: Composer,
}

impl ModuleDef<Client> for Track {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Talent track window with its tasks")
        .deps(&["game_talent"])
        .autoload(41)
        .packets(&["TalentTrack", "GroupDetails", "EmailStatusResult", "ChangeEmailResult", "BadgePointLimits"])
        .layer(212);
}

fn flag(state: &State, key: &str) -> bool {
    state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(key))
}

fn outside(panel: &Panel, ui: &ui::window::Frame, event: &Event) -> bool {
    let Event::Click { x, y } = *event else { return false };
    let (x, y) = (x as i32, y as i32);
    panel.window.accepts(ui, x, y) && modal::dialog(&panel.window).is_some_and(|dialog| !dialog.rect.contains(x, y))
}

fn track_event(ctx: &mut Ctx, [category, kind, action, text]: [&str; 4]) {
    ctx.send("EventLog", |w| {
        w.str(category).str(kind).str(action).str(text).int(0);
    });
}

impl Track {
    fn show(&mut self, ctx: &mut Ctx, mut talent: TalentTrack) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let citizenship = talents::citizenship_enabled(ctx.state);
        self.open = None;
        let Some(mut panel) = Panel::open(ctx, VIEW, Layer::Modal) else { return };
        if citizenship && talent.name != TALENT_CITIZENSHIP {
            talent.remove_first_level();
        }
        let root = &mut panel.window.root;
        badge::build(root);
        panes::write(root, &talent, citizenship, &Texts { texts: &boot.gamedata.texts, limits: &self.limits });
        let progress = Progress { total: talent.progress(), per_level: talent.progress_per_level(), levels: talent.levels.len() };
        meter::prepare(root, progress);
        let portrait = |head_only: bool| Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only };
        self.open = Some(Open {
            talent,
            panel,
            progress,
            scroll: 0,
            lift: None,
            laid_out: None,
            body: Likeness::new(portrait(false), Cut::Whole),
            face: Likeness::new(portrait(true), Cut::Cropped),
        });
    }

    fn show_task(&mut self, ctx: &mut Ctx, achievement_id: i32) {
        self.close_dialog(ctx.state);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let task = self.open.as_ref().and_then(|open| open.talent.task(achievement_id));
        let Some(task) = task.filter(|task| !task.badge.is_empty()) else { return };
        if task::is_tour(task) {
            self.dialog = Panel::open(ctx, task::TOUR_VIEW, Layer::Modal).map(TaskDialog::tour);
            return;
        }
        let Some(panel) = Panel::open(ctx, task::VIEW, Layer::Modal) else { return };
        let texts = Texts { texts: &boot.gamedata.texts, limits: &self.limits };
        let dialog = TaskDialog::task(panel, task, &texts, flag(ctx.state, EMAIL_CHANGE));
        if dialog.asks_for_email() {
            ctx.post(&GetEmailStatus);
        }
        self.dialog = Some(dialog);
    }

    fn close_dialog(&mut self, state: &mut State) {
        self.dialog = None;
        if state.focus.as_ref().is_some_and(|focus| focus.is(NAME, EMAIL_FIELD)) {
            state.focus = None;
        }
    }

    fn act(&mut self, ctx: &mut Ctx, errand: Errand) {
        let track = self.open.take().map(|open| open.talent.name).unwrap_or_default();
        let badge = self.dialog.as_ref().map(|dialog| dialog.badge.clone()).unwrap_or_default();
        track_event(ctx, ["Talent", &track, "talent.progress.click_activity", &badge]);
        match errand {
            Errand::Way => ctx.emit(Event::Help(HelpRequest::Way)),
            Errand::SafetyBooklet => ctx.emit(Event::Help(HelpRequest::SafetyBooklet)),
            Errand::Navigator => ctx.emit(Event::OpenNavigator { at: None }),
            Errand::AvatarEditor => ctx.emit(Event::OpenAvatarEditor),
            Errand::GuideGroup => {
                let variables = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.variables);
                let group = variables.and_then(|variables| variables.get(GUIDE_GROUP)).and_then(|id| id.trim().parse::<i32>().ok());
                if let Some(group_id) = group.filter(|id| *id > 0) {
                    self.guide_group = Some(group_id);
                    ctx.post(&GetGroupDetails { group_id, open: false });
                }
            }
        }
    }

    fn finish_tour(&mut self, ctx: &mut Ctx, action: &str) {
        self.open = None;
        self.close_dialog(ctx.state);
        ctx.post(&GuideAdvertisementRead);
        if action == "tour.new_user.accept" && flag(ctx.state, GUIDES_ENABLED) {
            ctx.emit(Event::Help(HelpRequest::Guide(GuideTicket::NewUserTour)));
        }
        track_event(ctx, ["Help", "", action, ""]);
    }

    fn click_dialog(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close => self.close_dialog(ctx.state),
            Click::Act(errand) => self.act(ctx, errand),
            Click::TakeTour => self.finish_tour(ctx, "tour.new_user.accept"),
            Click::DeclineTour => self.finish_tour(ctx, "tour.new_user.cancel"),
            Click::ChangeEmail => {
                if let Some(dialog) = self.dialog.as_ref() {
                    ctx.post(&ChangeEmail(dialog.email.clone()));
                }
            }
            Click::EditEmail => {
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.show_email_result(None, String::new());
                    ctx.state.focus = Some(Focus::new(NAME, EMAIL_FIELD, dialog.email.clone()));
                }
            }
        }
    }

    fn event_in_dialog(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(dialog) = self.dialog.as_mut() else { return };
        if dialog.closes_outside() && outside(&dialog.panel, &ctx.state.ui, event) {
            return self.close_dialog(ctx.state);
        }
        let click = dialog.panel.clicked(&ctx.state.ui, event).and_then(|path| dialog.click(&path));
        if let Some(click) = click {
            self.click_dialog(ctx, click);
        }
    }

    fn event_in_track(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.open.as_mut() else { return };
        if outside(&open.panel, &ctx.state.ui, event) {
            self.open = None;
            return;
        }
        match *event {
            Event::Press { x, y } if open.panel.window.accepts(&ctx.state.ui, x as i32, y as i32) => open.press(x as i32, y as i32),
            Event::Hover { x, .. } => open.drag(x as i32),
            Event::Release { .. } => open.lift = None,
            Event::Wheel { steps, x, y } if open.panel.window.accepts(&ctx.state.ui, x as i32, y as i32) => {
                open.scroll_to(open.scroll - steps * WHEEL_STEP);
                return;
            }
            _ => {}
        }
        let Some(path) = open.panel.clicked(&ctx.state.ui, event) else { return };
        if is_close(&path) {
            self.open = None;
        } else if has(&path, "citizenship_button") {
            talents::open_track(ctx, TALENT_CITIZENSHIP, "talentrack");
        } else if let Some(achievement_id) = panes::task_of(&path) {
            self.show_task(ctx, achievement_id);
        } else if has(&path, METER)
            && let Event::Click { x, .. } = *event
        {
            open.jump(x as i32);
        }
    }
}

impl Module<Client> for Track {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if !talents::enabled(ctx.state) {
            return;
        }
        match name {
            "TalentTrack" => {
                if let Ok(talent) = TalentTrack::parse(r) {
                    self.show(ctx, talent);
                }
            }
            "EmailStatusResult" => {
                if let (Ok(status), Some(dialog)) = (EmailStatus::parse(r), self.dialog.as_mut()) {
                    dialog.show_email_status(status);
                }
            }
            "ChangeEmailResult" => {
                if let (Ok(result), Some(dialog)) = (r.int(), self.dialog.as_mut()) {
                    let texts = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.texts);
                    let error = texts.and_then(|texts| texts.get(&format!("welcome.gift.email.error.{result}"))).unwrap_or_default();
                    dialog.show_email_result(Some(result), error);
                }
            }
            "BadgePointLimits" => {
                if let Ok(limits) = parse_badge_point_limits(r) {
                    self.limits.extend(limits.into_iter().map(|limit| (limit.code, limit.limit)));
                }
            }
            _ => {
                if self.guide_group.is_some()
                    && let Ok(group) = GroupDetails::parse(r)
                    && self.guide_group == Some(group.group_id)
                {
                    self.guide_group = None;
                    ctx.send("GetGuestRoom", |w| {
                        w.int(group.room_id).int(0).int(1);
                    });
                }
            }
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event
            && talents::enabled(ctx.state)
        {
            ctx.post(&GetBadgePointLimits);
        }
        if self.dialog.is_some() {
            self.event_in_dialog(ctx, event);
        } else {
            self.event_in_track(ctx, event);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(open) = self.open.as_mut() {
            open.portray(&mut self.composer, ctx.state);
            open.lay_out(ctx.state);
            let slots: [(&str, &[Quad]); 2] = [(AVATAR, open.body.quads()), (NEEDLE, open.face.quads())];
            open.panel.draw(ctx, frame, &slots);
        }
        let Some(dialog) = self.dialog.as_mut() else { return };
        let focus = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, EMAIL_FIELD));
        if let Some(focus) = focus {
            dialog.email.clone_from(&focus.text);
        }
        dialog.show_email(Caret::of(focus));
        dialog.panel.draw(ctx, frame, &[]);
    }
}
