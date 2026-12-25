use crate::modules::game_chat::translate::engine::Language;

pub fn disabled_in_room(hotel: Option<&str>) -> &'static str {
    match Language::for_hotel(hotel) {
        Language::Spanish => "La cámara está desactivada en esta sala.",
        Language::German => "Die Kamera ist in diesem Raum deaktiviert.",
        Language::French => "L'appareil photo est désactivé dans cet appart.",
        Language::Italian => "La fotocamera è disattivata in questa stanza.",
        Language::Portuguese => "A câmera está desativada neste quarto.",
        Language::Dutch => "De camera is uitgeschakeld in deze kamer.",
        Language::Finnish => "Kamera on poissa käytöstä tässä huoneessa.",
        Language::Turkish => "Kamera bu odada devre dışı.",
        Language::English | Language::Polish | Language::Russian | Language::Swedish => "The camera is turned off in this room.",
    }
}
