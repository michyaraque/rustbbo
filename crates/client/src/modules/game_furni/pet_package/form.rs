use assets::gamedata::Variables;
use proto::messages::PetNameStatus;
use ui::window::Window;

use crate::content::layouts::GiftLayouts;
use crate::content::localization::fill;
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

pub fn name_error(texts: &Variables, status: PetNameStatus, info: &str) -> Option<String> {
    let reason = match status {
        PetNameStatus::Accepted => return None,
        PetNameStatus::TooLong => "long",
        PetNameStatus::TooShort => "short",
        PetNameStatus::ForbiddenCharacters => "chars",
        PetNameStatus::ForbiddenWords => "bobba",
    };
    let key = format!("catalog.alert.petname.{reason}");
    let detailed = texts.get(&format!("{key}.additionalInfo")).filter(|text| !text.is_empty() && !info.is_empty());
    Some(detailed.map_or_else(|| texts.get(&key).unwrap_or_default(), |text| fill(&text, "additional_info", info)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_names_explain_why() {
        let texts = Variables::parse(
            "catalog.alert.petname.long=Too long\ncatalog.alert.petname.long.additionalInfo=Too long (max %additional_info%)\ncatalog.alert.petname.bobba=Forbidden",
        );
        assert_eq!(name_error(&texts, PetNameStatus::Accepted, ""), None);
        assert_eq!(name_error(&texts, PetNameStatus::TooLong, "15").as_deref(), Some("Too long (max 15)"));
        assert_eq!(name_error(&texts, PetNameStatus::TooLong, "").as_deref(), Some("Too long"));
        assert_eq!(name_error(&texts, PetNameStatus::ForbiddenWords, "x").as_deref(), Some("Forbidden"));
    }

    #[test]
    fn clicks_map_to_form_actions() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["title_frame", "pick_name"])), Some(Click::Pick));
        assert_eq!(classify(&path(&["title_frame", "cancel", "cancel"])), Some(Click::Cancel));
        assert_eq!(classify(&path(&["title_frame", "input_border", "input"])), Some(Click::Input));
        assert_eq!(classify(&path(&["title_frame", "info_text"])), None);
    }
}
