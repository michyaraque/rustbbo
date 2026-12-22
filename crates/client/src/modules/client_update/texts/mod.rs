mod dutch;
mod english;
mod finnish;
mod french;
mod german;
mod italian;
mod portuguese;
mod spanish;
mod turkish;

use crate::modules::game_chat::translate::engine::Language;

#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub title: &'static str,
    pub available: &'static str,
    pub available_detail: &'static str,
    pub later: &'static str,
    pub see: &'static str,
    pub details: &'static str,
    pub versions: &'static str,
    pub size: &'static str,
    pub source: &'static str,
    pub notes: &'static str,
    pub no_notes: &'static str,
    pub not_now: &'static str,
    pub skip: &'static str,
    pub download: &'static str,
    pub web_page: &'static str,
    pub unsigned: &'static str,
    pub no_package: &'static str,
    pub downloading: &'static str,
    pub cancel: &'static str,
    pub ready: &'static str,
    pub ready_detail: &'static str,
    pub choose_install: &'static str,
    pub install: &'static str,
    pub install_what: &'static str,
    pub install_kept: &'static str,
    pub install_trial: &'static str,
    pub on_close: &'static str,
    pub install_now: &'static str,
    pub working: &'static str,
    pub working_detail: &'static str,
    pub problem: &'static str,
    pub close: &'static str,
    pub network: &'static str,
    pub damaged: &'static str,
    pub not_signed: &'static str,
    pub read_only: &'static str,
    pub busy: &'static str,
    pub replaced: &'static str,
    pub unusable: &'static str,
    pub files: &'static str,
    pub not_restored: &'static str,
    pub back: &'static str,
    pub back_detail: &'static str,
    pub bad_start: &'static str,
    pub bad_start_detail: &'static str,
    pub stay: &'static str,
    pub go_back: &'static str,
}

pub fn for_hotel(hotel: Option<&str>) -> &'static Texts {
    match Language::for_hotel(hotel) {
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

#[cfg(test)]
mod tests {
    use super::*;

    const HOTELS: [&str; 9] = ["com", "es", "de", "fr", "it", "com.br", "nl", "fi", "com.tr"];

    #[test]
    fn every_hotel_is_told_what_will_happen_in_its_own_language() {
        for (index, hotel) in HOTELS.iter().enumerate() {
            let texts = for_hotel(Some(hotel));
            assert!(HOTELS[..index].iter().all(|other| for_hotel(Some(other)) != texts), "{hotel} repeats another language");
            for (text, keys) in [
                (texts.available_detail, &["%new%", "%current%"][..]),
                (texts.versions, &["%new%", "%current%"]),
                (texts.size, &["%size%"]),
                (texts.source, &["%host%"]),
                (texts.install, &["%new%"]),
                (texts.install_what, &["%file%", "%new%"]),
                (texts.install_kept, &["%previous%"]),
                (texts.install_trial, &["%previous%"]),
                (texts.not_restored, &["%file%"]),
                (texts.back, &["%old%"]),
                (texts.back_detail, &["%file%", "%old%", "%new%"]),
                (texts.bad_start_detail, &["%old%"]),
            ] {
                assert!(keys.iter().all(|key| text.contains(key)), "{hotel}: {text}");
            }
        }
    }
}
