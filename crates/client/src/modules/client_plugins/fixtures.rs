use platform::clock::Duration;
use plugins::actions::{Argument, Menu, Place};
use plugins::windows::Page;
use proto::messages::UnitKind;

use super::Plugins;
use super::desk::things::{bot_of, furni_of, pet_of};
use super::interface::{Seat, View};
use super::manager::InBar;
use super::people::{self, user_of};
use super::running::Running;
use super::window::Embedded;
use crate::additions::{AddedTab, AdditionUse, FriendMenu, MenuEntry, MenuOwner, ToolbarAddition, WantedEntries};
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, State};

const TAB_WIDTH: i32 = 458;
const ACTION_BITS: u32 = 16;
const MOST_FOLLOWING: Duration = Duration::from_millis(200);

#[derive(Default)]
pub struct OpenMenu {
    given: Option<Argument>,
    entries: Vec<(String, usize)>,
}

pub(super) struct Spot {
    pub plugin: usize,
    pub action: usize,
    pub place: usize,
}

fn number(plugin: usize, action: usize) -> u32 {
    (plugin as u32) << ACTION_BITS | action as u32
}

fn numbered(id: u32) -> (usize, usize) {
    ((id >> ACTION_BITS) as usize, (id & ((1 << ACTION_BITS) - 1)) as usize)
}

fn menu_of(state: &State, target: Target) -> Option<(Menu, MenuOwner, Argument)> {
    match target {
        Target::Furni(id) => Some((Menu::Furni, MenuOwner::Furni(id), Argument::Furni(furni_of(state, id.into())?))),
        Target::Unit(index) => {
            let owner = MenuOwner::Unit(index);
            Some(match state.units.get(index)?.info.kind {
                UnitKind::User => {
                    let user = user_of(state, index)?;
                    (if user.is_me { Menu::Me } else { Menu::User }, owner, Argument::User(user))
                }
                UnitKind::Pet => (Menu::Pet, owner, Argument::Pet(pet_of(state, index)?)),
                _ => (Menu::Bot, owner, Argument::Bot(bot_of(state, index)?)),
            })
        }
        Target::WallItem(_) => None,
    }
}

fn cut(state: &mut State, entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let Some(boot) = state.boot.clone() else { return entries };
    entries.into_iter().map(|entry| entry.cut(&boot.content.ui, &mut state.text)).collect()
}

impl Plugins {
    pub(super) fn spots(&self, is_wanted: impl Fn(&Place) -> bool) -> Vec<Spot> {
        let mut spots = Vec::new();
        for (plugin, running) in self.running.iter().enumerate() {
            let places = running.places().filter(|(_, _, place)| is_wanted(place));
            spots.extend(places.map(|(action, place, _)| Spot { plugin, action, place }));
        }
        spots
    }

    pub(super) fn place_at(&self, spot: &Spot) -> Option<Place> {
        self.running[spot.plugin].action(spot.action)?.places.get(spot.place).cloned()
    }

    pub(super) fn settle_fixtures(&mut self, ctx: &mut Ctx) {
        self.settle_icons(ctx);
        self.settle_tabs(ctx);
        self.settle_panels(ctx);
        self.settle_overlays(ctx);
    }

    fn in_bar(&self, plugin: usize) -> Option<InBar> {
        let plugin = &self.running[plugin];
        self.shelf.in_bar(&plugin.about().id, plugin.actions()).filter(|_| plugin.is_well())
    }

    fn settle_icons(&mut self, ctx: &mut Ctx) {
        let mut icons = Vec::new();
        for plugin in 0..self.running.len() {
            match self.in_bar(plugin) {
                Some(InBar::ItsIcons) => self.offer_icons(ctx, plugin, &mut icons),
                Some(InBar::Opener(action)) => {
                    let is_active = self.interface.is_shown(&self.running[plugin].about().id, action);
                    let cover = self.running[plugin].cover();
                    let (image, tip) = (cover.images().bar_key().to_owned(), cover.name().to_owned());
                    icons.push(ToolbarAddition { id: number(plugin, action), image, tip, count: 0, is_active });
                }
                None => {}
            }
        }
        ctx.state.additions.toolbar.set(icons);
    }

    fn offer_icons(&mut self, ctx: &mut Ctx, index: usize, icons: &mut Vec<ToolbarAddition>) {
        for spot in self.spots(|place| matches!(place, Place::Toolbar { .. })).into_iter().filter(|spot| spot.plugin == index) {
            let Some(Place::Toolbar { icon, tip }) = self.place_at(&spot) else { continue };
            let plugin = &mut self.running[index];
            let offer = plugin.offer(ctx, spot.action, spot.place, Argument::Nothing);
            if let Some(image) = plugin.cover().images().key(icon.file()).filter(|_| offer.is_shown) {
                let (image, tip) = (image.to_owned(), plugin.cover().phrases().say(&tip));
                icons.push(ToolbarAddition { id: number(index, spot.action), image, tip, count: offer.count, is_active: offer.is_active });
            }
        }
    }

