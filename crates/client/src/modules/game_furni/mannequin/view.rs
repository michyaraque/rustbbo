use assets::gamedata::Variables;
use ui::layout::Layout;
use ui::window::Window;

use super::name::NameState;
use crate::content::furni_dialogs::MannequinLayouts;
use crate::modules::game_furni::dialog::Dialog;
use crate::modules::game_furni::slider::set_asset;
use crate::windows::dialog::named;

const FRAME_CONTENT: &str = "_CONTENT";
pub const PREVIEW: &str = "preview_image";
pub const NAME_FIELD: &str = "outfit_name_set";
const SHOWN_NAME: &str = "outfit_name_show";
const DESCRIPTION: &str = "description";
const SAVE_TEXT: &str = "mannequin.widget.savetext";
const CLUB_ICON: &str = "club_icon";
const CLUB_ICON_STYLES: [i32; 2] = [13, 14];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    ControllerMain,
    ControllerSave,
    PeerMain,
    NoClub,
    WrongGender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Save,
    Wear,
    Configure,
    Back,
    GetClub,
    Name,
}

pub fn classify(path: &[String]) -> Option<Click> {
    const TARGETS: [(&str, Click); 8] = [
        ("header_button_close", Click::Close),
        ("ok_button", Click::Close),
        ("save_button", Click::Save),
        ("wear_button", Click::Wear),
        ("configure_button", Click::Configure),
        ("back_region", Click::Back),
        ("get_club_button", Click::GetClub),
        (NAME_FIELD, Click::Name),
    ];
    TARGETS.into_iter().find(|(name, _)| named(path, name)).map(|(_, click)| click)
}

#[derive(Debug, Clone, Copy)]
pub struct Viewer {
    pub controls_room: bool,
    pub same_gender: bool,
    pub has_level: bool,
}

impl Content {
    pub fn first(viewer: Viewer) -> Self {
        match (viewer.controls_room, viewer.same_gender, viewer.has_level) {
            (true, _, _) => Self::ControllerMain,
            (_, false, _) => Self::WrongGender,
            (_, _, false) => Self::NoClub,
            _ => Self::PeerMain,
        }
    }

    fn layout(self, layouts: &MannequinLayouts) -> &Layout {
        match self {
            Self::ControllerMain => &layouts.controller_main,
            Self::ControllerSave => &layouts.controller_save,
            Self::PeerMain => &layouts.peer_main,
            Self::NoClub => &layouts.no_club,
            Self::WrongGender => &layouts.wrong_gender,
        }
    }
}

pub fn frame(layouts: &MannequinLayouts) -> Window {
    Window::new(layouts.frame.root.clone())
}

pub struct Shown<'a> {
    pub content: Content,
    pub club_level: i32,
    pub saved_name: &'a str,
}

pub fn show_content(dialog: &mut Dialog, layouts: &MannequinLayouts, texts: &Variables, shown: &Shown) {
    let &Shown { content, club_level, saved_name } = shown;
    let window = &mut dialog.window;
    if let Some(holder) = window.root.find_tag_mut(FRAME_CONTENT) {
        holder.children = vec![content.layout(layouts).root.clone()];
    }
    if let Some(icon) = window.node_mut(CLUB_ICON) {
        let style = usize::try_from(club_level - 1).ok().and_then(|index| CLUB_ICON_STYLES.get(index));
        icon.visible = club_level != 0;
        icon.style = style.copied().unwrap_or(icon.style);
    }
    if content == Content::ControllerMain {
        set_asset(window, &["write_deco"], "small_pen");
    }
    if content == Content::ControllerSave {
        window.caption(DESCRIPTION, texts.get(SAVE_TEXT).unwrap_or_default());
    }
    if !saved_name.is_empty() {
        window.caption(SHOWN_NAME, format!("'{saved_name}'"));
    }
}

pub fn show_name_state(window: &mut Window, state: NameState) {
    if let Some(field) = window.node_mut(NAME_FIELD) {
        field.vars.insert("text_color".into(), state.color().into());
        field.vars.insert("italic".into(), if state == NameState::Hint { "true" } else { "false" }.into());
    }
}

pub fn hint(texts: &Variables) -> String {
    texts.get("mannequin.widget.set_name_hint").unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitors_need_the_gender_and_then_the_club_level() {
        let stranger = Viewer { controls_room: false, same_gender: false, has_level: false };
        assert_eq!(Content::first(Viewer { controls_room: true, ..stranger }), Content::ControllerMain);
        assert_eq!(Content::first(stranger), Content::WrongGender);
        assert_eq!(Content::first(Viewer { same_gender: true, ..stranger }), Content::NoClub);
        assert_eq!(Content::first(Viewer { same_gender: true, has_level: true, ..stranger }), Content::PeerMain);
    }

    #[test]
    fn clicks_find_their_button() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "", "back_region"])), Some(Click::Back));
        assert_eq!(classify(&path(&["", "", "wear_button", "_BTN_TEXT"])), Some(Click::Wear));
        assert_eq!(classify(&path(&["", "", "preview_image"])), None);
    }
}
