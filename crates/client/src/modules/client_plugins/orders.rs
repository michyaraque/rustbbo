use std::path::{Path, PathBuf};

use plugin_host::Fault;
use plugins::actions::Argument;
use plugins::keys::Shortcut;

use super::disk;
use super::manager::handed::Handed;
use super::manager::record::Wants;
use super::manager::shelf::{Condition, Installed, Trouble, Trust};
use super::manager::shop::{Fetched, News, Problem};
use super::manager::{self, Answer, Order, Shown, Summary};
use super::opened::{Opened, Unopened};
use super::renewal::name_of;
use super::running::Running;
use super::store::{self, Saved};
use super::{LOOK_AGAIN, Plugins};
use crate::additions::{CATALOGUE_LINK, PLUGINS_LINK};
use crate::engine::keybinds;
use crate::host::{Ctx, Event};

const MEASURE: f64 = 2.0;
const MOST_KEYS: usize = 3;

impl Plugins {
    pub(super) fn arrive(&mut self, ctx: &mut Ctx, path: &Path, plugin: Result<Opened, Unopened>, saved: Saved) {
        let Opened { package, machine, lie } = match plugin {
            Ok(opened) => opened,
            Err(why) => {
                self.workbench.fail(&name_of(path), &why.to_string(), ctx.time());
                self.shelf.arrive(path.into(), Err(Trouble::from(&why)));
                return;
            }
        };
        let id = package.about.id.clone();
        let condition = self.shelf.arrive(path.into(), Ok(Summary::of(&package, &machine, manager::language(ctx.state).tag())));
        if condition == Condition::Unusable(Trouble::Repeated) {
            return log::warn!("plugin {}: another file is the plugin {id} too", path.display());
        }
        self.workbench.show_lie(&name_of(path), lie.as_ref());
        let icon = package.about.icon.as_deref().and_then(|icon| package.image(icon));
        self.manager.show_icon(ctx.state, &id, icon);
        if condition != Condition::On {
            return;
        }
        let plugin = Running::start(
            machine,
            path.into(),
            package,
            manager::language(ctx.state).tag(),
            self.shared(),
            (saved, self.files.disk().clone()),
        );
        self.join(ctx, self.running.len(), plugin);
    }

    pub(super) fn leave(&mut self, ctx: &mut Ctx, path: &Path) -> Option<Saved> {
        let saved = self.forget(ctx, path);
        for twin in self.shelf.leave(path) {
            self.files.read_again(twin);
        }
        saved
    }

    fn reload(&mut self, id: &str) {
        if let Some(installed) = self.shelf.find(id) {
            self.files.read_again(installed.path.clone());
        }
    }

    pub(super) fn look_at_folder(&mut self, ctx: &Ctx, now: f64) {
        let is_focused = ctx.state.screen.focused;
        let is_back = is_focused && !std::mem::replace(&mut self.was_focused, is_focused);
        let is_watching = self.shelf.is_for_developers() || self.manager.is_open();
        if is_back || (is_watching && now >= self.looked) {
            self.looked = now + self.workbench.patience(LOOK_AGAIN);
            self.files.look();
        }
    }

    pub(super) fn follow_files(&mut self, ctx: &mut Ctx) {
        let mut has_changed = false;
        while let Some(news) = self.files.news() {
            match news {
                disk::News::Gone(path) => {
                    self.leave(ctx, &path);
                    self.workbench.is_fixed(&name_of(&path));
                    self.workbench.show_lie(&name_of(&path), None);
                    has_changed = true;
                }
                disk::News::Arrived(plugin) => {
                    let disk::Arrival { path, plugin, saved } = *plugin;
                    let about = plugin.as_ref().ok().map(|opened| &opened.package.about);
                    let read = about.map(|about| (about.id.clone(), about.version.clone()));
                    if self.shelf.trust() == Trust::Given && self.running.iter().any(|plugin| plugin.path() == path) {
                        self.renew(ctx, &path, plugin);
                    } else {
                        let newest = self.leave(ctx, &path);
                        self.arrive(ctx, &path, plugin, newest.unwrap_or(saved));
                    }
                    if let Some((id, version)) = read
                        && let Some(summary) = self.shelf.find(&id).and_then(|installed| installed.summary.as_ref())
                        && summary.about.version == version
                    {
                        self.manager.arrived(ctx, &summary.about);
                    }
                    has_changed = true;
                }
                disk::News::Looked { sizes, mistakes } => {
                    self.manager.stop_expecting();
                    if self.shelf.weigh(&sizes) {
                        self.manager.outdate();
                    }
                    self.workbench.show_mistakes(mistakes);
                }
                disk::News::Placed { fetched, result } => self.placed(&fetched, result),
                disk::News::Handed(Ok(handed)) => self.offer(ctx, *handed),
                disk::News::Handed(Err(useless)) => manager::tell_useless(ctx, useless),
                disk::News::Deleted { path, result } => self.deleted(ctx, &path, result),
            }
        }
        if has_changed {
            self.tell_lost_keys(ctx);
            self.listen(ctx);
            self.manager.outdate();
        }
    }

