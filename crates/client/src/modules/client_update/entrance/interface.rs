use std::sync::Arc;

use assets::gamedata::Variables;
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use platform::task;

use crate::content::UiContent;
use crate::engine::text::FontFace;
use crate::host::State;
use crate::views::{self, ViewLayouts};

#[derive(Default)]
pub enum Interface {
    #[default]
    Unneeded,
    Coming(Receiver<UiContent>),
    Ready(Arc<UiContent>),
    Missing,
}

impl Interface {
    pub fn ask(&mut self, state: &State) {
        if !matches!(self, Self::Unneeded) || !state.text.is_ready(FontFace::Ubuntu) {
            return;
        }
        let (http, root) = (state.assets.http.clone(), state.settings.client_assets.clone());
        let library = state.views.library();
        let (sender, coming) = bounded(1);
        task::spawn("update-interface", async move || {
            let none = Variables::default();
            let source = ViewLayouts { library: &library, shared: views::components(), texts: &none };
            match UiContent::load(&http, &root, &none, &source).await {
                Ok(ui) => drop(sender.send(ui)),
                Err(e) => log::warn!("the update cannot be shown before the login: {e}"),
            }
        });
        *self = Self::Coming(coming);
    }

    pub fn follow(&mut self) {
        let Self::Coming(coming) = self else { return };
        match coming.try_recv() {
            Ok(ui) => *self = Self::Ready(Arc::new(ui)),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => *self = Self::Missing,
        }
    }

    pub fn ready(&self) -> Option<Arc<UiContent>> {
        match self {
            Self::Ready(ui) => Some(ui.clone()),
            _ => None,
        }
    }
}
