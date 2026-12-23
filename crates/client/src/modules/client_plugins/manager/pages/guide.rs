use markup::html::Element;
use plugins::actions::{Action, Menu, Panel, Place};
use plugins::keys::Shortcut;

use super::super::click::Click;
use super::super::keys::{self, Bound};
use super::super::parts::{self, Mood, Push, Words};
use super::super::shelf::{Condition, Installed};
use super::super::summary::Summary;
use super::super::texts::Texts;
use super::Sight;
use crate::content::localization::Params;
use crate::modules::game_chat::commands::KNOWN;

/// What goes between two ways to do the same.
const WAYS: &str = " · ";

/// What to do to find an action in a menu.
fn in_menu(texts: &Texts, menu: Menu) -> &'static str {
    match menu {
        Menu::Me => texts.menu_me,
        Menu::Bot => texts.menu_bot,
        Menu::Pet => texts.menu_pet,
        Menu::Furni => texts.menu_furni,
        Menu::Friend => texts.menu_friend,
        _ => texts.menu_user,
    }
}

fn in_panel(texts: &Texts, panel: Panel) -> &'static str {
    match panel {
        Panel::User => texts.panel_user,
        Panel::Furni => texts.panel_furni,
        _ => texts.panel_side,
    }
}

impl<'a> Sight<'a> {
    /// Who else uses a key: the client or other plugins that are on.
    pub(super) fn other_holder(&self, id: &str, shortcut: Shortcut) -> Option<String> {
        if keys::is_of_the_client(self.shortcuts, shortcut) {
            return Some(self.texts.also_client.into());
        }
        let others = self.others(id);
        let mut holders = others.filter(|other| {
            let record = other.id().and_then(|id| self.shelf.record(id));
            other.shortcuts(record).iter().any(|bound| bound.shortcut == shortcut)
        });
        holders.next().map(|other| self.also(other))
    }

    pub(super) fn other_commander(&self, id: &str, command: &str) -> Option<String> {
        if KNOWN.iter().any(|known| known.name == command) {
            return Some(self.texts.also_command.into());
        }
        self.others(id).find(|other| other.commands().any(|name| name == command)).map(|other| self.also(other))
    }

