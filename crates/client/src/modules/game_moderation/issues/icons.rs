use std::sync::mpsc::{Receiver, channel};

use assets::fetch::Http;

use crate::content::Bundle;
use crate::content::deferred::MODERATION_BUNDLE;
use crate::host::State;

const USER: &str = "user_icon_png";
const ROOM: &str = "room_icon_png";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icons {
    pub user: String,
    pub room: String,
}

#[derive(Default)]
pub enum IconLoader {
    #[default]
    Idle,
    Loading(Receiver<Option<Icons>>),
    Done,
}

async fn load(http: &Http, root: &str) -> Option<Icons> {
    match Bundle::load(http, root, MODERATION_BUNDLE).await {
        Ok(bundle) => Some(Icons { user: bundle.url(USER)?, room: bundle.url(ROOM)? }),
        Err(error) => {
            log::warn!("moderation icons: {error}");
            None
        }
    }
}

impl IconLoader {
    pub fn start(&mut self, state: &State) {
        if !matches!(self, Self::Idle) {
            return;
        }
        let (http, root) = (state.assets.http.clone(), state.settings.client_assets.clone());
        let (sender, receiver) = channel();
        platform::task::spawn("moderation-icons", async move || {
            let _ = sender.send(load(&http, &root).await);
        });
        *self = Self::Loading(receiver);
    }

    pub fn poll(&mut self) -> Option<Icons> {
        let Self::Loading(receiver) = self else { return None };
        let icons = receiver.try_recv().ok()?;
        *self = Self::Done;
        icons
    }
}
