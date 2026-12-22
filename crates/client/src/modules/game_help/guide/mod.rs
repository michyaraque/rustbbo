mod chat;
mod clicks;
mod review;
mod session;
#[cfg(test)]
mod tests;
mod views;
mod watch;
mod windows;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ChatReviewGuideDecidesOnOffer, ChatReviewGuideDetached, ChatReviewGuideVote, ChatReviewResults, ChatReviewSession, GetExtendedProfile,
    GetPendingCallsForHelp, GuideChatLine, GuideOnDutyStatus, GuideQueues, GuideRoomInvitation, GuideSessionAttached, GuideSessionCreate,
    GuideSessionEnd, GuideSessionError, GuideSessionFeedback, GuideSessionGetRequesterRoom, GuideSessionGuideDecides,
    GuideSessionInviteRequester, GuideSessionIsTyping, GuideSessionMessage, GuideSessionOnDutyUpdate, GuideSessionReport,
    GuideSessionRequesterCancels, GuideSessionResolved, GuideSessionStarted, GuideTicket, PerkAllowances, VoteStatus, parse_voting_status,
};
use proto::wire::Reader;
use render::Quad;

use self::chat::{Conversation, FACES, Kind, Speaker};
use self::clicks::{Click, classify};
use self::review::Votes;
use self::session::{Role, Session, Stage};
use self::watch::{IdleWatch, TypingWatch};
use self::windows::{INPUT, integer, text, text_with};
use super::panel::{Layer, Panel, has, is_close};
use super::track_event;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame, State};
use crate::imaging::portrait::Faces;
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::session::notification::HelpRequest;
use crate::widgets::chat_bubble::Side;
use crate::widgets::input::{self, InputField};

const NAME: &str = "game_help_guide";
const CHAT_FIELD: &str = "chat";
const REPORT_FIELD: &str = "report";
const REPORT_VIEW: &str = "report_window";
const REPORT_GAP: i32 = 10;
const FIRST_POSITION: (i32, i32) = (120, 80);
const CLOSE_BUTTON: &str = "header_button_close";
const COUNTDOWN: &str = "countdown";
const COUNTDOWN_DIGITS: usize = 2;
const REQUESTER_AVATAR: &str = "requester_avatar";
const ANIMATION_INTERVAL: f64 = 0.5;
const GUIDES_ENABLED: &str = "guides.enabled";
const TALENTS_ENABLED: &str = "talent.track.enabled";
const HELPER_TALENTS: &str = "helper";
const TOOL_PERK: &str = "USE_GUIDE_TOOL";
const REVIEW_PERK: &str = "JUDGE_CHAT_REVIEWS";
const TOUR_LINK: &str = "help/tour";
const SOUTH_EAST: u8 = 3;
const SOUTH_WEST: u8 = 5;

pub struct Guide {
    session: Session,
    on_duty: bool,
    status: GuideOnDutyStatus,
    queues: Option<GuideQueues>,
    may_guide: bool,
    may_review: bool,
    resubmit: bool,
    position: (i32, i32),
    panel: Option<Panel>,
    report: Option<Panel>,
    input: InputField,
    report_input: InputField,
    conversation: Option<Conversation>,
    votes: Votes,
    typing: TypingWatch,
    idle: IdleWatch,
    composer: Composer,
    faces: [Vec<Quad>; FACES.len()],
    requester: Vec<Quad>,
    portrayed: Option<u64>,
}

impl Default for Guide {
    fn default() -> Self {
        Self {
            session: Session::default(),
            on_duty: false,
            status: GuideOnDutyStatus { on_duty: false, guides: 0, helpers: 0, guardians: 0 },
            queues: None,
            may_guide: false,
            may_review: false,
            resubmit: false,
            position: FIRST_POSITION,
            panel: None,
            report: None,
            input: InputField::new(NAME, CHAT_FIELD, INPUT),
            report_input: InputField::new(NAME, REPORT_FIELD, INPUT),
            conversation: None,
            votes: Votes::default(),
            typing: TypingWatch::default(),
            idle: IdleWatch::default(),
            composer: Composer::default(),
            faces: Default::default(),
            requester: Vec::new(),
            portrayed: None,
        }
    }
}

