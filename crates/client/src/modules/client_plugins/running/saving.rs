//! What a plugin leaves on the disk: its settings, its files and where its windows are.

use plugins::actions::Action;
use plugins::message::{Input, Output};
use ui::skin::Rect;

use super::Running;
use crate::host::Ctx;
use crate::modules::client_plugins::store::{self, Saved};

/// A setting that changes again and again is only saved once.
const SAVE_AFTER: f64 = 1.0;

impl Running {
    pub fn save_later(&mut self, ctx: &mut Ctx, now: f64) {
        if self.unsaved_since.is_some_and(|since| now - since >= SAVE_AFTER) {
            self.save(ctx);
        }
    }

    pub fn save(&mut self, ctx: &mut Ctx) {
        self.kept.storage.save();
        if self.unsaved_since.take().is_none() {
            return;
        }
        let (Some(Output::Saved(text)), _) = self.ask(ctx, &Input::Save) else { return };
        if self.saved.as_ref() == Some(&text) {
            return;
        }
        self.disk.write(store::settings(&self.path), Some(text.clone().into_bytes()));
        self.saved = Some(text);
    }

    /// What it had saved, for the one that takes its place: it may not be on the disk yet.
    pub fn take_saved(&mut self) -> Saved {
        Saved { settings: self.saved.take(), windows: std::mem::take(&mut self.windows), files: self.kept.storage.take() }
    }

    /// The same, for another version that is going to be tried while this one goes on.
    pub fn saved(&self) -> Saved {
        Saved { settings: self.saved.clone(), windows: self.windows.clone(), files: self.kept.storage.files().clone() }
    }

    /// Where the player left the window of an action.
    pub fn window_place(&self, action: usize) -> Option<Rect> {
        self.windows.get(&self.action(action)?.path()).copied()
    }

    pub fn remember_window(&mut self, action: usize, place: Rect) {
        let Some(name) = self.action(action).map(Action::path) else { return };
        if self.windows.insert(name, place) != Some(place) {
            let (path, bytes) = store::windows(&self.path, &self.windows);
            self.disk.write(path, Some(bytes));
        }
    }
}
