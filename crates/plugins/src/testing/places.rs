use std::collections::BTreeMap;
use std::panic::Location;

use super::{Client, Pending, Purpose, Thing, Window, verdict};
use crate::actions::{Argument, Asks, Menu, Missing, Offer, Panel, Place, Replies};
use crate::events::{Cancel, Closed, EventKind, KeyPress, Opened, Opening};
use crate::keys::{Key, Modifier, Shortcut};
use crate::message::{Input, Output};
use crate::overlay::{Drawing, Mark};
use crate::program::Program;
use crate::room::Held;
use crate::ui::{Change, Touch, Widget};
use crate::windows::{Opener, Page};

fn listed(names: &[String], nothing: &str) -> String {
    if names.is_empty() { nothing.to_owned() } else { names.join(", ") }
}

fn name_of(place: &Place) -> Option<String> {
    Some(match place {
        Place::Key(Shortcut { modifier: Some(modifier), key }) => format!("{} + {}", modifier.name(), key.name()),
        Place::Key(Shortcut { modifier: None, key }) => key.name().to_owned(),
        Place::Command(name) => name.to_string(),
        Place::Menu { label, .. } => label.to_string(),
        Place::Toolbar { tip, .. } => tip.to_string(),
        _ => return None,
    })
}

fn held(modifier: Option<Modifier>) -> Held {
    Held { ctrl: modifier == Some(Modifier::Ctrl), alt: modifier == Some(Modifier::Alt), shift: modifier == Some(Modifier::Shift) }
}

/// Use the places where the plugin appears.
impl<P: Program> Client<P> {
    fn places(&self, fits: impl Fn(&Place) -> bool) -> Vec<(usize, usize, Place)> {
        let actions = self.actions.iter().enumerate();
        let places = actions.flat_map(|(action, places)| places.places.iter().enumerate().map(move |(at, place)| (action, at, place)));
        places.filter(|(_, _, place)| fits(place)).map(|(action, at, place)| (action, at, place.clone())).collect()
    }

    #[track_caller]
    fn offer(&mut self, action: usize, place: usize, given: &Argument) -> Offer {
        if !self.actions[action].asked.contains(&(place as u32)) {
            return Offer::default();
        }
        match self.ask(Input::Offer { action: action as u32, place: place as u32, given: given.clone() }) {
            Output::Offer(offer) => offer,
            _ => Offer { is_shown: false, ..Offer::default() },
        }
    }

    #[track_caller]
    fn offered(&mut self, given: &Argument, fits: impl Fn(&Place) -> bool) -> Vec<(usize, Offer, Place)> {
        let places = self.places(fits).into_iter();
        let offered: Vec<_> = places.map(|(action, at, place)| (action, self.offer(action, at, given), place)).collect();
        offered.into_iter().filter(|(_, offer, _)| offer.is_shown).collect()
    }

    /// Does an action as the client does.
    #[track_caller]
    pub(super) fn act(&mut self, action: usize, given: Argument) {
        let known = &self.actions[action];
        if known.places.iter().any(Place::is_view) {
            if self.open.remove(&action).is_none() {
                self.show(action, given);
            }
            return;
        }
        self.run(action, given, Replies::default());
    }

    #[track_caller]
    pub(super) fn run(&mut self, action: usize, given: Argument, replies: Replies) {
        let input = Input::Act { action: action as u32, given: given.clone(), replies: replies.clone() };
        let (question, purpose) = match self.ask(input) {
            Output::Missing(missing) => {
                panic!("`{}` did not run: {}", self.actions[action].name, self.explained(action, &missing, &given))
            }
            Output::Unanswered => (self.actions[action].ask.to_string(), Purpose::Write { action, given }),
            Output::Unconfirmed => (self.actions[action].confirm.to_string(), Purpose::Agree { action, given, text: replies.text }),
            _ => return self.redraw(),
        };
        self.pending.push(Pending { question, first: String::new(), purpose });
        self.redraw();
    }

