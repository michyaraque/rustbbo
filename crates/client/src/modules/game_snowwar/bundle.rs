use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use assets::fetch::Http;

use crate::content::deferred::GAMES_BUNDLE;
use crate::content::{Bundle, load_deferred_font};
use crate::engine::text::FontFace;
use crate::host::State;

const SNOW_BUNDLE: &str = "room-object-visualization-lib";

pub enum Loaded {
    Pictures(Vec<Bundle>),
    StrokeFont(Box<text::Font>),
}

#[derive(Default)]
pub enum Loader {
    #[default]
    Idle,
    Loading(Receiver<Loaded>),
    Done,
}

async fn load(http: &Http, root: &str, sender: &Sender<Loaded>) -> Result<(), String> {
    let pictures = vec![Bundle::load(http, root, GAMES_BUNDLE).await?, Bundle::load(http, root, SNOW_BUNDLE).await?];
    let _ = sender.send(Loaded::Pictures(pictures));
    let _ = sender.send(Loaded::StrokeFont(Box::new(load_deferred_font(http, root, FontFace::UbuntuThick).await?)));
    Ok(())
}

impl Loader {
    pub fn advance(&mut self, state: &mut State) {
        match self {
            Self::Idle => self.start(state),
            Self::Loading(receiver) => match receiver.try_recv() {
                Ok(Loaded::Pictures(bundles)) => {
                    if let Some(boot) = &state.boot {
                        let _ = boot.content.ui.games.set(bundles);
                    }
                }
                Ok(Loaded::StrokeFont(font)) => state.text.add_font(FontFace::UbuntuThick, *font),
                Err(TryRecvError::Disconnected) => *self = Self::Done,
                Err(TryRecvError::Empty) => {}
            },
            Self::Done => {}
        }
    }

    fn start(&mut self, state: &State) {
        let (http, root) = (state.assets.http.clone(), state.settings.client_assets.clone());
        let (sender, receiver) = channel();
        platform::task::spawn("games-content", async move || {
            if let Err(error) = load(&http, &root, &sender).await {
                log::warn!("{GAMES_BUNDLE}: {error}");
            }
        });
        *self = Self::Loading(receiver);
    }
}
