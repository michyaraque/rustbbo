use plugins::events::{AiReply, AiTool, EventKind};
use plugins::message::{Input, Output};
use plugins::tools::Told;

use super::tooling::Used;
use super::{Cause, Running};
use crate::assistant::texts;
use crate::host::Ctx;
use crate::modules::client_plugins::desk::Wish;
use crate::modules::client_plugins::kept::{Ended, Finished, SharedCall, Talks, Wanted};

const BROKEN: &str = "the plugin stopped because of an error";
const LEFT_OUT: &str = "the plugin is only allowed to look: nothing was done. Tell the player that it cannot do it";

impl Running {
    pub fn talks(&self) -> &Talks {
        &self.kept.talks
    }

    pub fn stop_talks(&mut self) {
        self.kept.talks.stop_all();
    }

    pub fn forget_talks(&mut self) {
        self.kept.talks.forget_all();
    }

    pub(crate) fn forget_talk(&mut self, talk: &str) {
        self.kept.talks.forget(talk);
    }

    pub fn say_talk(&mut self, ctx: &mut Ctx, talk: &plugins::api::Talk) {
        let now = ctx.time();
        self.kept.talks.say(talk, ctx.state.assistant.chosen(&self.cover.about().id, talk.model.as_deref()), now);
    }

    pub(crate) fn finish_shared(&mut self, ctx: &mut Ctx, wanted: Wanted, output: Option<Box<Output>>, now: f64) -> Vec<Wish> {
        self.follow(Cause::Clock);
        self.complete_tool(ctx, wanted, output, now)
    }

    pub(super) fn converse(&mut self, ctx: &mut Ctx) -> Vec<Wish> {
        let mut wishes = Vec::new();
        let (diary, now) = (self.kept.diary.clone(), ctx.time());
        for round in self.kept.talks.receive() {
            diary.round(&self.cover.about().id, &round, now);
        }
        if let Some(rhythm) = self.kept.talks.left() {
            wishes.extend(self.ask_in(ctx, &Input::StopTool, Some(rhythm)).1);
        }
        for wanted in self.kept.talks.calls(now) {
            self.follow(Cause::Clock);
            let shared = ctx
                .state
                .shared_tools
                .iter()
                .find(|shared| shared.exposed == wanted.call.name && shared.owner != self.cover.about().id)
                .cloned();
            if let Some(shared) = shared {
                self.kept.shared.push(SharedCall { wanted, owner: shared.owner, tool: shared.tool.name });
                continue;
            }
            let (used, wished) = self.use_tool(ctx, &wanted);
            wishes.extend(wished);
            self.touched(ctx);
            let Used::Done(output) = used else {
                self.kept.talks.works_on(wanted, now);
                continue;
            };
            wishes.extend(self.complete_tool(ctx, wanted, output, now));
        }
        for finished in self.kept.talks.ended() {
            if self.hears(EventKind::AiReply) {
                let reply = told(finished, texts::of(ctx.state));
                wishes.extend(self.hear(ctx, &reply.into()).1);
            }
        }
        wishes
    }

    fn complete_tool(&mut self, ctx: &mut Ctx, wanted: Wanted, output: Option<Box<Output>>, now: f64) -> Vec<Wish> {
        let mut wishes = Vec::new();
        let (answer, is_fine) = match output.map(|output| *output) {
            _ if self.kept.has_left_out => (LEFT_OUT.to_owned(), false),
            Some(Output::Told(Told::Later(progress))) => {
                self.kept.talks.goes_on(wanted, progress, now);
                return wishes;
            }
            Some(Output::Told(Told::Fine(text))) => (text, true),
            Some(Output::Told(Told::Wrong(why))) => (why, false),
            _ => (BROKEN.to_owned(), false),
        };
        let (state, id) = (&ctx.state, &self.cover.about().id);
        let diary = self.kept.diary.clone();
        diary.tool(id, &wanted.call, (&answer, is_fine), now);
        self.kept.talks.used(&wanted, (answer.clone(), is_fine), |model| state.assistant.chosen(id, model));
        if self.hears(EventKind::AiTool) {
            let Wanted { talk, call, note, .. } = wanted;
            let used = AiTool { talk, tool: call.name, note, given: call.given, answer, is_fine };
            wishes.extend(self.hear(ctx, &used.into()).1);
        }
        wishes
    }
}

fn told(Finished { talk, model, ended }: Finished, texts: &texts::Texts) -> AiReply {
    match ended {
        Ended::NobodyChosen => AiReply { talk, failure: Some(texts.nobody_chosen.into()), ..AiReply::default() },
        Ended::TooMany => AiReply { talk, failure: Some(texts.too_many.into()), ..AiReply::default() },
        Ended::Done(outcome) => AiReply {
            talk,
            text: outcome.text,
            failure: outcome.trouble.map(|trouble| texts.trouble(&trouble)),
            model,
            tokens_read: outcome.spent.fresh,
            tokens_reused: outcome.spent.reused,
            tokens_written: outcome.spent.written,
        },
    }
}