    fn explained(&self, action: usize, missing: &Missing, given: &Argument) -> String {
        let why = self.actions[action].explain(missing, given);
        let Missing::Other { word, wanted } = missing else { return why };
        let advice = match wanted {
            Asks::User => format!("client.is_here(\"{word}\")"),
            Asks::Bot => format!("client.room_has_bot(\"{word}\")"),
            Asks::Pet => format!("client.room_has_pet(\"{word}\")"),
            Asks::Furni => format!("client.room_has(\"{word}\")"),
            Asks::Friend => format!("client.has_friend(\"{word}\")"),
            _ => return why,
        };
        format!("{why}. If {word} should be there, put them first with `{advice}`")
    }

    /// Whether the plugin has the command a line begins with.
    pub(super) fn has_command(&self, line: &str) -> bool {
        let name = line.split(' ').next().unwrap_or_default();
        !self.places(|place| matches!(place, Place::Command(known) if known.eq_ignore_ascii_case(name))).is_empty()
    }

    /// Opens and closes the panels about who or what is selected, as the client does.
    #[track_caller]
    pub(super) fn settle_panels(&mut self) {
        let mut wanted = BTreeMap::new();
        for (action, at, place) in self.places(|place| matches!(place, Place::Panel { .. })) {
            let Place::Panel { at: panel, .. } = place else { continue };
            let given = {
                let world = self.world();
                match panel {
                    Panel::Side => Some(Argument::Nothing),
                    Panel::User => world.selected_user().cloned().map(Argument::User),
                    Panel::Furni => world.selected_furni().cloned().map(Argument::Furni),
                }
            };
            if let Some(given) = given
                && self.offer(action, at, &given).is_shown
            {
                wanted.insert(action, given);
            }
        }
        for gone in std::mem::take(&mut self.panels) {
            if !wanted.contains_key(&gone) {
                self.open.remove(&gone);
            }
        }
        self.panels = wanted.keys().copied().collect();
        self.open.extend(wanted);
    }

    /// The user opens a window of the client, such as `Page::Inventory`, and it says whether the plugin lets it.
    #[track_caller]
    pub fn open_page(&mut self, page: Page) -> bool {
        if self.world().open_pages.contains(&page) {
            return true;
        }
        let is_let = !self.happens(Opening::new(page)).is_cancelled() || page == Page::Settings;
        if is_let {
            self.world().open_pages.push(page);
            self.happens(Opened { page });
        }
        is_let
    }

    /// The user closes a window of the client.
    #[track_caller]
    pub fn close_page(&mut self, page: Page) {
        let was_open = self.world().open_pages.contains(&page);
        if was_open {
            self.world().open_pages.retain(|open| *open != page);
            self.happens(Closed { page });
        }
    }

    /// Writes a command of the plugin in the chat box, with what goes after it: `client.command("clone Pip")`.
    #[track_caller]
    pub fn command(&mut self, line: &str) {
        let line = line.trim().trim_start_matches(':');
        let (name, words) = line.split_once(' ').unwrap_or((line, ""));
        let known = self.places(|place| matches!(place, Place::Command(_)));
        if !self.has_command(name) {
            let names: Vec<String> = known.iter().filter_map(|(_, _, place)| name_of(place)).collect();
            panic!("the plugin has no command {name}. It has: {}", listed(&names, "none"));
        }
        let given = Argument::Words(words.to_owned());
        for (action, at, _) in
            known.into_iter().filter(|(_, _, place)| matches!(place, Place::Command(known) if known.eq_ignore_ascii_case(name)))
        {
            if self.offer(action, at, &given).is_shown {
                self.act(action, given.clone());
            }
        }
    }

    /// The commands of the plugin, with what is written after each one and what it does: `:timer <minutes>  Counts down.`
    pub fn commands(&self) -> Vec<String> {
        let phrases = &self.world().phrases;
        let say = |text: &str| phrases.say(text);
        let written = self.actions.iter().filter_map(|action| Some(format!("{}  {}", action.usage(say)?, phrases.say(&action.help))));
        written.map(|command| command.trim_end().to_owned()).collect()
    }

    /// Presses a key, for a `#[key]` of the plugin or for its `key_pressed`: `client.press(Key::F6)`.
    #[track_caller]
    pub fn press(&mut self, key: Key) {
        self.press_shortcut(Shortcut::new(key));
    }