    pub(super) fn keep_icons(&self, ctx: &mut Ctx) {
        self.keep_friend_bar_icons(ctx);
        self.keep_menu_icons(ctx);
        for index in 0..ctx.state.additions.toolbar.icons().len() {
            let (plugin, action) = numbered(ctx.state.additions.toolbar.icons()[index].id);
            let Some(plugin) = self.running.get(plugin) else { continue };
            let (images, package) = (plugin.cover().images(), plugin.cover().package());
            let places = plugin.action(action).map(|action| action.places.iter()).into_iter().flatten();
            let mut own = places.filter_map(|place| if let Place::Toolbar { icon, .. } = place { Some(icon) } else { None }).peekable();
            if own.peek().is_none() {
                images.keep_in_bar(&mut ctx.state.assets, package);
            }
            own.for_each(|icon| _ = images.texture(&mut ctx.state.assets, package, icon.file()));
        }
    }

    fn keep_menu_icons(&self, ctx: &mut Ctx) {
        for (plugin, action) in [&self.menu, &self.friend_menu, &self.friend_card].into_iter().flat_map(|menu| &menu.entries) {
            let Some(plugin) = self.index_of(plugin).map(|index| &self.running[index]) else { continue };
            for icon in plugin.action(*action).iter().flat_map(|action| action.places.iter()).filter_map(|place| place.in_menu()?.icon) {
                plugin.cover().images().texture(&mut ctx.state.assets, plugin.cover().package(), icon.file());
            }
        }
    }

    fn settle_tabs(&mut self, ctx: &mut Ctx) {
        let mut tabs = Vec::new();
        for spot in self.spots(|place| matches!(place, Place::Tab { at: Page::Settings, .. })) {
            let Some(Place::Tab { label, .. }) = self.place_at(&spot) else { continue };
            let plugin = &mut self.running[spot.plugin];
            if plugin.offer(ctx, spot.action, spot.place, Argument::Nothing).is_shown {
                let title = plugin.cover().phrases().say(&label);
                tabs.push(AddedTab { id: number(spot.plugin, spot.action), title, ..AddedTab::default() });
            }
        }
        ctx.state.additions.settings.set(tabs);
        self.turn_tab(ctx);
    }

    pub(super) fn turn_tab(&mut self, ctx: &mut Ctx) {
        let wanted = ctx.state.additions.settings.shown().map(|tab| numbered(tab.id));
        let current = self.interface.tab.as_ref().and_then(|tab| Some((self.index_of(&tab.plugin)?, tab.action)));
        if wanted != current {
            if let Some(tab) = self.interface.tab.take() {
                tab.leave(ctx);
            }
            self.interface.tab =
                wanted.map(|(plugin, action)| Embedded::new(self.running[plugin].cover(), action, Argument::Nothing, TAB_WIDTH));
        }
        self.redraw(ctx, View::Inside(Seat::SettingsTab));
    }

    pub(super) fn draws_over(&self) -> bool {
        self.running.iter().flat_map(Running::places).any(|(_, _, place)| matches!(place, Place::Overlay))
    }

    fn settle_overlays(&mut self, ctx: &mut Ctx) {
        self.draw_over(ctx, |_| true);
    }

    pub(super) fn follow_sight(&mut self, ctx: &mut Ctx) {
        self.draw_over(ctx, |plugin| plugin.effort().lately() < MOST_FOLLOWING);
    }

    fn draw_over(&mut self, ctx: &mut Ctx, is_drawn: impl Fn(&Running) -> bool) {
        for spot in self.spots(|place| matches!(place, Place::Overlay)) {
            let is_in_a_room = ctx.state.room.is_some();
            if is_in_a_room && (!is_drawn(&self.running[spot.plugin]) || self.running[spot.plugin].effort().rests()) {
                continue;
            }
            let plugin = &mut self.running[spot.plugin];
            let is_shown = is_in_a_room && plugin.offer(ctx, spot.action, spot.place, Argument::Nothing).is_shown;
            let marks = if is_shown { plugin.overlay(ctx, spot.action) } else { Some(Vec::new()) };
            if let Some(marks) = marks {
                self.overlays.set(&self.running[spot.plugin].about().id, spot.action, marks);
            }
        }
        self.overlays.paint_floor(&mut ctx.state.dressing.painted_floor);
    }

    fn offer_menu(&mut self, ctx: &mut Ctx, target: Option<Target>) {
        self.menu = OpenMenu::default();
        ctx.state.additions.menu.clear();
        let Some((menu, owner, given)) = target.and_then(|target| menu_of(ctx.state, target)) else { return };
        if let Some((open, entries)) = self.offered(ctx, menu, given, WantedEntries::All) {
            self.menu = open;
            let entries = cut(ctx.state, entries);
            ctx.state.additions.menu.set(owner, entries);
            ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
        }
    }

