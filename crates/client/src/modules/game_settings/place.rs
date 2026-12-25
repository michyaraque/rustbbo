use super::controls::Page;

const LINK: &str = "settings/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Screen,
    Interface,
    Lighting,
    Performance,
    Volume,
    Behaviour,
    Bubbles,
    Translation,
    Keyboard,
    Shortcuts,
    Avatars,
    Wired,
    Friends,
    Session,
    Accounts,
    Words,
    Options,
    Previous,
}

impl Section {
    const ALL: [Section; 18] = [
        Self::Screen,
        Self::Interface,
        Self::Lighting,
        Self::Performance,
        Self::Volume,
        Self::Behaviour,
        Self::Bubbles,
        Self::Translation,
        Self::Keyboard,
        Self::Shortcuts,
        Self::Avatars,
        Self::Wired,
        Self::Friends,
        Self::Session,
        Self::Accounts,
        Self::Words,
        Self::Options,
        Self::Previous,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Screen => "screen",
            Self::Interface => "interface",
            Self::Lighting => "lighting",
            Self::Performance => "performance",
            Self::Volume => "volume",
            Self::Behaviour => "behaviour",
            Self::Bubbles => "bubbles",
            Self::Translation => "translation",
            Self::Keyboard => "keyboard",
            Self::Shortcuts => "shortcuts",
            Self::Avatars => "avatars",
            Self::Wired => "wired",
            Self::Friends => "friends",
            Self::Session => "session",
            Self::Accounts => "accounts",
            Self::Words => "words",
            Self::Options => "options",
            Self::Previous => "previous",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub page: Page,
    pub section: Option<Section>,
}

impl Place {
    pub fn linked(link: &str) -> Option<Self> {
        let (page, section) = link.strip_prefix(LINK).map(|rest| rest.split_once('/').unwrap_or((rest, "")))?;
        let page = Page::available().iter().copied().find(|known| known.slug() == page)?;
        Some(Self { page, section: Section::ALL.into_iter().find(|known| known.slug() == section) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::notification::LIGHT_SETTINGS_LINK;

    #[test]
    fn a_link_opens_any_page_and_points_at_any_section() {
        let place = |page, section| Some(Place { page, section });
        assert_eq!(Place::linked(LIGHT_SETTINGS_LINK), place(Page::Graphics, Some(Section::Lighting)));
        assert_eq!(Place::linked("settings/sound"), place(Page::Sound, None));
        assert_eq!(Place::linked("settings/chat/nowhere"), place(Page::Chat, None));
        assert_eq!([Place::linked("settings/nowhere"), Place::linked("navigator/search")], [None, None]);
        assert!(Page::ALL.iter().all(|page| Page::ALL.iter().filter(|other| other.slug() == page.slug()).count() == 1));
    }
}
