use crate::modules::game_chat::translate::engine::Language;

const TEXT: &str = "%text%";

pub fn copied(hotel: Option<&str>, text: &str) -> String {
    let said = match Language::for_hotel(hotel) {
        Language::Spanish => "%text% copiado",
        Language::German => "%text% kopiert",
        Language::French => "%text% copié",
        Language::Italian => "%text% copiato",
        Language::Portuguese => "%text% copiado",
        Language::Dutch => "%text% gekopieerd",
        Language::Finnish => "%text% kopioitu",
        Language::Turkish => "%text% kopyalandı",
        Language::English | Language::Polish | Language::Russian | Language::Swedish => "%text% copied",
    };
    said.replace(TEXT, text)
}
