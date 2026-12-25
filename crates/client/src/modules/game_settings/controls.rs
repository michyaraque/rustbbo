use super::place::Section;
use crate::engine::keybinds::Shortcut;
use crate::engine::options::Switch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Graphics,
    Sound,
    Chat,
    Controls,
    Room,
    Privacy,
    Account,
    Updates,
}

impl Page {
    pub const ALL: [Page; 8] =
        [Self::Graphics, Self::Sound, Self::Chat, Self::Controls, Self::Room, Self::Privacy, Self::Account, Self::Updates];

    pub fn available() -> &'static [Page] {
        let hidden = usize::from(platform::RUNS_IN_A_PAGE);
        &Self::ALL[..Self::ALL.len() - hidden]
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Graphics => "graphics",
            Self::Sound => "sound",
            Self::Chat => "chat",
            Self::Controls => "controls",
            Self::Room => "room",
            Self::Privacy => "privacy",
            Self::Account => "account",
            Self::Updates => "updates",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Graphics => "forum_forum_list1",
            Self::Sound => "reward_track_tasks_dance",
            Self::Chat => "reward_track_tasks_chat_with_someone",
            Self::Controls => "dialog_icons_keyboard",
            Self::Room => "reward_track_tasks_move_item",
            Self::Privacy => "collectables_lock_closed",
            Self::Account => "reward_track_tasks_wear_badge",
            Self::Updates => "reward_track_tasks_place_item",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    WindowMode,
    FrameLimit,
    BackgroundRate,
    InterfaceScale,
    RoomLights,
    GraphicsApi,
    AudioDevice,
    ChatMode,
    ReadLanguage,
    SendLanguage,
    KeyboardLayout,
    OnlineNotice,
    UpdateLook,
    UpdateDownload,
}

