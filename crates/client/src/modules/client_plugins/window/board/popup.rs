use plugins::ui::{Change, Touch};
use ui::window::Window;

use super::super::palette;
use crate::windows::dropdown;

/// What a view has open over it.
pub enum Popup {
    Menu { id: u32, window: Window },
    Palette { id: u32, window: Window },
}

impl Popup {
    pub fn window_mut(&mut self) -> &mut Window {
        match self {
            Self::Menu { window, .. } | Self::Palette { window, .. } => window,
        }
    }

    pub fn picked(&self, x: i32, y: i32) -> Option<Touch> {
        match self {
            Self::Menu { id, window } => {
                dropdown::picked(window, x, y).map(|index| Touch { id: *id, change: Change::Picked(index as u32) })
            }
            Self::Palette { id, window } => palette::picked(window, x, y).map(|color| Touch { id: *id, change: Change::Color(color) }),
        }
    }
}