impl ModuleDef<Client> for Guide {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Helper tool, help sessions and chat reviews")
        .deps(&["game_help"])
        .autoload(40)
        .packets(&[
            "GuideOnDutyStatus",
            "GuideSessionAttached",
            "GuideSessionDetached",
            "GuideSessionStarted",
            "GuideSessionEnded",
            "GuideSessionError",
            "GuideSessionMessage",
            "GuideSessionRequesterRoom",
            "GuideSessionInvitedToGuideRoom",
            "GuideSessionPartnerIsTyping",
            "PerkAllowances",
            "ChatReviewSessionOfferedToGuide",
            "ChatReviewSessionStarted",
            "ChatReviewSessionVotingStatus",
            "ChatReviewSessionResults",
            "ChatReviewSessionDetached",
        ])
        .layer(97);
}

fn flag(state: &State, key: &str) -> bool {
    state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(key))
}

fn visit(ctx: &mut Ctx, room_id: i32) {
    ctx.emit(Event::RoomSessionStarted { room_id });
    ctx.send("OpenFlatConnection", |w| {
        w.int(room_id).str("").int(-1);
    });
}

fn simple_alert(ctx: &mut Ctx, key: &str, parts: [&str; 3]) {
    let [title, subtitle, summary] = parts.map(|part| format!("${{{key}.{part}}}"));
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Simple { subtitle }, title, summary }));
}

impl Guide {
    fn queues(&mut self, state: &State) -> GuideQueues {
        *self.queues.get_or_insert_with(|| GuideQueues {
            tours: flag(state, "guidetool.handle.tour_requests"),
            help: flag(state, "guidetool.handle.help_requests"),
            reviews: flag(state, "guidetool.handle.chat_reviews"),
        })
    }

    fn open(&mut self, ctx: &mut Ctx, stage: Stage) -> bool {
        self.session.stage = stage;
        self.close_window(ctx);
        let Some(mut panel) = Panel::open(ctx, stage.view(), Layer::Window) else { return false };
        (panel.window.root.rect.x, panel.window.root.rect.y) = (0, 0);
        let mut panel = panel.at(self.position);
        panel.show(CLOSE_BUTTON, stage.closable());
        self.panel = Some(panel);
        self.input = InputField::new(NAME, CHAT_FIELD, INPUT);
        self.portrayed = None;
        self.restart_typing();
        true
    }

    fn close_window(&mut self, ctx: &mut Ctx) {
        if let Some(panel) = self.panel.take() {
            let bounds = panel.window.bounds();
            self.position = (bounds.x.max(0), bounds.y.max(0));
        }
        self.input.release(ctx.state);
        self.conversation = None;
        self.typing.stop();
    }

    fn restart_typing(&mut self) {
        self.typing.stop();
        if self.panel.is_none() || !self.session.stage.is_ongoing() {
            return;
        }
        self.typing.restart(self.input.text().chars().count());
        self.show_typing(false);
    }

    fn show_typing(&mut self, typing: bool) {
        if let (Some(conversation), Some(panel)) = (self.conversation.as_mut(), self.panel.as_mut()) {
            conversation.show_typing(panel, typing);
        }
    }

    fn close(&mut self, ctx: &mut Ctx, reopen_tool: bool) {
        self.session = Session::default();
        self.close_window(ctx);
        if self.on_duty && !self.may_guide {
            self.on_duty = false;
        }
        if reopen_tool && self.on_duty {
            self.open_tool(ctx);
        }
    }

    fn open_tool(&mut self, ctx: &mut Ctx) {
        if self.session.is_active() || !self.open(ctx, Stage::GuideTool) {
            return;
        }
        let queues = self.queues(ctx.state);
        if let Some(panel) = self.panel.as_mut() {
            windows::fill_tool(ctx.state, panel, self.status, self.may_review);
            windows::show_queues(panel, queues);
            windows::show_duty(ctx.state, panel, self.on_duty);
        }
    }

    fn request(&mut self, ctx: &mut Ctx, ticket: GuideTicket) {
        if self.session.is_active() {
            return;
        }
        if !ticket.is_tour() {
            self.create(ctx, ticket, "");
            return;
        }
        self.session.role = Role::User;
        self.session.stage = Stage::UserCreate;
        self.session.ticket = ticket;
        let description = text(ctx.state, "guide.help.request.tour.description");
        ctx.post(&GuideSessionCreate { ticket, description });
    }

