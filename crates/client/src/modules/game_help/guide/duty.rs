use proto::messages::{ChatReviewResults, ChatReviewSession, GuideQueues, GuideSessionOnDutyUpdate, PerkAllowances};

use super::session::Stage;
use super::session_panel::simple_alert;
use super::{COUNTDOWN, COUNTDOWN_DIGITS, Guide, flag, review, windows};
use crate::host::{Ctx, Event, State};
use crate::modules::game_sound::{Cue, SoundRequest};

const TOOL_PERK: &str = "USE_GUIDE_TOOL";
const REVIEW_PERK: &str = "JUDGE_CHAT_REVIEWS";

impl Guide {
    pub(super) fn queues(&mut self, state: &State) -> GuideQueues {
        *self.queues.get_or_insert_with(|| GuideQueues {
            tours: flag(state, "guidetool.handle.tour_requests"),
            help: flag(state, "guidetool.handle.help_requests"),
            reviews: flag(state, "guidetool.handle.chat_reviews"),
        })
    }

    pub(super) fn allowances(&mut self, ctx: &mut Ctx, perks: &PerkAllowances) {
        (self.may_guide, self.may_review) = (perks.is_allowed(TOOL_PERK), perks.is_allowed(REVIEW_PERK));
        if self.session.stage != Stage::GuideTool || self.may_guide {
            return;
        }
        if std::mem::take(&mut self.on_duty) {
            ctx.post(&GuideSessionOnDutyUpdate { on_duty: false, queues: GuideQueues::default() });
        }
        self.close(ctx, false);
    }

    pub(super) fn offer_review(&mut self, ctx: &mut Ctx, seconds: i32) {
        self.open(ctx, Stage::ReviewAccept);
        ctx.emit(Event::Sound(SoundRequest::Play(Cue::GuideRequest)));
        let now = ctx.time();
        if let Some(panel) = self.panel.as_mut() {
            panel.count_down(COUNTDOWN, COUNTDOWN_DIGITS, seconds, now);
        }
    }

    pub(super) fn start_review(&mut self, ctx: &mut Ctx, review: &ChatReviewSession) {
        self.open(ctx, Stage::ReviewVote);
        let now = ctx.time();
        if let Some(panel) = self.panel.as_mut() {
            panel.count_down(COUNTDOWN, COUNTDOWN_DIGITS, review.voting_seconds, now);
            review::show_record(ctx.state, panel, &review.record);
        }
    }

    pub(super) fn show_results(&mut self, ctx: &mut Ctx, results: ChatReviewResults) {
        self.open(ctx, Stage::ReviewResults);
        if let Some(panel) = self.panel.as_mut() {
            review::show_result(ctx.state, panel, results.winning);
            self.votes.show_own(ctx.state, panel, results.own);
            self.votes.show(ctx.state, panel, results.votes);
        }
    }

    pub(super) fn change_duty(&mut self, ctx: &mut Ctx) {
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

    pub(super) fn toggle_queue(&mut self, state: &State, toggle: impl FnOnce(&mut GuideQueues)) {
        let mut queues = self.queues(state);
        toggle(&mut queues);
        self.queues = Some(queues);
        if let Some(panel) = self.panel.as_mut() {
            windows::show_queues(panel, queues);
        }
    }
}
