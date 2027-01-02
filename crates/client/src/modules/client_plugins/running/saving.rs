use plugins::actions::Action;
use platform::clock::Duration;
use plugins::message::Input;
use ui::skin::Rect;

use super::work::{Finished, Haste, Job};
use super::{Cause, Running};
use crate::host::Ctx;
use crate::modules::client_plugins::store::{self, Saved};

const SAVE_AFTER: f64 = 1.0;
const GOODBYE: Duration = Duration::from_millis(250);

impl Running {
    pub fn save_later(&mut self, ctx: &mut Ctx, now: f64) {
        if self.unsaved_since.is_some_and(|since| now - since >= SAVE_AFTER) {
            self.keep_settings(ctx, Haste::Later);
        }
    }

    pub fn save(&mut self, ctx: &mut Ctx) {
        self.work_off(ctx, GOODBYE);
        self.keep_settings(ctx, Haste::Within(GOODBYE));
    }

    fn keep_settings(&mut self, ctx: &mut Ctx, haste: Haste) {
        self.kept.storage.save();
        if self.unsaved_since.take().is_none() {
            return;
        }
        if let (Some(output), _) = self.attempt(ctx, Job::new(Input::Save, Cause::Clock), haste) {
            self.conclude(Finished { job: Job::new(Input::Save, Cause::Clock), output });
        }
    }

    pub(super) fn write(&mut self, text: String) {
        if self.saved.as_ref() == Some(&text) {
            return;
        }
        self.disk.write(store::settings(&self.path), Some(text.clone().into_bytes()));
        self.saved = Some(text);
    }

    pub fn take_saved(&mut self) -> Saved {
        Saved { settings: self.saved.take(), windows: std::mem::take(&mut self.windows), files: self.kept.storage.take() }
    }

    pub fn saved(&self) -> Saved {
        Saved { settings: self.saved.clone(), windows: self.windows.clone(), files: self.kept.storage.files().clone() }
    }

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