impl Choice {
    const ALL: [Choice; 14] = [
        Self::WindowMode,
        Self::FrameLimit,
        Self::BackgroundRate,
        Self::InterfaceScale,
        Self::RoomLights,
        Self::GraphicsApi,
        Self::AudioDevice,
        Self::ChatMode,
        Self::ReadLanguage,
        Self::SendLanguage,
        Self::KeyboardLayout,
        Self::OnlineNotice,
        Self::UpdateLook,
        Self::UpdateDownload,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::WindowMode => "menu_window_mode",
            Self::FrameLimit => "menu_frame_limit",
            Self::BackgroundRate => "menu_background_rate",
            Self::InterfaceScale => "menu_interface_scale",
            Self::RoomLights => "menu_room_lights",
            Self::GraphicsApi => "menu_graphics_api",
            Self::AudioDevice => "menu_audio_device",
            Self::ChatMode => "menu_chat_mode",
            Self::ReadLanguage => "menu_read_language",
            Self::SendLanguage => "menu_send_language",
            Self::KeyboardLayout => "menu_keyboard_layout",
            Self::OnlineNotice => "menu_online_notice",
            Self::UpdateLook => "menu_update_look",
            Self::UpdateDownload => "menu_update_download",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segments {
    BubbleWidth,
    ScrollSpeed,
}

impl Segments {
    const ALL: [Segments; 2] = [Self::BubbleWidth, Self::ScrollSpeed];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    ImageMemory,
    LightStrength,
    General,
    Interface,
    Furni,
    Trax,
    Wired,
}

impl Slider {
    const ALL: [Slider; 7] =
        [Self::ImageMemory, Self::LightStrength, Self::General, Self::Interface, Self::Furni, Self::Trax, Self::Wired];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    LogOut,
    VerifyPhone,
    Unlink(usize),
    AddWord,
    RemoveWord(usize),
    LookForUpdates,
    ShowUpdate,
    GoBack,
    OfferAgain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Reset,
    Page(Page),
    Added(u32),
    Menu(Choice),
    Segment(Segments, usize),
    Switch(Switch),
    Slider(Slider),
    Key(Shortcut),
    Button(Button),
    WordField,
}

pub const WORD_FIELD: &str = "word_input";
const CLOSE: &str = "header_button_close";
const RESET: &str = "reset";

impl Click {
    pub fn name(self) -> String {
        match self {
            Self::Close => CLOSE.into(),
            Self::Reset => RESET.into(),
            Self::WordField => WORD_FIELD.into(),
            Self::Page(page) => format!("page_{}", page as usize),
            Self::Added(id) => format!("added_{id}"),
            Self::Menu(choice) => choice.name().into(),
            Self::Segment(segments, index) => format!("segment_{}_{index}", segments as usize),
            Self::Switch(switch) => format!("switch_{}", switch as usize),
            Self::Slider(slider) => format!("slide_{}", slider as usize),
            Self::Key(shortcut) => format!("key_{}", shortcut as usize),
            Self::Button(Button::LogOut) => "button_log_out".into(),
            Self::Button(Button::VerifyPhone) => "button_phone".into(),
            Self::Button(Button::AddWord) => "button_add".into(),
            Self::Button(Button::LookForUpdates) => "button_update_look".into(),
            Self::Button(Button::ShowUpdate) => "button_update_show".into(),
            Self::Button(Button::GoBack) => "button_update_back".into(),
            Self::Button(Button::OfferAgain) => "button_update_offer".into(),
            Self::Button(Button::Unlink(index)) => format!("unlink_{index}"),
            Self::Button(Button::RemoveWord(index)) => format!("remove_{index}"),
        }
    }

    fn named(name: &str) -> Option<Self> {
        match name {
            CLOSE => return Some(Self::Close),
            RESET => return Some(Self::Reset),
            WORD_FIELD => return Some(Self::WordField),
            "button_log_out" => return Some(Self::Button(Button::LogOut)),
            "button_phone" => return Some(Self::Button(Button::VerifyPhone)),
            "button_add" => return Some(Self::Button(Button::AddWord)),
            "button_update_look" => return Some(Self::Button(Button::LookForUpdates)),
            "button_update_show" => return Some(Self::Button(Button::ShowUpdate)),
            "button_update_back" => return Some(Self::Button(Button::GoBack)),
            "button_update_offer" => return Some(Self::Button(Button::OfferAgain)),
            _ => {}
        }
        if let Some(choice) = Choice::named(name) {
            return Some(Self::Menu(choice));
        }
        let (kind, rest) = name.split_once('_')?;
        if kind == "segment" {
            let (segments, index) = rest.split_once('_')?;
            return Some(Self::Segment(*Segments::ALL.get(segments.parse::<usize>().ok()?)?, index.parse().ok()?));
        }
        if kind == "added" {
            return rest.parse().ok().map(Self::Added);
        }
        let index: usize = rest.parse().ok()?;
        Some(match kind {
            "page" => Self::Page(*Page::ALL.get(index)?),
            "switch" => Self::Switch(*Switch::ALL.get(index)?),
            "slide" => Self::Slider(*Slider::ALL.get(index)?),
            "key" => Self::Key(*Shortcut::ALL.get(index)?),
            "unlink" => Self::Button(Button::Unlink(index)),
            "remove" => Self::Button(Button::RemoveWord(index)),
            _ => return None,
        })
    }

    pub fn of(path: &[String]) -> Option<Self> {
        path.iter().rev().find_map(|name| Self::named(name))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    None,
    Menu { choice: Choice, items: Vec<String>, selected: usize },
    Segments { segments: Segments, labels: Vec<String>, selected: usize, available: usize },
    Switch { switch: Switch, on: bool },
    Slider { slider: Slider, position: f32, label: String },
    Key { shortcut: Shortcut, label: String, look: KeyLook },
    Button { button: Button, label: &'static str },
    Word { label: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyLook {
    Bound,
    Unbound,
    Waiting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Open,
    Locked,
}

impl Access {
    pub fn open_if(open: bool) -> Self {
        if open { Self::Open } else { Self::Locked }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Section(Section, &'static str),
    Setting { title: String, detail: String, control: Control, access: Access },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_click_is_found_by_its_name() {
        let mut clicks = vec![Click::Close, Click::Reset, Click::WordField, Click::Added(70_000), Click::Segment(Segments::ScrollSpeed, 2)];
        clicks.extend(Page::ALL.map(Click::Page));
        clicks.extend(Choice::ALL.map(Click::Menu));
        clicks.extend(Switch::ALL.map(Click::Switch));
        clicks.extend(Slider::ALL.map(Click::Slider));
        clicks.extend(Shortcut::ALL.map(Click::Key));
        let buttons = [
            Button::LogOut,
            Button::VerifyPhone,
            Button::Unlink(3),
            Button::AddWord,
            Button::RemoveWord(12),
            Button::LookForUpdates,
            Button::ShowUpdate,
            Button::GoBack,
            Button::OfferAgain,
        ];
        clicks.extend(buttons.map(Click::Button));
        for click in clicks {
            assert_eq!(Click::of(&["rows".into(), click.name(), "_BTN_TEXT".into()]), Some(click));
        }
        assert_eq!(Click::of(&["page".into(), "switch_99".into(), "segment_9_1".into()]), None);
    }
}