    /// Presses a key of the plugin while another one is held: `client.press_with(Modifier::Ctrl, Key::F6)`.
    #[track_caller]
    pub fn press_with(&mut self, modifier: Modifier, key: Key) {
        self.press_shortcut(Shortcut::with(modifier, key));
    }

    #[track_caller]
    fn press_shortcut(&mut self, shortcut: Shortcut) {
        let before = std::mem::replace(&mut self.world().held, held(shortcut.modifier));
        self.go_through(shortcut);
        self.world().held = before;
    }

    #[track_caller]
    fn go_through(&mut self, shortcut: Shortcut) {
        let press = KeyPress::new(shortcut.key, held(shortcut.modifier));
        let is_heard = self.plugin().heard().contains(&EventKind::KeyPressed);
        if is_heard && self.happens(press).is_cancelled() {
            return;
        }
        let known = self.places(|place| matches!(place, Place::Key(_)));
        if !is_heard && !known.iter().any(|(_, _, place)| *place == Place::Key(shortcut)) {
            let names: Vec<String> = known.iter().filter_map(|(_, _, place)| name_of(place)).collect();
            let wanted = name_of(&Place::Key(shortcut)).unwrap_or_default();
            panic!("the plugin does nothing with {wanted}. It has: {}", listed(&names, "no key"));
        }
        for (action, ..) in self.offered(&Argument::Nothing, |place| *place == Place::Key(shortcut)) {
            self.act(action, Argument::Nothing);
        }
    }

