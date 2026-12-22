mod camera;
mod playback;
mod screen;
mod speech;
mod wired_ui;

use super::{checks, p};
use crate::modules::game_wired::controls::NumberInput;
use crate::modules::game_wired::form::{Block, ControlId, Form, List};

pub use self::camera::{CinematicCloseSpeech, CinematicFollow, CinematicMove, CinematicShake, CinematicZoom};
pub use self::playback::{EndCinematic, StartCinematic};
pub use self::screen::{CinematicDarkness, CinematicFx};
pub use self::speech::CinematicSpeech;
pub use self::wired_ui::{CloseWiredUI, OpenWiredUI};

fn duration(initial: i32, min: i32, max: i32) -> NumberInput {
    NumberInput::new(initial, min, max, 45, 0, false)
}

fn zoom_input() -> NumberInput {
    NumberInput::new(200, 50, 1600, 45, 2, false)
}

fn vertical(items: Vec<Block>) -> Block {
    Block::List(List::vertical(items))
}

fn option(form: &mut Form, caption: &str) -> ControlId {
    checks(form, vec![(0, p(caption))])
}
