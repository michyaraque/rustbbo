//! What a plugin does and where it is found.

use plugins::actions::{Action, Place};

use super::Running;
use crate::modules::client_plugins::manager::Bound;
use crate::modules::client_plugins::places::Trigger;

impl Running {
    pub fn places(&self) -> impl Iterator<Item = (usize, usize, &Place)> {
        let actions = self.machine.description().actions.iter().enumerate().filter(|_| self.is_well());
        actions.flat_map(|(action, places)| places.places.iter().enumerate().map(move |(at, place)| (action, at, place)))
    }

    pub fn actions(&self) -> &[Action] {
        &self.machine.description().actions
    }

    pub fn action(&self, action: usize) -> Option<&Action> {
        self.machine.description().actions.get(action)
    }

    /// The methods that draw a window of their own.
    pub fn windows(&self) -> impl Iterator<Item = (usize, &str)> + Clone {
        let actions = self.machine.description().actions.iter().enumerate();
        let is_window = |place: &Place| matches!(place, Place::Window { .. } | Place::Settings);
        actions.filter(move |(_, action)| action.places.iter().any(is_window)).map(|(index, action)| (index, action.name.as_ref()))
    }

    pub fn window_named(&self, path: &str) -> Option<usize> {
        self.machine.description().actions.iter().position(|action| action.is_called(path) && action.places.iter().any(Place::is_view))
    }

    pub fn is_view(&self, action: usize) -> bool {
        self.action(action).is_some_and(|action| action.places.iter().any(Place::is_view))
    }

    /// The actions of a key or of a command, with the place that has it. A key the player chose may have none.
    pub fn triggered(&self, trigger: &Trigger) -> Vec<(usize, Option<usize>)> {
        if !self.is_well() {
            return Vec::new();
        }
        let place = |action: usize, fits: &dyn Fn(&Place) -> bool| self.action(action)?.places.iter().position(fits);
        match trigger {
            Trigger::Key(pressed) => {
                let keys = self.keys.iter().filter(|key| key.shortcut == *pressed);
                keys.map(|key| (key.action, place(key.action, &|place| matches!(place, Place::Key(_))))).collect()
            }
            Trigger::Command(written) => {
                let is_command = |place: &Place| matches!(place, Place::Command(name) if name == written);
                (0..self.actions().len()).filter_map(|action| Some((action, Some(place(action, &is_command)?)))).collect()
            }
        }
    }

    /// The commands it answers to and what each one does, in the language of the hotel.
    pub fn commands(&self) -> impl Iterator<Item = (&str, String)> {
        self.machine.description().actions.iter().flat_map(|action| {
            action.places.iter().filter_map(|place| match place {
                Place::Command(name) => Some((name.as_ref(), self.cover.phrases().say(&action.help))),
                _ => None,
            })
        })
    }

    /// The keys that run its actions from now on.
    pub fn bind(&mut self, keys: Vec<Bound>) {
        self.keys = keys;
    }

    pub fn due(&mut self, now: f64) -> Vec<usize> {
        if !self.is_well() {
            return Vec::new();
        }
        let due = self.timers.iter_mut().filter(|timer| now >= timer.next);
        due.map(|timer| {
            timer.next = now + timer.period;
            timer.action
        })
        .collect()
    }
}