    fn offer_friend_menu(&mut self, ctx: &mut Ctx, asked: FriendMenu) {
        self.friend_menu = OpenMenu::default();
        ctx.state.additions.friend_menu.clear();
        if let Some((open, entries)) = self.offered_on_friend(ctx, asked.friend, asked.entries) {
            let owner = MenuOwner::Friend(asked.friend);
            self.friend_menu = open;
            let entries = cut(ctx.state, entries);
            ctx.state.additions.friend_menu.set(owner, entries);
            ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
        }
    }

    fn offer_friend_card(&mut self, ctx: &mut Ctx, id: i32) {
        self.friend_card = OpenMenu::default();
        ctx.state.additions.friend_card.clear();
        if let Some((open, entries)) = self.offered_on_friend(ctx, id, WantedEntries::WithIcon) {
            let owner = MenuOwner::FriendCard(id);
            self.friend_card = open;
            ctx.state.additions.friend_card.set(owner, entries);
            ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
        }
    }

    fn offered_on_friend(&mut self, ctx: &mut Ctx, id: i32, wanted: WantedEntries) -> Option<(OpenMenu, Vec<MenuEntry>)> {
        let given = ctx.state.friends.get(&id).map(|friend| Argument::Friend(people::friend(friend)))?;
        self.offered(ctx, Menu::Friend, given, wanted)
    }

    fn offered(&mut self, ctx: &mut Ctx, menu: Menu, given: Argument, wanted: WantedEntries) -> Option<(OpenMenu, Vec<MenuEntry>)> {
        let (mut places, mut entries) = (Vec::new(), Vec::new());
        let is_wanted = |place: &Place| place.in_menu().is_some_and(|entry| entry.at == menu && wanted.has(entry.icon.is_some()));
        for spot in self.spots(is_wanted) {
            let Some(place) = self.place_at(&spot) else { continue };
            let Some(entry) = place.in_menu() else { continue };
            let plugin = &mut self.running[spot.plugin];
            if plugin.offer(ctx, spot.action, spot.place, given.clone()).is_shown {
                let icon = entry.icon.and_then(|icon| plugin.cover().images().key(icon.file())).map(str::to_owned);
                entries.push(MenuEntry { label: plugin.cover().phrases().say(entry.label), icon });
                places.push((plugin.about().id.clone(), spot.action));
            }
        }
        if entries.is_empty() {
            return None;
        }
        Some((OpenMenu { given: Some(given), entries: places }, entries))
    }

    fn choose(&mut self, ctx: &mut Ctx, menu: &OpenMenu, entry: usize) {
        let Some(((plugin, action), given)) = menu.entries.get(entry).cloned().zip(menu.given.clone()) else { return };
        if let Some(index) = self.index_of(&plugin) {
            self.act(ctx, index, action, given);
        }
    }

    pub(super) fn follow_additions(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Selected(target) => self.offer_menu(ctx, *target),
            Event::Addition(addition) => self.use_addition(ctx, addition),
            _ => {}
        }
    }

    fn use_addition(&mut self, ctx: &mut Ctx, addition: &AdditionUse) {
        match addition {
            AdditionUse::Icon(id) => {
                let (plugin, action) = numbered(*id);
                if plugin < self.running.len() {
                    self.act(ctx, plugin, action, Argument::Nothing);
                }
            }
            AdditionUse::MenuChanged(_) => {}
            AdditionUse::MenuEntry(entry) => {
                let menu = std::mem::take(&mut self.menu);
                self.choose(ctx, &menu, *entry);
                self.menu = menu;
            }
            AdditionUse::FriendMenuAsked(asked) => self.offer_friend_menu(ctx, *asked),
            AdditionUse::FriendCardAsked(friend) => self.offer_friend_card(ctx, *friend),
            AdditionUse::FriendEntry(entry) => {
                let menu = std::mem::take(&mut self.friend_menu);
                self.choose(ctx, &menu, *entry);
            }
            AdditionUse::FriendCardEntry(entry) => {
                let menu = std::mem::take(&mut self.friend_card);
                self.choose(ctx, &menu, *entry);
            }
            AdditionUse::FriendBarClicked(tab) => self.click_friend_bar(ctx, *tab),
            AdditionUse::TabTurned => self.turn_tab(ctx),
            AdditionUse::Pressed { name, at, x } => {
                let outcome = self.interface.tab.as_mut().and_then(|tab| tab.press(ctx, name, *at, *x));
                if let Some(outcome) = outcome {
                    self.react(ctx, View::Inside(Seat::SettingsTab), outcome);
                }
            }
            AdditionUse::Clicked { name, at } => {
                let outcome = self.interface.tab.as_mut().and_then(|tab| tab.click(ctx, name, *at));
                if let Some(outcome) = outcome {
                    self.react(ctx, View::Inside(Seat::SettingsTab), outcome);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_remembers_its_plugin_and_its_action() {
        for (plugin, action) in [(0, 0), (3, 41), (200, 65_535)] {
            assert_eq!(numbered(number(plugin, action)), (plugin, action));
        }
    }
}
