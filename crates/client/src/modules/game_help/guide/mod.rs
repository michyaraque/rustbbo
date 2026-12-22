mod actions;
mod chat;
mod clicks;
mod duty;
mod help_session;
mod review;
mod session;
mod session_panel;
#[cfg(test)]
mod tests;
mod views;
mod watch;
mod windows;

use avatar::compose::Composer;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ChatReviewResults, ChatReviewSession, GuideChatLine, GuideOnDutyStatus, GuideQueues, GuideRoomInvitation, GuideSessionAttached,
    GuideSessionEnd, GuideSessionError, GuideSessionGetRequesterRoom, GuideSessionIsTyping, GuideSessionOnDutyUpdate, GuideSessionStarted,
    GuideTicket, PerkAllowances, parse_voting_status,
};
use proto::wire::Reader;
use render::Quad;

use self::chat::{Conversation, FACES};
use self::review::Votes;
use self::session::{Session, Stage};
use self::watch::{IdleWatch, TypingWatch};
use self::windows::{INPUT, integer};
use super::panel::Panel;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame, State};
use crate::session::notification::HelpRequest;
use crate::widgets::input::InputField;

const NAME: &str = "game_help_guide";
const CHAT_FIELD: &str = "chat";
const REPORT_FIELD: &str = "report";
const FIRST_POSITION: (i32, i32) = (120, 80);
const COUNTDOWN: &str = "countdown";
const COUNTDOWN_DIGITS: usize = 2;
const REQUESTER_AVATAR: &str = "requester_avatar";
const ANIMATION_INTERVAL: f64 = 0.5;
const GUIDES_ENABLED: &str = "guides.enabled";
const TOUR_LINK: &str = "help/tour";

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
