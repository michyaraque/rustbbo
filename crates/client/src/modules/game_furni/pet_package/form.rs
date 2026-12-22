use ui::window::Window;

use crate::content::layouts::GiftLayouts;
use crate::modules::game_furni::picture::Picture;

pub const PET_IMAGE: &str = "pet_image";
pub const PET_IMAGE_SIZE: (i32, i32) = (60, 60);
pub const INPUT: &str = "input";
const CARET: &str = "caret";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Pick,
    Cancel,
    Input,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caret {
    Shown,
    Hidden,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "pick_name" => Some(Click::Pick),
        "cancel" | "header_button_close" => Some(Click::Cancel),
        INPUT | "input_border" => Some(Click::Input),
        _ => None,
    })
}

pub fn build(layouts: &GiftLayouts, picture: Option<&Picture>) -> Window {
    let layout = if picture.is_some() { &layouts.pet_package } else { &layouts.pet_package_unknown };
    Window::new(layout.root.clone())
}

pub fn show_name(window: &mut Window, name: &str, caret: Caret) {
    if let Some(input) = window.node_mut(INPUT) {
        name.clone_into(&mut input.caption);
        input.vars.insert(CARET.into(), if caret == Caret::Shown { "true" } else { "false" }.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_map_to_form_actions() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["title_frame", "pick_name"])), Some(Click::Pick));
        assert_eq!(classify(&path(&["title_frame", "cancel", "cancel"])), Some(Click::Cancel));
        assert_eq!(classify(&path(&["title_frame", "input_border", "input"])), Some(Click::Input));
        assert_eq!(classify(&path(&["title_frame", "info_text"])), None);
    }
}
