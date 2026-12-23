use plugins::actions::{Argument, Menu, Panel, Place};
use plugins::windows::Page;
use proto::messages::UnitKind;
use ui::skin::Rect;

use super::Plugins;
use super::desk::things::{bot_of, furni_of, pet_of};
use super::interface::{Seat, View};
use super::people::{self, user_of};
use super::running::Running;
use super::window::{Embedded, PluginWindow};
use super::workbench::hand;
use crate::additions::{AddedTab, AdditionUse, MenuOwner, ToolbarAddition, menu_label};
use crate::engine::extensions::{Extension, Extensions};
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, State};

const TAB_WIDTH: i32 = 458;
const CARD_GAP: i32 = 4;
const ACTION_BITS: u32 = 16;

/// The entries of the menu that is open and who put each one.
#[derive(Default)]
pub struct OpenMenu {
    given: Option<Argument>,
    entries: Vec<(String, usize)>,
}

/// Something of a plugin that is always in its place while its condition is true.
struct Spot {
    plugin: usize,
    action: usize,
    place: usize,
}

struct Wanted {
    spot: Spot,
    at: Panel,
    title: String,
    given: Argument,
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

fn panel_given(state: &State, at: Panel) -> Option<Argument> {
    match (at, state.selected) {
        (Panel::Side, _) => Some(Argument::Nothing),
        (Panel::User, Some(Target::Unit(index))) => user_of(state, index).map(Argument::User),
        (Panel::Furni, Some(Target::Furni(id))) => furni_of(state, id.into()).map(Argument::Furni),
        _ => None,
    }
}

impl Plugins {
    fn spots(&self, is_wanted: impl Fn(&Place) -> bool) -> Vec<Spot> {
        let mut spots = Vec::new();
        for (plugin, running) in self.running.iter().enumerate() {
            let places = running.places().filter(|(_, _, place)| is_wanted(place));
            spots.extend(places.map(|(action, place, _)| Spot { plugin, action, place }));
        }
        spots
    }

    fn place_at(&self, spot: &Spot) -> Option<Place> {
        self.running[spot.plugin].action(spot.action)?.places.get(spot.place).cloned()
    }

    /// Puts every icon, page and panel in its place, or takes it away when its condition is false.
    pub(super) fn settle_fixtures(&mut self, ctx: &mut Ctx) {
        self.settle_icons(ctx);
        self.settle_tabs(ctx);
        self.settle_panels(ctx);
        self.settle_overlays(ctx);
    }

    fn settle_icons(&mut self, ctx: &mut Ctx) {
        let mut icons = Vec::new();
        for spot in self.spots(|place| matches!(place, Place::Toolbar { .. })) {
            let Some(Place::Toolbar { icon, tip }) = self.place_at(&spot) else { continue };
            let plugin = &mut self.running[spot.plugin];
            let offer = plugin.offer(ctx, spot.action, spot.place, Argument::Nothing);
            if let Some(image) = plugin.cover().images().key(icon.file()).filter(|_| offer.is_shown) {
                let (image, tip) = (image.to_owned(), plugin.cover().phrases().say(&tip));
                icons.push(ToolbarAddition {
                    id: number(spot.plugin, spot.action),
                    image,
                    tip,
                    count: offer.count,
                    is_active: offer.is_active,
                });
            }
        }
        ctx.state.additions.toolbar.set(icons);
    }

