use plugins::ui::{Change, Touch};
use ui::window::Window;

use super::super::palette;
use super::super::search_menu::Search;
use crate::windows::dropdown;

pub enum Popup {
    Menu { id: u32, window: Window },
    Search { id: u32, window: Window, search: Box<Search> },
    Palette { id: u32, window: Window },
}

impl Popup {
    pub fn window_mut(&mut self) -> &mut Window {
        match self {
            Self::Menu { window, .. } | Self::Search { window, .. } | Self::Palette { window, .. } => window,
        }
    }

    pub fn picked(&self, x: i32, y: i32) -> Option<Touch> {
        match self {
            Self::Menu { id, window } => {
                dropdown::picked(window, x, y).map(|index| Touch { id: *id, change: Change::Picked(index as u32) })
            }
            Self::Search { id, window, search } => {
                search.picked(window, x, y).map(|index| Touch { id: *id, change: Change::Picked(index as u32) })
            }
            Self::Palette { id, window } => palette::picked(window, x, y).map(|color| Touch { id: *id, change: Change::Color(color) }),
        }
    }

    pub fn holds(&self, x: i32, y: i32) -> bool {
        matches!(self, Self::Search { window, search, .. } if window.contains(x, y) && search.picked(window, x, y).is_none())
    }
}
