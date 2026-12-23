use serde::{Deserialize, Serialize};

use crate::color::Color;

/// One of the three lights the dimmer of a room keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mood {
    /// Which one: 1, 2 or 3.
    pub place: u32,
    /// Its colour.
    pub color: Color,
    /// How bright it is, from 76 to 255.
    pub brightness: u8,
    /// Whether it only lights the walls and the floor, and not the furni and the users.
    pub only_background: bool,
    /// Whether the furni that shine go on shining.
    pub keeps_furni_lights: bool,
}

impl Mood {
    /// Lights the room with it and keeps it in its place. The dimmer has to be on.
    #[track_caller]
    pub fn apply(&self) {
        MoodLight.apply(*self);
    }
}

/// The dimmer of the room where you are. It only answers when there is one and you may use it.
#[plugin_macros::calls(MoodLight)]
pub trait MoodLightHost {
    /// Whether it is on. Nothing when the room has no dimmer.
    fn is_on(&mut self) -> Option<bool>;

    /// Turns it on or off, as its button does.
    #[needs(Furni)]
    fn switch(&mut self);

    /// Asks for the three lights it keeps. They arrive at the event `moods`.
    #[needs(Furni)]
    #[while_drawing]
    fn ask(&mut self);

    /// Lights the room with this and keeps it in its place. `mood.apply()` does the same.
    #[needs(Furni)]
    fn apply(&mut self, mood: Mood);
}
