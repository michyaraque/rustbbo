use plugins::api::{AiHost, AiModel, AiProgress, Talk};

use super::Desk;
use crate::assistant::{Chosen, LINK, texts};
use crate::host::Event;
use crate::modules::client_plugins::manager::name_of;

impl AiHost for Desk<'_, '_> {
    fn is_ready(&mut self) -> bool {
        self.ctx.state.assistant.is_ready(&self.package.about.id)
    }

    fn choose(&mut self) {
        if self.kept.allowance.may_interrupt(self.ctx.time()) {
            self.ctx.emit(Event::ClientLink(format!("{LINK}/{}/{}", self.package.about.id, name_of(self.ctx.state, &self.package.about))));
        }
    }

    fn say(&mut self, talk: &Talk) {
        let plugin = self.package.about.id.clone();
        let nested = self.kept.shared_depth > 0;
        let pending = !nested
            && crate::modules::client_plugins::shared::owners(&self.ctx.state.shared_tools, &plugin)
                .into_iter()
                .any(|owner| !self.ctx.state.assistant.allows_share(&plugin, &owner));
        if pending {
            self.wishes.push(crate::modules::client_plugins::desk::Wish::Share { talk: Box::new(talk.clone()) });
            return;
        }
        let mut talk = talk.clone();
        if !nested {
            crate::modules::client_plugins::shared::attach(&mut talk, &plugin, &self.ctx.state.shared_tools, |owner| {
                self.ctx.state.assistant.allows_share(&plugin, owner)
            });
        }
        let now = self.ctx.time();
        self.kept.talks.say(&talk, self.ctx.state.assistant.chosen(&plugin, talk.model.as_deref()), now);
    }

    fn let_act(&mut self, talk: &str) {
        self.kept.talks.let_act(talk);
    }

    fn stop(&mut self, talk: &str) {
        self.kept.talks.stop(talk);
    }

    fn forget(&mut self, talk: &str) {
        self.kept.talks.forget(talk);
    }

    fn is_thinking(&mut self, talk: &str) -> bool {
        self.kept.talks.is_thinking(talk)
    }

    fn models(&mut self) -> Vec<AiModel> {
        let texts = texts::of(self.ctx.state);
        let accounts = self.ctx.state.assistant.accounts().signed();
        let named = |service: &str, name: &String| AiModel { name: name.clone(), service: service.to_owned() };
        accounts.flat_map(|account| account.models.iter().map(move |name| named(account.service.name(texts), name))).collect()
    }

    fn model(&mut self) -> Option<AiModel> {
        let texts = texts::of(self.ctx.state);
        match self.ctx.state.assistant.chosen(&self.package.about.id, None)? {
            Chosen::Model { service, model, .. } => Some(AiModel { name: model.name, service: service.name(texts).to_owned() }),
            Chosen::Rehearsal => None,
        }
    }

    fn progress(&mut self, talk: &str) -> Option<AiProgress> {
        let now = self.kept.talks.progress_of(talk)?;
        Some(AiProgress { step: now.step, note: now.note, tool: now.progress, tokens: now.spent.new_ones() })
    }
}