    /// Keeps in memory the icons of the bottom bar, which the client draws by itself.
    pub(super) fn keep_icons(&self, ctx: &mut Ctx) {
        for index in 0..ctx.state.additions.toolbar.icons().len() {
            let (plugin, action) = numbered(ctx.state.additions.toolbar.icons()[index].id);
            let Some(plugin) = self.running.get(plugin) else { continue };
            for place in plugin.action(action).iter().flat_map(|action| action.places.iter()) {
                if let Place::Toolbar { icon, .. } = place {
                    plugin.cover().images().texture(&mut ctx.state.assets, plugin.cover().package(), icon.file());
                }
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

    /// Follows the page that is open in the window of the client.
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
        self.touch(ctx, View::Inside(Seat::SettingsTab), None);
    }

    /// The panels of the plugins, by the name of their method.
    pub(super) fn panels(&self) -> impl Iterator<Item = (&str, Panel)> {
        let actions = self.running.iter().flat_map(Running::actions);
        actions.flat_map(|action| {
            action
                .places
                .iter()
                .filter_map(|place| if let Place::Panel { at, .. } = place { Some((action.name.as_ref(), *at)) } else { None })
        })
    }

    /// Selects somebody or something of the room, so that a panel has what to be about. It says whether there is a panel with this
    /// name.
    pub(super) fn select_for_panel(&self, ctx: &mut Ctx, name: &str) -> bool {
        let Some((_, at)) = self.panels().find(|(known, _)| name.is_empty() || *known == name) else { return false };
        let state = &*ctx.state;
        let others = state.units.map.keys().filter(|&&index| user_of(state, index).is_some_and(|user| !user.is_me));
        let target = match at {
            _ if state.selected.is_some() => None,
            Panel::User => others.min().map(|&index| Target::Unit(index)),
            Panel::Furni => state.furni.floor.keys().min().map(|&id| Target::Furni(id)),
            _ => None,
        };
        if let Some(target) = target {
            hand::select(ctx, target);
        }
        true
    }

    fn wanted_panels(&mut self, ctx: &mut Ctx) -> Vec<Wanted> {
        let mut wanted = Vec::new();
        if ctx.state.room.is_none() {
            return wanted;
        }
        for spot in self.spots(|place| matches!(place, Place::Panel { .. })) {
            let Some(Place::Panel { at, label }) = self.place_at(&spot) else { continue };
            let Some(given) = panel_given(ctx.state, at) else { continue };
            let plugin = &mut self.running[spot.plugin];
            if plugin.offer(ctx, spot.action, spot.place, given.clone()).is_shown {
                let title = plugin.cover().phrases().say(&label);
                wanted.push(Wanted { spot, at, title, given });
            }
        }
        wanted
    }

    fn settle_panels(&mut self, ctx: &mut Ctx) {
        let mut wanted = self.wanted_panels(ctx);
        for window in (0..self.interface.windows.len()).rev() {
            let PluginWindow { plugin, action, panel: Some(panel), .. } = &self.interface.windows[window] else { continue };
            let found = wanted.iter().position(|wanted| {
                (wanted.spot.action, wanted.at) == (*action, *panel) && self.running[wanted.spot.plugin].about().id == *plugin
            });
            match found.map(|found| wanted.remove(found)) {
                Some(found) => self.interface.windows[window].given = found.given,
                None => self.interface.windows.remove(window).leave(ctx),
            }
        }
        for Wanted { spot: Spot { plugin, action, .. }, at, title, given } in wanted {
            let (widgets, wishes) = self.running[plugin].view(ctx, action, given.clone(), None);
            let card =
                widgets.and_then(|widgets| PluginWindow::card(ctx, self.running[plugin].cover(), action, (title, at), given, widgets));
            self.interface.windows.extend(card);
            if !wishes.is_empty() {
                self.grant(ctx, plugin, wishes);
            }
        }
    }

    fn settle_overlays(&mut self, ctx: &mut Ctx) {
        for spot in self.spots(|place| matches!(place, Place::Overlay)) {
            let plugin = &mut self.running[spot.plugin];
            let is_shown = ctx.state.room.is_some() && plugin.offer(ctx, spot.action, spot.place, Argument::Nothing).is_shown;
            let marks = if is_shown { plugin.overlay(ctx, spot.action) } else { Vec::new() };
            let id = self.running[spot.plugin].about().id.clone();
            self.overlays.set(&id, spot.action, marks);
        }
        self.overlays.paint_floor(&mut ctx.state.dressing.painted_floor);
    }

    /// Puts the panels one above another beside the information of what is selected, and the others in the right column.
    pub(super) fn place_cards(&mut self, ctx: &mut Ctx) {
        let (width, height) = ctx.state.screen.size();
        let left = Extensions::left(ctx.state.screen.width);
        let side = self.interface.windows.iter().filter(|window| window.panel == Some(Panel::Side));
        let column: i32 = side.map(|card| card.size().1 + CARD_GAP).sum();
        if column > 0 {
            ctx.state.extensions.attach(Extension::Added, column);
        } else {
            ctx.state.extensions.detach(Extension::Added);
        }
        let mut below = ctx.state.extensions.top(Extension::Added);
        let stand = ctx.state.hud.infostand.unwrap_or(Rect::new(left, height, width - left, 0));
        let floor = stand.y + stand.h;
        let mut bottom = ctx.state.hud.chat_top.map_or(floor, |chat| floor.min(chat - CARD_GAP));
        for window in &mut self.interface.windows {
            let (width, height) = window.size();
            match window.panel {
                Some(Panel::Side) => {
                    window.is_hidden = below.is_none();
                    if let Some(top) = &mut below {
                        window.put((left, *top));
                        *top += height + CARD_GAP;
                    }
                }
                Some(_) => {
                    window.put((stand.x - width - CARD_GAP, (bottom - height).max(0)));
                    bottom -= height + CARD_GAP;
                }
                None => {}
            }
        }
    }

    fn offer_menu(&mut self, ctx: &mut Ctx, target: Option<Target>) {
        self.menu = OpenMenu::default();
        ctx.state.additions.menu.clear();
        let Some((menu, owner, given)) = target.and_then(|target| menu_of(ctx.state, target)) else { return };
        if let Some((open, labels)) = self.offered(ctx, menu, given) {
            self.menu = open;
            ctx.state.additions.menu.set(owner, labels);
            ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
        }
    }

    fn offer_friend_menu(&mut self, ctx: &mut Ctx, id: i32) {
        self.friend_menu = OpenMenu::default();
        ctx.state.additions.friend_menu.clear();
        let Some(given) = ctx.state.friends.get(&id).map(|friend| Argument::Friend(people::friend(friend))) else { return };
        if let Some((open, labels)) = self.offered(ctx, Menu::Friend, given) {
            let owner = MenuOwner::Friend(id);
            self.friend_menu = open;
            ctx.state.additions.friend_menu.set(owner, labels);
            ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
        }
    }

    /// The entries of a menu and their labels, when there is any.
    fn offered(&mut self, ctx: &mut Ctx, menu: Menu, given: Argument) -> Option<(OpenMenu, Vec<String>)> {
        let (mut entries, mut labels) = (Vec::new(), Vec::new());
        for spot in self.spots(|place| matches!(place, Place::Menu { at, .. } if *at == menu)) {
            let Some(Place::Menu { label, .. }) = self.place_at(&spot) else { continue };
            let plugin = &mut self.running[spot.plugin];
            if plugin.offer(ctx, spot.action, spot.place, given.clone()).is_shown {
                labels.push(plugin.cover().phrases().say(&label));
                entries.push((plugin.about().id.clone(), spot.action));
            }
        }
        if labels.is_empty() {
            return None;
        }
        if let Some(boot) = ctx.state.boot.clone() {
            labels = labels.into_iter().map(|label| menu_label(&boot.content.ui, &mut ctx.state.text, label)).collect();
        }
        Some((OpenMenu { given: Some(given), entries }, labels))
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
            AdditionUse::FriendMenuAsked(asked) => self.offer_friend_menu(ctx, asked.friend),
            AdditionUse::FriendEntry(entry) => {
                let menu = std::mem::take(&mut self.friend_menu);
                self.choose(ctx, &menu, *entry);
            }
            AdditionUse::TabTurned => self.turn_tab(ctx),
            AdditionUse::Pressed { name, at, x } => {
                let outcome = self.interface.tab.as_mut().and_then(|tab| tab.press(name, *at, *x));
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
