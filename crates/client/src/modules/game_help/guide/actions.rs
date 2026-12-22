use proto::messages::{
    ChatReviewGuideDecidesOnOffer, ChatReviewGuideDetached, ChatReviewGuideVote, GetExtendedProfile, GetPendingCallsForHelp,
    GuideSessionCreate, GuideSessionFeedback, GuideSessionGetRequesterRoom, GuideSessionGuideDecides, GuideSessionInviteRequester,
    GuideSessionMessage, GuideSessionReport, GuideSessionRequesterCancels, GuideSessionResolved, TALENT_HELPER, VoteStatus,
};

use super::super::panel::{Layer, Panel, has, is_close};
use super::chat::Speaker;
use super::clicks::{Click, classify};
use super::session::Stage;
use super::windows::{INPUT, integer};
use super::{Guide, NAME, REPORT_FIELD, chat};
use crate::host::Ctx;
use crate::session::talents;
use crate::widgets::input::InputField;

const REPORT_VIEW: &str = "report_window";
const REPORT_GAP: i32 = 10;

impl Guide {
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

    pub(super) fn submit_line(&mut self, ctx: &mut Ctx) {
        if self.input.text().is_empty() || !self.session.stage.is_ongoing() {
            return;
        }
        ctx.post(&GuideSessionMessage(self.input.text().to_owned()));
        self.input.set(ctx.state, "");
        self.restart_typing();
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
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
                if talents::enabled(ctx.state) {
                    talents::open_track(ctx, TALENT_HELPER, "guidetool");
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

    pub(super) fn open_report(&mut self, ctx: &mut Ctx) {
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

    pub(super) fn click_report(&mut self, ctx: &mut Ctx, path: &[String]) {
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
}