    fn create(&mut self, ctx: &mut Ctx, ticket: GuideTicket, description: &str) {
        if self.session.is_active() {
            return;
        }
        self.session.role = Role::User;
        self.session.ticket = ticket;
        self.open(ctx, Stage::UserCreate);
        let limit = integer(ctx.state, "guide.help.request.max.description.length", 255);
        if let Some(widget) = self.panel.as_mut().and_then(|panel| panel.window.node_mut(INPUT)) {
            input::limit(widget, limit);
        }
        self.input.set(ctx.state, description);
    }

    fn attached(&mut self, ctx: &mut Ctx, attached: GuideSessionAttached) {
        let GuideSessionAttached { as_guide, ticket, description, wait_seconds } = attached;
        let unexpected = if as_guide { self.session.is_guide() } else { !self.session.is_user() };
        if unexpected {
            return self.fail(ctx);
        }
        let now = ctx.time();
        if as_guide {
            if !self.on_duty || self.session.is_active() {
                return;
            }
            self.session.role = Role::Guide;
            self.open(ctx, Stage::GuideAccept);
            ctx.emit(Event::Sound(SoundRequest::Play(Cue::GuideRequest)));
        } else {
            self.open(ctx, Stage::UserPending);
        }
        if let Some(panel) = self.panel.as_mut() {
            if as_guide {
                windows::fill_offer(ctx.state, panel, ticket, &description);
                panel.count_down(COUNTDOWN, COUNTDOWN_DIGITS, wait_seconds, now);
            } else {
                windows::fill_pending(ctx.state, panel, ticket, &description, wait_seconds, now);
            }
        }
        (self.session.ticket, self.session.description) = (ticket, description);
    }

    fn started(&mut self, ctx: &mut Ctx, started: GuideSessionStarted) {
        (self.session.requester, self.session.guide) = (started.requester, started.guide);
        self.typing.forget();
        if self.session.is_guide() {
            if self.on_duty {
                self.start_helping(ctx);
            }
        } else if self.session.is_user() {
            self.start_asking(ctx);
        }
    }

    fn start_asking(&mut self, ctx: &mut Ctx) {
        self.open(ctx, Stage::UserOngoing);
        let now = ctx.time();
        self.conversation = Conversation::new(ctx.state, now);
        if let Some(conversation) = self.conversation.as_mut() {
            conversation.log.notice(text(ctx.state, "guide.help.requester.disclaimer"));
            if self.session.ticket.is_tour() {
                conversation.log.reminder(text(ctx.state, "guide.help.request.tour.reminder"));
            } else {
                conversation.log.say(Speaker::Requester, Side::Left, Kind::System, self.session.description.clone(), now);
            }
        }
        let guide = &self.session.guide.name;
        if let Some(panel) = self.panel.as_mut() {
            panel.title(&text_with(ctx.state, "guide.help.request.user.ongoing.title", &[("name", guide)]));
            panel.caption("guide_name_link", guide.as_str());
            windows::fill_input(ctx.state, panel, "guide.help.request.user.ongoing.input.help", guide);
        }
    }

    fn start_helping(&mut self, ctx: &mut Ctx) {
        self.open(ctx, Stage::GuideOngoing);
        let now = ctx.time();
        self.conversation = Conversation::new(ctx.state, now);
        if let Some(conversation) = self.conversation.as_mut() {
            conversation.log.say(Speaker::Requester, Side::Right, Kind::System, self.session.description.clone(), now);
        }
        let requester = &self.session.requester.name;
        if let Some(panel) = self.panel.as_mut() {
            panel.title(&text_with(ctx.state, "guide.help.request.guide.ongoing.title", &[("name", requester)]));
            windows::fill_input(ctx.state, panel, "guide.help.request.guide.ongoing.input.empty", requester);
        }
        if self.session.ticket.is_tour() {
            let summary = text_with(ctx.state, "guide.help.request.join.room.summary", &[("name", requester)]);
            let kind = AlertKind::ConfirmThen(ConfirmAction::JoinGuidedUser);
            ctx.emit(Event::Alert(Alert { kind, title: "${guide.help.request.join.room.title}".into(), summary }));
        }
    }

