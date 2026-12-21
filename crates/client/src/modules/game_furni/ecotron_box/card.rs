use ui::layout::Node;
use ui::window::Window;

use crate::content::layouts::GiftLayouts;

pub const PREVIEW: &str = "ecotronbox_card_preview";
pub const PREVIEW_SIZE: (i32, i32) = (39, 39);
const FURNIMATIC_CLASS: &str = "matic_box";
const POSITION: (i32, i32) = (100, 100);
const DATE: &str = "ecotronbox_card_date";
const MESSAGE: &str = "ecotronbox_card_msg";
const OPEN: &str = "ecotronbox_card_btn_open";
const CLOSE: &str = "ecotronbox_card_btn_close";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Open,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Controller,
    Visitor,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().find_map(|name| match name.as_str() {
        OPEN => Some(Click::Open),
        CLOSE => Some(Click::Close),
        _ => None,
    })
}

fn layout<'a>(layouts: &'a GiftLayouts, class: &str) -> &'a Node {
    if class == FURNIMATIC_CLASS { &layouts.furnimatic_box.root } else { &layouts.ecotron_box.root }
}

pub fn sealed(layouts: &GiftLayouts, class: &str, date: &str, access: Access) -> Window {
    let mut window = Window::new(layout(layouts, class).clone());
    window.origin = POSITION;
    window.caption(DATE, date);
    window.show(OPEN, access == Access::Controller);
    window
}

pub fn opened(layouts: &GiftLayouts, class: &str, name: &str) -> Window {
    let mut window = sealed(layouts, class, "", Access::Visitor);
    window.caption(MESSAGE, name);
    window
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_buttons_react() {
        let path = |name: &str| vec!["ecotronbox_container".to_string(), name.to_string()];
        assert_eq!(classify(&path(OPEN)), Some(Click::Open));
        assert_eq!(classify(&path(CLOSE)), Some(Click::Close));
        assert_eq!(classify(&path(PREVIEW)), None);
    }
}
