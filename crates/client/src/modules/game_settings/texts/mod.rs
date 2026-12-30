mod dutch;
mod english;
mod finnish;
mod french;
mod german;
mod italian;
mod portuguese;
mod spanish;
mod turkish;
mod updates;

pub use self::updates::UpdateTexts;
use super::controls;
use crate::engine::keybinds::Shortcut;
use crate::modules::game_chat::translate::engine::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub title: &'static str,
    pub detail: &'static str,
}

const fn entry(title: &'static str, detail: &'static str) -> Entry {
    Entry { title, detail }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub name: &'static str,
    pub hint: &'static str,
    pub summary: &'static str,
}

const fn page(name: &'static str, hint: &'static str, summary: &'static str) -> Page {
    Page { name, hint, summary }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub title: &'static str,
    pub applied: &'static str,
    pub reset: &'static str,
    pub tip: Entry,
    pub pages: [Page; 7],
    pub screen: &'static str,
    pub interface: &'static str,
    pub performance: &'static str,
    pub volume: &'static str,
    pub behaviour: &'static str,
    pub bubbles: &'static str,
    pub translation: &'static str,
    pub keyboard: &'static str,
    pub shortcuts: &'static str,
    pub avatars: &'static str,
    pub wired: &'static str,
    pub friends: &'static str,
    pub session: &'static str,
    pub accounts: &'static str,
    pub words: &'static str,
    pub window_mode: Entry,
    pub vsync: Entry,
    pub frame_limit: Entry,
    pub background_rate: Entry,
    pub scale: Entry,
    pub graphics_api: Entry,
    pub image_memory: Entry,
    pub performance_panel: Entry,
    pub lighting: &'static str,
    pub room_lights: Entry,
    pub room_light_modes: [&'static str; 3],
    pub light_strength: Entry,
    pub avatar_volume: Entry,
    pub windowed: &'static str,
    pub fullscreen: &'static str,
    pub monitor: &'static str,
    pub unlimited: &'static str,
    pub unchanged: &'static str,
    pub automatic: &'static str,
    pub video_memory: &'static str,
    pub volume_general: Entry,
    pub volume_interface: Entry,
    pub volume_furni: Entry,
    pub volume_trax: Entry,
    pub volume_wired: Entry,
    pub silence: &'static str,
    pub mute_in_background: Entry,
    pub audio_device: Entry,
    pub default_device: &'static str,
    pub chat_mode: Entry,
    pub free_flow: &'static str,
    pub line_by_line: &'static str,
    pub bubble_width: Entry,
    pub widths: [&'static str; 3],
    pub scroll_speed: Entry,
    pub speeds: [&'static str; 3],
    pub translator: Entry,
    pub incoming: Entry,
    pub read: Entry,
    pub outgoing: Entry,
    pub send: Entry,
    pub keyboard_layout: Entry,
    pub shortcut: [Entry; Shortcut::ALL.len()],
    pub unbound: &'static str,
    pub press_key: &'static str,
    pub camera_follow: Entry,
    pub click_through: Entry,
    pub wired_warning: Entry,
    pub invites: Entry,
    pub online: Entry,
    pub online_choices: [&'static str; 3],
    pub log_out: Entry,
    pub log_out_button: &'static str,
    pub phone: Entry,
    pub phone_button: &'static str,
    pub accounts_loading: &'static str,
    pub accounts_none: Entry,
    pub unlink: &'static str,
    pub unlink_title: &'static str,
    pub unlink_confirm: &'static str,
    pub unlink_success: &'static str,
    pub unlink_locked: &'static str,
    pub unlink_last: &'static str,
    pub unlink_failed: &'static str,
    pub add_word: Entry,
    pub add: &'static str,
    pub remove: &'static str,
    pub updates: &'static UpdateTexts,
}

impl Texts {
    pub fn page(&self, page: controls::Page) -> Page {
        self.pages.get(page as usize).copied().unwrap_or(self.updates.page)
    }
}

pub fn of(language: Language) -> &'static Texts {
    match language {
        Language::Spanish => &spanish::TEXTS,
        Language::German => &german::TEXTS,
        Language::French => &french::TEXTS,
        Language::Italian => &italian::TEXTS,
        Language::Portuguese => &portuguese::TEXTS,
        Language::Dutch => &dutch::TEXTS,
        Language::Finnish => &finnish::TEXTS,
        Language::Turkish => &turkish::TEXTS,
        Language::English | Language::Polish | Language::Russian | Language::Swedish => &english::TEXTS,
    }
}

pub fn for_hotel(hotel: Option<&str>) -> &'static Texts {
    of(Language::for_hotel(hotel))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOTELS: [&str; 9] = ["com", "es", "de", "fr", "it", "com.br", "nl", "fi", "com.tr"];

    #[test]
    fn every_hotel_reads_the_settings_in_its_own_language() {
        for (index, hotel) in HOTELS.iter().enumerate() {
            let texts = for_hotel(Some(hotel));
            assert!(HOTELS[..index].iter().all(|other| for_hotel(Some(other)) != texts), "{hotel} repeats another language");
            assert!(texts.unlink_confirm.contains("%provider%"), "{hotel}");
            assert!(texts.video_memory.contains("%size%"), "{hotel}");
        }
    }
}