    fn tell_lost_keys(&mut self, ctx: &mut Ctx) {
        for plugin in &self.running {
            let about = plugin.about();
            let Some(installed) = self.shelf.find(&about.id) else { continue };
            let bounds = installed.shortcuts(self.shelf.record(&about.id));
            let shortcuts = &ctx.state.options.shortcuts;
            let lost = bounds.iter().filter(|bound| self.shelf.holder(shortcuts, &about.id, bound).is_some());
            let lost: Vec<String> = lost.map(|bound| manager::shown(bound.shortcut)).collect();
            let more = if lost.len() > MOST_KEYS { "…" } else { "" };
            let keys = format!("{}{more}", lost[..lost.len().min(MOST_KEYS)].join(", "));
            let is_news = self.shelf.records.plugins.get_mut(&about.id).is_some_and(|record| record.loses(lost));
            let holder = bounds.iter().find_map(|bound| self.shelf.holder(shortcuts, &about.id, bound));
            if let Some(holder) = holder.filter(|_| is_news) {
                manager::tell_lost_keys(ctx, about, holder, &keys);
            }
        }
    }

    fn offer(&mut self, ctx: &mut Ctx, handed: Handed) {
        let shown = Shown { shelf: &self.shelf, shop: &self.shop, running: &self.running };
        let order = self.manager.offer(ctx, shown, &handed.summary);
        self.let_go();
        self.handed = Some(handed);
        if let Some(order) = order {
            self.obey(ctx, order);
        }
    }

    pub(super) fn let_go(&mut self) {
        if let Some(handed) = self.handed.take() {
            self.files.discard(handed.file);
        }
    }

    pub(super) fn follow_developer(&mut self, ctx: &mut Ctx) {
        let is_for_developers = self.shelf.is_for_developers();
        ctx.state.additions.is_for_developers = is_for_developers;
        if is_for_developers {
            self.workbench.turn_on(ctx)
        } else {
            self.workbench.turn_off(ctx)
        }
        self.listen(ctx);
    }

    fn fetch(&mut self, id: &str, wants: &Wants) {
        self.manager.tell_problem(id, None);
        let is_the_same = self.shop.offer(id).is_some_and(|offer| offer.wants() == *wants);
        if let Some(folder) = self.folder.as_deref().filter(|_| is_the_same) {
            self.shop.fetch(id, folder);
        }
    }