    fn detached(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.resubmit) {
            let Session { ticket, description, .. } = std::mem::take(&mut self.session);
            self.create(ctx, ticket, &description);
        } else if self.session.is_user() && self.session.stage == Stage::UserFeedback {
            self.open(ctx, Stage::UserThanks);
        } else {
            self.close(ctx, true);
        }
    }

    fn ended(&mut self, ctx: &mut Ctx, end: GuideSessionEnd) {
        if self.session.is_guide() {
            if self.on_duty {
                self.finish_helping(ctx, end);
            }
            return;
        }
        if !self.session.is_user() {
            return;
        }
        self.open(ctx, if end == GuideSessionEnd::Disconnected { Stage::UserDisconnected } else { Stage::UserFeedback });
        if let Some(panel) = self.panel.as_mut() {
            panel.caption("guide_name_link", self.session.guide.name.as_str());
        }
    }

    fn finish_helping(&mut self, ctx: &mut Ctx, end: GuideSessionEnd) {
        self.open(ctx, Stage::GuideClosed);
        let name = &self.session.requester.name;
        let reason = match end {
            GuideSessionEnd::ClosedByGuide => text(ctx.state, "guide.help.request.guide.closed.reason.you"),
            _ => text_with(ctx.state, "guide.help.request.guide.closed.reason.other", &[("name", name)]),
        };
        if let Some(panel) = self.panel.as_mut() {
            panel.caption("close_reason", reason);
            panel.caption("report_link", text_with(ctx.state, "guide.help.request.guide.closed.report.link", &[("name", name)]));
        }
    }

    fn fail(&mut self, ctx: &mut Ctx) {
        self.on_duty = false;
        self.open(ctx, Stage::Error);
    }

    fn error(&mut self, ctx: &mut Ctx, error: GuideSessionError) {
        match error {
            GuideSessionError::Generic => self.fail(ctx),
            GuideSessionError::NotEnoughHelpers => {
                simple_alert(ctx, "guide.bully.request.error.not_enough_guardians", ["title", "heading", "message"]);
                self.close(ctx, true);
            }
            GuideSessionError::Rejected => {
                self.on_duty = false;
                self.open(ctx, Stage::Rejected);
                if let Some(panel) = self.panel.as_mut().filter(|_| self.session.ticket.is_tour()) {
                    panel.title(&text(ctx.state, "guide.help.request.no_tour_guides.title"));
                    panel.caption("heading", text(ctx.state, "guide.help.request.no_tour_guides.heading"));
                    panel.caption("message", text(ctx.state, "guide.help.request.no_tour_guides.message"));
                }
            }
        }
    }

    fn say(&mut self, speaker: Speaker, side: Side, kind: Kind, text: String, now: f64) {
        if let Some(conversation) = self.conversation.as_mut() {
            conversation.log.say(speaker, side, kind, text, now);
            conversation.update();
        }
        self.restart_typing();
    }

    fn heard(&mut self, line: GuideChatLine, now: f64) {
        let speaker = if line.sender_id == self.session.guide.id { Speaker::Guide } else { Speaker::Requester };
        let own = if self.session.is_guide() { self.session.guide.id } else { self.session.requester.id };
        let side = if line.sender_id == own { Side::Left } else { Side::Right };
        self.say(speaker, side, Kind::Plain, line.text, now);
    }

    fn requester_room(&mut self, ctx: &mut Ctx, room_id: i32) {
        if !self.session.stage.is_ongoing() {
            return;
        }
        if room_id > 0 {
            return visit(ctx, room_id);
        }
        let missing = text(ctx.state, "guide.help.request.guide.ongoing.user.not.in.room.error");
        self.say(Speaker::Guide, Side::Left, Kind::System, missing, ctx.time());
    }

    fn invited(&mut self, ctx: &mut Ctx, invitation: &GuideRoomInvitation) {
        if !self.session.stage.is_ongoing() {
            return;
        }
        let now = ctx.time();
        let room_id = invitation.room_id;
        if self.session.is_guide() {
            let name = &self.session.requester.name;
            let outcome = if room_id > 0 {
                text_with(ctx.state, "guide.help.request.guide.ongoing.error.invite.success", &[("name", name)])
            } else {
                text(ctx.state, "guide.help.request.guide.ongoing.error.invite.failed")
            };
            if !outcome.is_empty() {
                self.say(Speaker::Guide, Side::Right, Kind::System, outcome, now);
            }
        } else if room_id > 0 {
            let params = [("name", self.session.guide.name.as_str()), ("roomname", invitation.room_name.as_str())];
            let message = text_with(ctx.state, "guide.help.request.user.ongoing.visit.guide.request.message", &params);
            self.say(Speaker::Guide, Side::Right, Kind::Invitation { room_id }, message, now);
        }
    }

    fn allowances(&mut self, ctx: &mut Ctx, perks: &PerkAllowances) {
        (self.may_guide, self.may_review) = (perks.is_allowed(TOOL_PERK), perks.is_allowed(REVIEW_PERK));
        if self.session.stage != Stage::GuideTool || self.may_guide {
            return;
        }
        if std::mem::take(&mut self.on_duty) {
            ctx.post(&GuideSessionOnDutyUpdate { on_duty: false, queues: GuideQueues::default() });
        }
        self.close(ctx, false);
    }

    fn offer_review(&mut self, ctx: &mut Ctx, seconds: i32) {
        self.open(ctx, Stage::ReviewAccept);
        ctx.emit(Event::Sound(SoundRequest::Play(Cue::GuideRequest)));
        let now = ctx.time();
        if let Some(panel) = self.panel.as_mut() {
            panel.count_down(COUNTDOWN, COUNTDOWN_DIGITS, seconds, now);
        }
    }

    fn start_review(&mut self, ctx: &mut Ctx, review: &ChatReviewSession) {
        self.open(ctx, Stage::ReviewVote);
        let now = ctx.time();
        if let Some(panel) = self.panel.as_mut() {
            panel.count_down(COUNTDOWN, COUNTDOWN_DIGITS, review.voting_seconds, now);
            review::show_record(ctx.state, panel, &review.record);
        }
    }

    fn show_results(&mut self, ctx: &mut Ctx, results: ChatReviewResults) {
        self.open(ctx, Stage::ReviewResults);
        if let Some(panel) = self.panel.as_mut() {
            review::show_result(ctx.state, panel, results.winning);
            self.votes.show_own(ctx.state, panel, results.own);
            self.votes.show(ctx.state, panel, results.votes);
        }
    }

    fn change_duty(&mut self, ctx: &mut Ctx) {
        let queues = self.queues(ctx.state);
        if !self.on_duty && queues.is_empty() {
            simple_alert(ctx, "guide.help.guide.tool.noqueueselected", ["caption", "subtitle", "message"]);
            return;
        }
        self.on_duty = !self.on_duty;
        if let Some(panel) = self.panel.as_mut() {
            windows::show_duty(ctx.state, panel, self.on_duty);
        }
        let queues = if self.on_duty { queues } else { GuideQueues::default() };
        ctx.post(&GuideSessionOnDutyUpdate { on_duty: self.on_duty, queues });
    }

    fn toggle_queue(&mut self, state: &State, toggle: impl FnOnce(&mut GuideQueues)) {
        let mut queues = self.queues(state);
        toggle(&mut queues);
        self.queues = Some(queues);
        if let Some(panel) = self.panel.as_mut() {
            windows::show_queues(panel, queues);
        }
    }

    fn submit_request(&mut self, ctx: &mut Ctx) {
        let description = self.input.text().trim().to_owned();
        let least = integer(ctx.state, "guide.help.request.min.description.length", 15);
        if (description.chars().count() as i32) < least {
            if let Some(panel) = self.panel.as_mut() {
                panel.show("create_error", true);
            }
            return;
        }
        ctx.post(&GuideSessionCreate { ticket: self.session.ticket, description });
        self.close_window(ctx);
    }

    fn submit_line(&mut self, ctx: &mut Ctx) {
        if self.input.text().is_empty() || !self.session.stage.is_ongoing() {
            return;
        }
        ctx.post(&GuideSessionMessage(self.input.text().to_owned()));
        self.input.set(ctx.state, "");
        self.restart_typing();
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        if self.input.submits(path) {
            return self.submit_line(ctx);
        }
        if self.input.owns(path) {
            return self.input.focus(ctx.state);
        }
        match self.conversation.as_ref().and_then(|conversation| conversation.log.click(path)) {
            Some(chat::Click::Profile(speaker)) => {
                let party = if speaker == Speaker::Guide { &self.session.guide } else { &self.session.requester };
                return ctx.post(&GetExtendedProfile { user_id: party.id, open: true });
            }
            Some(chat::Click::Room(room_id)) => {
                return ctx.send("GetGuestRoom", |w| {
                    w.int(room_id).int(0).int(1);
                });
            }
            None => {}
        }
        if let Some(click) = classify(self.session.stage, path) {
            self.act(ctx, click);
        }
    }

    fn act(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close => match self.session.stage {
                Stage::GuideTool | Stage::UserThanks => self.close(ctx, false),
                Stage::GuideClosed => self.finish(ctx, &GuideSessionFeedback(true)),
                Stage::UserDisconnected => self.finish(ctx, &GuideSessionFeedback(false)),
                Stage::ReviewWaiting | Stage::ReviewResults => self.act(ctx, Click::Leave),
                _ => self.close(ctx, true),
            },
            Click::Dismiss => self.act(ctx, Click::Close),
            Click::Duty => self.change_duty(ctx),
            Click::Tours => self.toggle_queue(ctx.state, |queues| queues.tours = !queues.tours),
            Click::Help => self.toggle_queue(ctx.state, |queues| queues.help = !queues.help),
            Click::Reviews => self.toggle_queue(ctx.state, |queues| queues.reviews = !queues.reviews),
            Click::Skills => {
                if flag(ctx.state, TALENTS_ENABLED) {
                    track_event(ctx, ["Talent", HELPER_TALENTS, "talent.open", "guidetool"], 0);
                    ctx.send("GetTalentTrack", |w| {
                        w.str(HELPER_TALENTS);
                    });
                }
            }
            Click::Create => self.submit_request(ctx),
            Click::Accept if self.session.stage == Stage::ReviewAccept => {
                ctx.post(&ChatReviewGuideDecidesOnOffer(true));
                self.open(ctx, Stage::ReviewGathering);
            }
            Click::Skip if self.session.stage == Stage::ReviewAccept => {
                ctx.post(&ChatReviewGuideDecidesOnOffer(false));
                self.close(ctx, true);
            }
            Click::Accept => self.finish(ctx, &GuideSessionGuideDecides(true)),
            Click::Skip => self.finish(ctx, &GuideSessionGuideDecides(false)),
            Click::Visit => ctx.post(&GuideSessionGetRequesterRoom),
            Click::Invite => ctx.post(&GuideSessionInviteRequester),
            Click::Report => ctx.post(&GetPendingCallsForHelp),
            Click::Resolve => self.finish(ctx, &GuideSessionResolved),
            Click::CancelRequest => self.finish(ctx, &GuideSessionRequesterCancels),
            Click::GuideProfile => ctx.post(&GetExtendedProfile { user_id: self.session.guide.id, open: true }),
            Click::Recommend(positive) => self.finish(ctx, &GuideSessionFeedback(positive)),
            Click::Resubmit => {
                self.resubmit = true;
                self.finish(ctx, &GuideSessionFeedback(false));
            }
            Click::Vote(vote) => {
                ctx.post(&ChatReviewGuideVote(vote));
                self.open(ctx, Stage::ReviewWaiting);
                if let Some(panel) = self.panel.as_mut() {
                    self.votes.show_own(ctx.state, panel, VoteStatus::from(vote));
                }
            }
            Click::Leave => {
                ctx.post(&ChatReviewGuideDetached);
                self.close(ctx, true);
            }
        }
    }

    fn finish(&mut self, ctx: &mut Ctx, message: &impl proto::messages::Outgoing) {
        ctx.post(message);
        self.close_window(ctx);
    }

    fn open_report(&mut self, ctx: &mut Ctx) {
        let (None, Some(owner)) = (self.report.as_ref(), self.panel.as_ref()) else { return };
        let bounds = owner.window.bounds();
        let Some(mut panel) = Panel::open(ctx, REPORT_VIEW, Layer::Window) else { return };
        let width = panel.window.root.rect.w;
        let x = (bounds.x + bounds.w + REPORT_GAP).min(ctx.state.screen.size().0 - width).max(0);
        (panel.window.root.rect.x, panel.window.root.rect.y) = (0, 0);
        self.report = Some(panel.at((x, bounds.y.max(0))));
        self.report_input = InputField::new(NAME, REPORT_FIELD, INPUT);
    }

    fn close_report(&mut self, ctx: &mut Ctx) {
        self.report = None;
        self.report_input.release(ctx.state);
    }

    fn click_report(&mut self, ctx: &mut Ctx, path: &[String]) {
        if self.report_input.owns(path) {
            self.report_input.focus(ctx.state);
        } else if is_close(path) || has(path, "cancel_link") {
            self.close_report(ctx);
        } else if has(path, "submit_button") {
            if self.report_input.text().is_empty() {
                if let Some(panel) = self.report.as_mut() {
                    panel.show("report_error", true);
                }
                return;
            }
            ctx.post(&GuideSessionReport(self.report_input.text().to_owned()));
            self.close_report(ctx);
            self.close_window(ctx);
        }
    }

    fn aim_votes(&mut self, ctx: &Ctx, event: &Event) {
        let (Some(panel), Stage::ReviewVote) = (self.panel.as_mut(), self.session.stage) else { return };
        let (x, y, down) = match *event {
            Event::Hover { x, y } => (x as i32, y as i32, ctx.state.ui.down),
            Event::Press { x, y } => (x as i32, y as i32, true),
            Event::Release { x, y } => (x as i32, y as i32, false),
            _ => return,
        };
        let vote =
            panel.window.accepts(&ctx.state.ui, x, y).then(|| panel.window.hit(x, y)).flatten().and_then(|path| review::vote_at(&path));
        review::highlight_votes(panel, vote, down);
    }

    fn portray(&mut self, ctx: &mut Ctx) {
        let (requester, guide) = (&self.session.requester, &self.session.guide);
        let closed = self.session.stage == Stage::GuideClosed;
        if self.conversation.is_none() && !closed {
            return;
        }
        let state = &mut *ctx.state;
        let epoch = state.assets.epoch();
        if self.portrayed == Some(epoch) {
            return;
        }
        self.portrayed = Some(epoch);
        let Some(boot) = state.boot.as_ref() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        if closed {
            let portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
            self.requester.clear();
            faces.at_origin(&mut self.composer, &parse_figure(&requester.figure), portrait, &mut self.requester);
        }
        let Some(conversation) = self.conversation.as_ref() else { return };
        for (quads, (speaker, side, _)) in self.faces.iter_mut().zip(FACES) {
            if !conversation.log.shows(speaker, side) {
                continue;
            }
            let party = if speaker == Speaker::Guide { guide } else { requester };
            let dir = if side == Side::Left { SOUTH_EAST } else { SOUTH_WEST };
            let portrait = Portrait { scale: Scale::Large, dir, head_only: false };
            faces.canvas(&mut self.composer, &parse_figure(&party.figure), portrait, quads);
        }
    }
}