    fn menus_on(&self, given: &Argument) -> &'static [Menu] {
        match given {
            Argument::User(user) if user.is_me => &[Menu::Me],
            Argument::User(_) => &[Menu::User],
            Argument::Bot(_) => &[Menu::Bot],
            Argument::Pet(_) => &[Menu::Pet],
            Argument::Furni(_) => &[Menu::Furni],
            Argument::Friend(_) => &[Menu::Friend],
            Argument::Nothing | Argument::Words(_) => &[],
        }
    }

    #[track_caller]
    fn entries(&mut self, given: &Argument) -> Vec<(usize, String)> {
        let menus = self.menus_on(given);
        let offered = self.offered(given, |place| matches!(place, Place::Menu { at, .. } if menus.contains(at)));
        let phrases = &self.world().phrases;
        offered.into_iter().filter_map(|(action, _, place)| Some((action, phrases.say(&name_of(&place)?)))).collect()
    }

    /// What the plugin adds now to the menu of a user, a bot, a pet or a furni, by its name.
    #[track_caller]
    pub fn menu_of(&mut self, target: impl Thing) -> Vec<String> {
        let given = target.given(self);
        self.entries(&given).into_iter().map(|(_, label)| label).collect()
    }

    /// Clicks on something the plugin adds to a menu: `client.choose("Copy the look", "Pip")`.
    #[track_caller]
    pub fn choose(&mut self, label: &str, target: impl Thing) {
        let given = target.given(self);
        let entries = self.entries(&given);
        let Some((action, _)) = entries.iter().find(|(_, known)| known == label) else {
            let names: Vec<String> = entries.into_iter().map(|(_, label)| label).collect();
            panic!("that menu has no \"{label}\". It has: {}", listed(&names, "nothing of the plugin"));
        };
        self.act(*action, given);
    }

    #[track_caller]
    fn icons(&mut self) -> Vec<(usize, Offer, Place)> {
        self.offered(&Argument::Nothing, |place| matches!(place, Place::Toolbar { .. }))
    }

    #[track_caller]
    fn icon(&mut self, tip: &str) -> (usize, Offer) {
        let icons = self.icons();
        let phrases = &self.world().phrases;
        let named = icons.into_iter().filter_map(|(action, offer, place)| Some((action, offer, phrases.say(&name_of(&place)?))));
        let icons: Vec<(usize, Offer, String)> = named.collect();
        let Some((action, offer, _)) = icons.iter().find(|(_, _, known)| known == tip) else {
            let names: Vec<String> = icons.iter().map(|(_, _, name)| name.clone()).collect();
            panic!("the bottom bar has no icon \"{tip}\". It has: {}", listed(&names, "none of the plugin"))
        };
        (*action, *offer)
    }

    /// Clicks on an icon of the plugin in the bottom bar, by its text.
    #[track_caller]
    pub fn click_icon(&mut self, tip: &str) {
        let (action, _) = self.icon(tip);
        self.act(action, Argument::Nothing);
    }

    /// The number over an icon of the plugin in the bottom bar.
    #[track_caller]
    pub fn count_over(&mut self, tip: &str) -> u32 {
        self.icon(tip).1.count
    }

    /// Whether an icon of the plugin in the bottom bar is lit, because of its `active = …`.
    #[track_caller]
    pub fn is_active(&mut self, tip: &str) -> bool {
        self.icon(tip).1.is_active
    }

    /// What the plugin draws over the room now.
    #[track_caller]
    pub fn drawn(&mut self) -> Vec<Mark> {
        let overlays = self.offered(&Argument::Nothing, |place| matches!(place, Place::Overlay));
        let mut marks = Vec::new();
        for (action, ..) in overlays {
            if let Output::Overlay(drawn) = self.ask(Input::Overlay { action: action as u32 }) {
                marks.extend(drawn);
            }
        }
        self.world().phrases.translate_marks(&mut marks);
        marks
    }

    /// What the plugin draws over the room now, one mark in each line, to print it.
    #[track_caller]
    pub fn over_the_room(&mut self) -> String {
        let marks = self.drawn();
        self.world().marks_told(&marks)
    }

    /// Whether the plugin writes this text over the room now.
    #[track_caller]
    #[must_use = "put it inside `assert!(…)`"]
    pub fn draws(&mut self, wanted: &str) -> bool {
        let marks = self.drawn();
        let is_drawn = marks.iter().any(|mark| matches!(&mark.drawing, Drawing::Text { text, .. } if text.contains(wanted)));
        let is = if is_drawn { "is" } else { "is not" };
        verdict::keep(Location::caller(), format!("\"{wanted}\" {is} over the room. {}", self.world().marks_told(&marks)));
        is_drawn
    }

    /// Opens a window of the plugin, or a page or a panel, by its constant: `client.open(Butler::PANEL)`. It is drawn at
    /// once.
    #[track_caller]
    pub fn open(&mut self, view: Opener) -> Window<'_, P> {
        let action = view.among(&self.actions);
        self.show(action, Argument::Nothing);
        Window::new(self, action)
    }

    /// Selects a user or a furni, by its name, and gives the panel of the plugin about it.
    #[track_caller]
    pub fn open_on(&mut self, view: Opener, target: impl Thing) -> Window<'_, P> {
        let given = target.given(self);
        let action = view.among(&self.actions);
        self.select(&given);
        self.open.remove(&action);
        self.show(action, given);
        Window::new(self, action)
    }

    /// Whether a window of the plugin is open.
    pub fn is_open(&self, view: Opener) -> bool {
        self.open.contains_key(&view.among(&self.actions))
    }

    /// Closes a window of the plugin, as the user does.
    #[track_caller]
    pub fn close(&mut self, view: Opener) {
        self.open.remove(&view.among(&self.actions));
    }

    #[track_caller]
    pub(super) fn view(&mut self, action: usize, given: Argument, touch: Option<Touch>) -> Vec<Widget> {
        self.world().is_clicked = touch.as_ref().is_some_and(|touch| !matches!(touch.change, Change::Text(_)));
        let output = self.ask(Input::View { action: action as u32, given: given.clone(), touch });
        self.world().is_clicked = false;
        match output {
            Output::View(mut widgets) => {
                self.world().phrases.translate(&mut widgets);
                widgets
            }
            Output::Missing(missing) => {
                let (name, why) = (&self.actions[action].name, self.explained(action, &missing, &given));
                panic!("`{name}` cannot be drawn: {why}. Open it with `client.open_on(…)`")
            }
            _ => Vec::new(),
        }
    }
}