    pub(super) fn obey(&mut self, ctx: &mut Ctx, order: Order) {
        match order {
            Order::TurnOn(id) => {
                self.shelf.turn_on(&id);
                self.reload(&id);
            }
            Order::TurnOff(id) => {
                self.shelf.turn_off(&id);
                if let Some(path) = self.shelf.find(&id).map(|installed| installed.path.clone()) {
                    self.forget(ctx, &path);
                }
                self.listen(ctx);
            }
            Order::MoveToBar(id) => {
                self.shelf.move_to_bar(&id);
                self.interface.outdate();
            }
            Order::Accept { id, wants } => {
                if let Some(path) = self.shelf.find(&id).map(|installed| installed.path.clone()) {
                    self.shelf.accept(&id, &wants, &path);
                }
                self.reload(&id);
            }
            Order::StartAgain(id) => self.reload(&id),
            Order::Remove(id) => self.remove(ctx, &id),
            Order::StopAssistant(id) => {
                self.stop_assistant(&id);
            }
            Order::ForgetTalks(id) => self.forget_talks(&id),
            Order::Discard(path) => self.files.delete(path),
            Order::Rebind { id, slot, shortcut } => {
                self.shelf.rebind(&id, &slot, shortcut);
                for plugin in &mut self.running {
                    let id = plugin.about().id.clone();
                    if let Some(installed) = self.shelf.find(&id) {
                        plugin.bind(installed.shortcuts(self.shelf.record(&id)), self.shelf.since(&id));
                    }
                }
                self.tell_lost_keys(ctx);
            }
            Order::Run { id, action } => {
                if let Some(index) = self.index_of(&id) {
                    self.act(ctx, index, action, Argument::Nothing);
                }
            }
            Order::Install { id, wants } => self.fetch(&id, &wants),
            Order::InstallAll(every) => every.iter().for_each(|(id, wants)| self.fetch(id, wants)),
            Order::Add(answer) => match (self.handed.take(), answer) {
                (Some(handed), Answer::Yes) => self.install(handed.file),
                (Some(handed), Answer::No) => self.files.discard(handed.file),
                (None, _) => {}
            },
            Order::Visit { name, address } => self.visit(ctx, &name, address),
            Order::Look => self.shop.look(&mut self.shelf.records),
            Order::LookDaily => self.shelf.records.looks_daily = !self.shelf.records.looks_daily,
            Order::OpenFolder => self.files.show(),
            Order::AddFile => platform::handed::ask(),
            Order::Develop => {
                self.shelf.records.is_developer = !self.shelf.records.is_developer;
                self.follow_developer(ctx);
                self.manager.rebuild(ctx, &self.shelf);
            }
            Order::Workbench => self.workbench.toggle(ctx),
        }
        self.shelf.store(self.files.disk());
        self.manager.outdate();
    }

    pub(super) fn bind(&mut self, ctx: &mut Ctx, key: keybinds::Key, shortcut: Option<Shortcut>) {
        let chosen = match key {
            keybinds::Key::Escape => None,
            keybinds::Key::Ctrl | keybinds::Key::Alt | keybinds::Key::Shift => return,
            _ if shortcut.is_none() => return,
            _ => shortcut,
        };
        if let Some(order) = self.manager.take_key(chosen) {
            self.obey(ctx, order);
        }
        self.listen(ctx);
    }

    pub(super) fn follow_manager(&mut self, ctx: &mut Ctx, event: &Event) {
        if self.touches_own_settings(ctx, event) {
            return;
        }
        let shown = Shown { shelf: &self.shelf, shop: &self.shop, running: &self.running };
        let is_wanted = |link: &str| link == PLUGINS_LINK || (link == CATALOGUE_LINK && !self.shelf.is_for_developers());
        if matches!(event, Event::ClientLink(link) if is_wanted(link)) {
            if let Some(order) = self.manager.open(ctx, shown) {
                self.obey(ctx, order);
            }
            return;
        }
        if let Event::ClientLink(link) = event
            && let Some(id) = link.strip_prefix(PLUGINS_LINK).and_then(|rest| rest.strip_prefix('/'))
        {
            if let Some(order) = self.manager.open_at(ctx, shown, id) {
                self.obey(ctx, order);
            }
            return;
        }
        let was_binding = self.manager.is_binding();
        if let Some(order) = self.manager.event(ctx, shown, event) {
            self.obey(ctx, order);
        }
        if self.manager.is_binding() != was_binding {
            self.listen(ctx);
        }
    }

    fn remove(&mut self, ctx: &mut Ctx, id: &str) {
        let Some(installed) = self.shelf.find(id).filter(|installed| !installed.is_folder()) else { return };
        let path = installed.path.clone();
        self.forget(ctx, &path);
        self.listen(ctx);
        self.files.delete(path);
    }