impl Module<Client> for Guide {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now = ctx.time();
        match name {
            "GuideOnDutyStatus" => {
                if let Ok(status) = GuideOnDutyStatus::parse(r) {
                    (self.on_duty, self.status) = (status.on_duty, status);
                    self.open_tool(ctx);
                }
            }
            "GuideSessionAttached" => {
                if let Ok(attached) = GuideSessionAttached::parse(r) {
                    self.attached(ctx, attached);
                }
            }
            "GuideSessionStarted" => {
                if let Ok(started) = GuideSessionStarted::parse(r) {
                    self.started(ctx, started);
                }
            }
            "GuideSessionDetached" => self.detached(ctx),
            "GuideSessionEnded" => {
                if let Ok(reason) = r.int() {
                    self.ended(ctx, GuideSessionEnd::from_wire(reason));
                }
            }
            "GuideSessionError" => {
                if let Ok(code) = r.int() {
                    self.error(ctx, GuideSessionError::from_wire(code));
                }
            }
            "GuideSessionMessage" => {
                if let Ok(line) = GuideChatLine::parse(r)
                    && self.session.stage.is_ongoing()
                {
                    self.heard(line, now);
                    self.portrayed = None;
                }
            }
            "GuideSessionRequesterRoom" => {
                if let Ok(room_id) = r.int() {
                    self.requester_room(ctx, room_id);
                }
            }
            "GuideSessionInvitedToGuideRoom" => {
                if let Ok(invitation) = GuideRoomInvitation::parse(r) {
                    self.invited(ctx, &invitation);
                    self.portrayed = None;
                }
            }
            "GuideSessionPartnerIsTyping" => {
                if let Ok(typing) = r.bool() {
                    self.show_typing(typing);
                }
            }
            "PerkAllowances" => {
                if let Ok(perks) = PerkAllowances::parse(r) {
                    self.allowances(ctx, &perks);
                }
            }
            "ChatReviewSessionOfferedToGuide" => {
                if let Ok(seconds) = r.int() {
                    self.offer_review(ctx, seconds);
                }
            }
            "ChatReviewSessionStarted" => {
                if let Ok(review) = ChatReviewSession::parse(r) {
                    self.start_review(ctx, &review);
                }
            }
            "ChatReviewSessionVotingStatus" => {
                if let (Ok(statuses), Some(panel), Stage::ReviewWaiting) = (parse_voting_status(r), self.panel.as_mut(), self.session.stage)
                {
                    self.votes.show(ctx.state, panel, statuses);
                }
            }
            "ChatReviewSessionResults" => {
                if let Ok(results) = ChatReviewResults::parse(r) {
                    self.show_results(ctx, results);
                }
            }
            "ChatReviewSessionDetached" => self.close(ctx, true),
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Help(HelpRequest::GuideTool) => {
                let queues = self.queues(ctx.state);
                ctx.post(&GuideSessionOnDutyUpdate { on_duty: self.on_duty, queues });
            }
            &Event::Help(HelpRequest::Guide(ticket)) => self.request(ctx, ticket),
            Event::Help(HelpRequest::ReportGuideSession) => self.open_report(ctx),
            Event::ClientLink(link) if link == TOUR_LINK => {
                if flag(ctx.state, GUIDES_ENABLED) {
                    self.request(ctx, GuideTicket::NewUserTour);
                }
            }
            Event::Confirmed(ConfirmAction::JoinGuidedUser) => ctx.post(&GuideSessionGetRequesterRoom),
            Event::Submit { focus } if focus.is(NAME, CHAT_FIELD) => self.submit_line(ctx),
            _ => {
                if let Event::Hover { .. } = event {
                    self.idle.touch(ctx.time());
                }
                self.aim_votes(ctx, event);
                if let Some(path) = self.report.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) {
                    self.click_report(ctx, &path);
                } else if let Some(path) = self.panel.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) {
                    self.click(ctx, &path);
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let now = ctx.time();
        if self.on_duty
            && let Some(idle) = self.idle.tick(dt, now)
            && idle > f64::from(integer(ctx.state, "guidetool.idle.timeout", 300))
        {
            let queues = self.queues(ctx.state);
            ctx.post(&GuideSessionOnDutyUpdate { on_duty: false, queues });
        }
        if let Some(panel) = self.report.as_mut() {
            self.report_input.sync(ctx.state, &mut panel.window);
        }
        let Some(panel) = self.panel.as_mut() else { return };
        self.input.sync(ctx.state, &mut panel.window);
        panel.tick(ctx.state, now);
        self.votes.animate(panel, (now / ANIMATION_INTERVAL) as usize);
        if let Some(typing) = self.typing.tick(dt, self.input.text().chars().count()) {
            ctx.post(&GuideSessionIsTyping(typing));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.panel.is_none() && self.report.is_none() {
            return;
        }
        self.portray(ctx);
        let now = ctx.time();
        if let Some(panel) = self.panel.as_mut() {
            if let Some(conversation) = self.conversation.as_mut() {
                conversation.render(ctx.state, panel, (&self.session.requester, &self.session.guide), now);
                let slots: [(&str, &[Quad]); FACES.len()] = std::array::from_fn(|index| (FACES[index].2, self.faces[index].as_slice()));
                panel.draw(ctx, frame, &slots);
            } else {
                panel.draw(ctx, frame, &[(REQUESTER_AVATAR, &self.requester)]);
            }
        }
        if let Some(panel) = self.report.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
    }
}
