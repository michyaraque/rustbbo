use proto::messages::{
    GuideChatLine, GuideRoomInvitation, GuideSessionAttached, GuideSessionCreate, GuideSessionEnd, GuideSessionError, GuideSessionStarted,
    GuideTicket,
};

use super::chat::{Conversation, Kind, Speaker};
use super::session::{Role, Session, Stage};
use super::session_panel::simple_alert;
use super::windows::{INPUT, integer, text, text_with};
use super::{COUNTDOWN, COUNTDOWN_DIGITS, Guide, windows};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event};
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::widgets::chat_bubble::Side;
use crate::widgets::input;

fn visit(ctx: &mut Ctx, room_id: i32) {
    ctx.emit(Event::RoomSessionStarted { room_id });
    ctx.send("OpenFlatConnection", |w| {
        w.int(room_id).str("").int(-1);
    });
}

impl Guide {
    pub(super) fn request(&mut self, ctx: &mut Ctx, ticket: GuideTicket) {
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

    pub(super) fn attached(&mut self, ctx: &mut Ctx, attached: GuideSessionAttached) {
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

    pub(super) fn started(&mut self, ctx: &mut Ctx, started: GuideSessionStarted) {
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

    pub(super) fn detached(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.resubmit) {
            let Session { ticket, description, .. } = std::mem::take(&mut self.session);
            self.create(ctx, ticket, &description);
        } else if self.session.is_user() && self.session.stage == Stage::UserFeedback {
            self.open(ctx, Stage::UserThanks);
        } else {
            self.close(ctx, true);
        }
    }

    pub(super) fn ended(&mut self, ctx: &mut Ctx, end: GuideSessionEnd) {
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

    pub(super) fn error(&mut self, ctx: &mut Ctx, error: GuideSessionError) {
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

    pub(super) fn heard(&mut self, line: GuideChatLine, now: f64) {
        let speaker = if line.sender_id == self.session.guide.id { Speaker::Guide } else { Speaker::Requester };
        let own = if self.session.is_guide() { self.session.guide.id } else { self.session.requester.id };
        let side = if line.sender_id == own { Side::Left } else { Side::Right };
        self.say(speaker, side, Kind::Plain, line.text, now);
    }

    pub(super) fn requester_room(&mut self, ctx: &mut Ctx, room_id: i32) {
        if !self.session.stage.is_ongoing() {
            return;
        }
        if room_id > 0 {
            return visit(ctx, room_id);
        }
        let missing = text(ctx.state, "guide.help.request.guide.ongoing.user.not.in.room.error");
        self.say(Speaker::Guide, Side::Left, Kind::System, missing, ctx.time());
    }

    pub(super) fn invited(&mut self, ctx: &mut Ctx, invitation: &GuideRoomInvitation) {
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

    pub(super) fn finish(&mut self, ctx: &mut Ctx, message: &impl proto::messages::Outgoing) {
        ctx.post(message);
        self.close_window(ctx);
    }
}
