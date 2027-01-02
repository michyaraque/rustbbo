use std::path::Path;
use std::rc::Rc;

use platform::clock::Duration;
use plugins::events::EventKind;

use super::audience::Audience;
use super::kept::Loans;
use super::renewal::name_of;
use super::routes::Routes;
use super::running::{Running, Shared};
use super::store::Saved;
use super::manager::shop::{Fit, List};
use super::{Plugins, changes, manager};
use crate::host::Ctx;
use crate::modules::client_demo::rehearsal::TERMINAL;
use crate::modules::game_chat::commands::Added;

const MOST_TOGETHER: Duration = Duration::from_millis(1_300);

pub fn running_named<'r>(running: &'r [Running], plugin: &str) -> Option<&'r Running> {
    running.iter().find(|running| running.about().id == plugin)
}

impl Plugins {
    pub(super) fn index_of(&self, plugin: &str) -> Option<usize> {
        self.running.iter().position(|running| running.about().id == plugin)
    }

    pub(super) fn shared(&self) -> Shared {
        Shared { records: Rc::clone(&self.records), diary: self.workbench.diary().clone(), commands: self.commands.clone() }
    }

    pub(super) fn join(&mut self, ctx: &mut Ctx, index: usize, mut plugin: Running) {
        if self.running.is_empty() {
            self.catch_up(ctx);
        }
        let (id, version) = (plugin.about().id.clone(), plugin.about().version.clone());
        log::info!(target: TERMINAL, "{id} {version} is running");
        self.workbench.is_fixed(&name_of(plugin.path()));
        let keys = self.shelf.at(plugin.path()).map(|installed| installed.shortcuts(self.shelf.record(&id)));
        plugin.bind(keys.unwrap_or_default(), self.shelf.since(&id));
        self.running.insert(index, plugin);
        self.begin(ctx, index);
        if let Some(entered) = self.happenings.entered(ctx.state).filter(|_| self.running[index].hears(EventKind::RoomEntered)) {
            let (_, wishes) = self.running[index].hear(ctx, &entered);
            self.grant(ctx, index, wishes);
        }
    }

    pub(super) fn begin(&mut self, ctx: &mut Ctx, index: usize) {
        let wishes = self.running[index].begin(ctx);
        self.grant(ctx, index, wishes);
    }

    pub(super) fn forget(&mut self, ctx: &mut Ctx, path: &Path) -> Option<Saved> {
        let index = self.running.iter().position(|plugin| plugin.path() == path)?;
        let mut plugin = self.running.remove(index);
        plugin.save(ctx);
        plugin.cover().images().release(&mut ctx.state.assets);
        self.answers.forget(&plugin.about().id);
        self.close_all(ctx, &plugin.about().id);
        self.give_back(ctx, plugin.take_loans());
        Some(plugin.take_saved())
    }

    fn give_back(&self, ctx: &mut Ctx, loans: Loans) {
        loans.give_back(ctx, self.running.iter().filter(|plugin| plugin.is_well()).map(Running::loans));
    }

    pub(super) fn listen(&mut self, ctx: &mut Ctx) {
        let is_bound = self.workbench.is_on() || self.manager.is_binding();
        ctx.bus.guarded = is_bound || self.running.iter().any(Running::is_well);
        self.routes = Routes::of(&self.running);
        self.audience = Audience::of(&self.running);
        ctx.state.text.words.want((0..self.running.len()).any(|index| self.chooses_words(index)));
        self.records.borrow_mut().watch(|permission| self.running.iter().any(|plugin| plugin.needs(permission)));
        self.settle(ctx);
        self.settle_variables(ctx);
        self.commands.set(
            self.running
                .iter()
                .filter(|plugin| plugin.is_well())
                .flat_map(|plugin| plugin.commands().map(|(name, _)| (name.to_lowercase(), plugin.reach().clone()))),
        );
        let commands = self.running.iter().filter(|plugin| plugin.is_well()).flat_map(|plugin| {
            let owner = &plugin.about().id;
            plugin.commands().map(move |(name, help)| Added { name: name.into(), description: help, owner: owner.clone() })
        });
        ctx.state.added_commands = commands.collect();
        self.publish_catalogue(ctx);
        self.publish_actions(ctx);
    }

    pub(super) fn publish_catalogue(&mut self, ctx: &mut Ctx) {
        let ready = matches!(self.shop.list(), List::Ready(_) | List::Closed);
        if !ready {
            ctx.state.plugin_shop = plugins::api::PluginSearch::default();
            return;
        }
        let language = manager::language(ctx.state).tag();
        let offers = self
            .shop
            .offers()
            .iter()
            .filter(|offer| offer.fit == Fit::Fits)
            .map(|offer| {
                let about = &offer.about;
                plugins::api::PluginOffer {
                    id: about.id.clone(),
                    name: about.name_in(language).to_owned(),
                    description: plugin_host::told(&about.description, language).to_owned(),
                    authors: about.authors.clone(),
                    version: about.version.clone(),
                    category: about.category.map(|category| category.name().to_owned()),
                    installed: self.shelf.find(&about.id).is_some(),
                }
            })
            .collect();
        ctx.state.plugin_shop = plugins::api::PluginSearch { ready: true, actions: Vec::new(), offers };
    }

    pub(super) fn publish_actions(&mut self, ctx: &mut Ctx) {
        let mut actions = Vec::new();
        for plugin in self.running.iter().filter(|plugin| plugin.is_well()) {
            for action in plugin.actions() {
                if let Some(described) = crate::modules::client_plugins::plugin_tools::describe_action(plugin, action) {
                    actions.push(described);
                }
            }
        }
        ctx.state.plugin_tools.actions = actions;
    }

    pub(super) fn settle(&self, ctx: &mut Ctx) {
        changes::settle(ctx.state, self.running.iter().filter(|plugin| plugin.is_well()).map(|plugin| &plugin.chat));
    }

    pub(super) fn put_away(&mut self, ctx: &mut Ctx, index: usize) {
        if self.running[index].leaves()
            && let Some(fault) = self.running[index].fault().map(ToString::to_string)
        {
            let id = self.running[index].about().id.clone();
            self.workbench.fail(&id, &fault, ctx.time());
            self.close_all(ctx, &id);
            let loans = self.running[index].take_loans();
            self.give_back(ctx, loans);
            self.listen(ctx);
        }
    }

    pub(super) fn share_time(&mut self, ctx: &mut Ctx) {
        for index in 0..self.running.len() {
            self.put_away(ctx, index);
        }
        let together: Duration = self.running.iter().map(Running::effort).sum();
        if together <= MOST_TOGETHER {
            return;
        }
        let heaviest =
            (0..self.running.len()).filter(|&index| self.running[index].is_well()).max_by_key(|&index| self.running[index].effort());
        if let Some(index) = heaviest {
            self.running[index].tire();
            self.put_away(ctx, index);
        }
    }
}