    fn deleted(&mut self, ctx: &mut Ctx, path: &Path, result: std::io::Result<()>) {
        if self.shelf.at(path).is_some_and(Installed::is_useless) {
            match result {
                Ok(()) => drop(self.leave(ctx, path)),
                Err(e) => log::warn!("{} is not removed: {e}", path.display()),
            }
            return self.manager.outdate();
        }
        let Some(id) = self.shelf.at(path).and_then(|installed| installed.id()).map(str::to_owned) else { return };
        if let Err(e) = result {
            log::warn!("plugin {id} is not removed: {e}");
            self.manager.tell_problem(&id, Some(Problem::Files));
            return self.reload(&id);
        }
        self.leave(ctx, path);
        self.shelf.forget(&id);
        self.shelf.store(self.files.disk());
        self.manager.forget(ctx, &id);
        self.manager.show_offers(ctx.state, &self.shelf, self.shop.offers());
    }

    fn target(&self, id: &str) -> Option<PathBuf> {
        if let Some(installed) = self.shelf.find(id) {
            return (!installed.is_folder()).then(|| installed.path.clone());
        }
        let path = store::packed(self.folder.as_deref()?, id);
        let is_of_another = self.shelf.at(&path).is_some_and(|installed| installed.id().is_some());
        (!is_of_another).then_some(path)
    }

    fn install(&mut self, fetched: Fetched) {
        match self.target(&fetched.id) {
            Some(path) => self.files.place(fetched, path),
            None => {
                self.manager.tell_problem(&fetched.id, Some(Problem::Files));
                self.files.discard(fetched);
            }
        }
    }

    fn placed(&mut self, fetched: &Fetched, result: Result<(), Problem>) {
        let id = &fetched.id;
        if let Err(problem) = result {
            return self.manager.tell_problem(id, Some(problem));
        }
        if self.shelf.find(id).is_some() {
            self.manager.renew(id);
        } else {
            self.manager.expect(id);
        }
        let was_off = self.shelf.record(id).is_some_and(|record| !record.on);
        if let Some(path) = self.target(id) {
            self.shelf.accept(id, &fetched.wants, &path);
        }
        if was_off {
            self.shelf.turn_off(id);
        }
        self.shelf.store(self.files.disk());
    }

    pub(super) fn follow_shop(&mut self, ctx: &mut Ctx) {
        while let Some(news) = self.shop.poll(&mut self.shelf.records) {
            match news {
                News::Listed => {
                    self.manager.show_offers(ctx.state, &self.shelf, self.shop.offers());
                    if !self.manager.is_open() {
                        manager::announce(ctx, &self.shelf, &self.shop);
                    }
                }
                News::Arrived(fetched) => self.install(fetched),
                News::Lost { id, problem } => self.manager.tell_problem(&id, Some(problem)),
            }
            self.shelf.store(self.files.disk());
            self.manager.outdate();
        }
    }

    fn revive_once(&mut self) {
        if self.shelf.is_for_developers() {
            return;
        }
        for index in 0..self.running.len() {
            let plugin = &mut self.running[index];
            if !matches!(plugin.fault(), Some(Fault::TooSlow(_))) || plugin.is_reviving() || self.revived.contains(&plugin.about().id) {
                continue;
            }
            plugin.revive();
            let id = plugin.about().id.clone();
            log::warn!("plugin {id} does not end: it is started again, once");
            self.reload(&id);
            self.revived.insert(id);
        }
    }

    pub(super) fn measure(&mut self, ctx: &mut Ctx, now: f64) {
        self.frames += 1;
        self.revive_once();
        for plugin in self.running.iter().filter(|plugin| !plugin.is_reviving()) {
            if let Some(fault) = plugin.fault()
                && self.shelf.find(&plugin.about().id).is_some_and(|installed| installed.trouble.is_none())
            {
                self.shelf.pause(&plugin.about().id, Some(Trouble::from(fault)));
                self.manager.outdate();
                if !self.shelf.is_for_developers() {
                    manager::tell_stopped(ctx, plugin.about());
                }
            }
        }
        if now - self.measured >= MEASURE {
            let frames = std::mem::take(&mut self.frames);
            self.measured = now;
            for plugin in &mut self.running {
                plugin.measure(frames);
            }
        }
    }
}