    fn others(&self, id: &str) -> impl Iterator<Item = &'a Installed> {
        let others = self.shelf.installed().iter().filter(move |other| other.id().is_some_and(|other| other != id));
        others.filter(|other| self.shelf.condition(other) == Condition::On)
    }

    fn also(&self, other: &Installed) -> String {
        let name = other.summary.as_ref().map(|summary| summary.about.name_in(self.language)).unwrap_or_default();
        self.texts.also_plugin.fill_param("name", name)
    }

    /// What to do in a place, in a sentence of its own. Nothing for what is not reached from a place.
    fn sentence(&self, place: &Place) -> Option<String> {
        let texts = self.texts;
        let named = |text: &str, name: &str| Some(text.fill_param("name", name));
        match place {
            Place::Command(name) => Some(texts.use_command.fill_param("command", name)),
            Place::Menu { at, label } => named(in_menu(texts, *at), label),
            Place::Toolbar { tip, .. } => named(texts.use_bar, tip),
            Place::Panel { at, label } => named(in_panel(texts, *at), label),
            Place::Tab { label, .. } => named(texts.use_settings, label),
            Place::Window { .. } | Place::Key(_) | Place::Every(_) | Place::Settings | Place::Overlay => None,
        }
    }

    /// The same in few words, for one that goes with others.
    fn short(&self, place: &Place) -> Option<String> {
        match place {
            Place::Command(name) => Some(format!(":{name}")),
            Place::Toolbar { .. } => Some(self.texts.way_bar.into()),
            _ => self.sentence(place),
        }
    }

    /// The buttons to change a key: the one with the key, and the one that brings the first one back.
    fn key(&self, id: &str, bound: &Bound) -> Vec<Element> {
        let texts = self.texts;
        let is_waiting = self.binding == Some((id, bound.slot.as_str()));
        let key = keys::text(bound.shortcut);
        let first = Click::FirstKey { id: id.into(), slot: bound.slot.clone() };
        let first = bound.is_changed.then(|| parts::button(&first, texts.first_key, Push::Other));
        let (label, look) = if is_waiting { (texts.press_key, "waiting") } else { (key.as_str(), "still") };
        first.into_iter().chain([parts::key(&Click::Key { id: id.into(), slot: bound.slot.clone() }, label, look)]).collect()
    }

    /// Something a plugin does, with all the ways to do it: its window, its keys and its places.
    fn entry(&self, id: &str, action: (usize, &Action), keys: &[&Bound], condition: Condition) -> Option<Element> {
        let ((index, action), texts) = (action, self.texts);
        let window = action.places.iter().find_map(|place| if let Place::Window { title, .. } = place { Some(title) } else { None });
        let places = || action.places.iter();
        let pressed = |bound: &&Bound| texts.use_key.fill_param("key", &keys::text(bound.shortcut));
        let mut ways: Vec<String> = keys.iter().map(pressed).chain(places().filter_map(|place| self.sentence(place))).collect();
        let words = match (window, ways.as_slice()) {
            (None, []) => return None,
            // A window without a way of its own is opened by another one, which knows what it has to be about.
            (Some(_), []) if !self.shelf.is_for_developers() => return None,
            (None, [only]) => Words::titled(only).detail(&action.help),
            _ => {
                let keys = keys.iter().map(|bound| keys::text(bound.shortcut));
                let short = keys.chain(places().filter_map(|place| self.short(place))).collect::<Vec<_>>().join(WAYS);
                match window {
                    Some(title) => Words::titled(title).detail(&action.help).note(&short, Mood::Calm),
                    None if action.help.is_empty() => Words::titled(&ways.swap_remove(0)).note(&short, Mood::Calm),
                    None => Words::titled(&action.help).note(&short, Mood::Calm),
                }
            }
        };
        let words = if keys.is_empty() { words } else { words.note(texts.change_key, Mood::Calm) };
        let held = keys.iter().filter_map(|bound| self.other_holder(id, bound.shortcut));
        let written = places().filter_map(|place| if let Place::Command(name) = place { self.other_commander(id, name) } else { None });
        let words = held.chain(written).fold(words, |words, holder| words.note(&holder, Mood::Worry));
        let open = window.filter(|_| condition == Condition::On).map(|_| Click::Run { id: id.into(), action: index });
        let keys = keys.iter().flat_map(|bound| self.key(id, bound));
        Some(parts::row(words, keys.chain(open.map(|click| parts::button(&click, texts.open, Push::Main))).collect()))
    }

    /// What the player does to use a plugin, one thing in each row. The windows go first.
    pub(super) fn guide(&self, id: &str, installed: &Installed, summary: &Summary) -> Vec<Element> {
        let bound = installed.shortcuts(self.shelf.record(id));
        let condition = self.shelf.condition(installed);
        let mut actions: Vec<(usize, &Action)> = summary.actions.iter().enumerate().collect();
        actions.sort_by_key(|(_, action)| !action.places.iter().any(|place| matches!(place, Place::Window { .. })));
        let mut rows = vec![parts::section(self.texts.places)];
        rows.extend(actions.into_iter().filter_map(|(index, action)| {
            let keys: Vec<&Bound> = bound.iter().filter(|bound| bound.action == index).collect();
            self.entry(id, (index, action), &keys, condition)
        }));
        if rows.len() == 1 {
            rows.push(parts::row(Words::titled(self.texts.works_alone).detail(self.texts.works_alone_detail), Vec::new()));
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::texts::for_language;
    use super::*;
    use crate::modules::game_chat::translate::engine::Language;

    #[test]
    fn every_menu_and_every_panel_is_found_in_its_own_way() {
        let texts = for_language(Language::English);
        let mut told: Vec<&str> = Menu::ALL.iter().map(|&menu| in_menu(texts, menu)).collect();
        told.extend(Panel::ALL.iter().map(|&panel| in_panel(texts, panel)));
        let count = told.len();
        told.sort_unstable();
        told.dedup();
        assert_eq!(told.len(), count, "write how the player reaches the new one, in the nine languages");
    }
}
