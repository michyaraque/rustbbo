use render::Quad;

use super::Pane;
use crate::host::{Frame, State};
use crate::modules::game_snowwar::pictures::clear_picture;

const VIEW: &str = "counter";
const SLOT: &str = "counterBitmap";
const FRAMES: [(&str, (i32, i32)); 10] = [
    ("explosion0001", (64, 64)),
    ("explosion0002", (59, 58)),
    ("explosion0003", (55, 53)),
    ("explosion0004", (51, 46)),
    ("explosion0005", (60, 39)),
    ("explosion0006", (35, 31)),
    ("explosion0007", (28, 23)),
    ("explosion0008", (28, 23)),
    ("explosion0009", (25, 25)),
    ("explosion0010", (52, 39)),
];
const NUMBERS: usize = 5;
const NUMBER_MS: f64 = 1000.0;
const EXPLOSION_MS: f64 = 100.0;

pub struct Counter {
    pane: Pane,
    shown: usize,
    elapsed_ms: f64,
}

impl Counter {
    pub fn open(state: &mut State) -> Option<Self> {
        for (asset, _) in FRAMES {
            if let Some(boot) = state.boot.as_ref()
                && state.assets.peek_image(asset).is_none()
            {
                state.assets.request_image(asset, || boot.content.ui.url(asset));
            }
        }
        let mut pane = Pane::open(state, VIEW)?;
        clear_picture(&mut pane.window.root);
        Some(Self { pane, shown: 0, elapsed_ms: 0.0 })
    }

    pub fn advance(&mut self, dt_ms: f64) -> bool {
        self.elapsed_ms += dt_ms;
        let is_due = if self.shown < NUMBERS { self.elapsed_ms >= NUMBER_MS } else { self.elapsed_ms > EXPLOSION_MS };
        if self.shown + 1 >= FRAMES.len() {
            return true;
        }
        if is_due {
            self.shown += 1;
            self.elapsed_ms = 0.0;
        }
        false
    }

    pub fn draw(&mut self, state: &mut State, desktop: (i32, i32), frame: &mut Frame) {
        let (asset, (left, top)) = FRAMES[self.shown];
        let image = state.assets.peek_image(asset).map(|image| Quad::sprite(image, left as f32, top as f32, false));
        let (width, height) = self.pane.size();
        self.pane.at((desktop.0 - width) / 2, (desktop.1 - height) / 2);
        self.pane.draw(state, frame, &[(SLOT, image.as_slice())]);
    }
}
