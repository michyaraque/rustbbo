use crate::modules::game_chat::translate::engine::Language;

#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub title: &'static str,
    pub question: &'static str,
    pub hint: &'static str,
    pub cancel: &'static str,
    pub log_out: &'static str,
    pub quit: &'static str,
}

const ENGLISH: Texts = Texts {
    title: "Leave",
    question: "Do you want to leave the hotel?",
    hint: "Logging out takes you to the login screen. Quitting closes the client.",
    cancel: "Cancel",
    log_out: "Log out",
    quit: "Quit",
};

const SPANISH: Texts = Texts {
    title: "Salir",
    question: "¿Quieres salir del hotel?",
    hint: "Cerrar sesión te lleva a la pantalla de acceso. Salir cierra el cliente.",
    cancel: "Cancelar",
    log_out: "Cerrar sesión",
    quit: "Salir",
};

const GERMAN: Texts = Texts {
    title: "Verlassen",
    question: "Möchtest du das Hotel verlassen?",
    hint: "Abmelden führt zum Anmeldebildschirm. Beenden schließt den Client.",
    cancel: "Abbrechen",
    log_out: "Abmelden",
    quit: "Beenden",
};

const FRENCH: Texts = Texts {
    title: "Quitter",
    question: "Voulez-vous quitter l'hôtel ?",
    hint: "La déconnexion ramène à l'écran de connexion. Quitter ferme le client.",
    cancel: "Annuler",
    log_out: "Déconnexion",
    quit: "Quitter",
};

const ITALIAN: Texts = Texts {
    title: "Esci",
    question: "Vuoi uscire dall'hotel?",
    hint: "Disconnetti ti porta alla schermata di accesso. Esci chiude il client.",
    cancel: "Annulla",
    log_out: "Disconnetti",
    quit: "Esci",
};

const PORTUGUESE: Texts = Texts {
    title: "Sair",
    question: "Quer sair do hotel?",
    hint: "Desconectar leva à tela de entrada. Sair fecha o cliente.",
    cancel: "Cancelar",
    log_out: "Desconectar",
    quit: "Sair",
};

const DUTCH: Texts = Texts {
    title: "Verlaten",
    question: "Wil je het hotel verlaten?",
    hint: "Uitloggen brengt je naar het inlogscherm. Afsluiten sluit de client.",
    cancel: "Annuleren",
    log_out: "Uitloggen",
    quit: "Afsluiten",
};

const FINNISH: Texts = Texts {
    title: "Poistu",
    question: "Haluatko poistua hotellista?",
    hint: "Uloskirjautuminen vie kirjautumisnäyttöön. Lopeta sulkee ohjelman.",
    cancel: "Peruuta",
    log_out: "Kirjaudu ulos",
    quit: "Lopeta",
};

const TURKISH: Texts = Texts {
    title: "Ayrıl",
    question: "Otelden ayrılmak istiyor musun?",
    hint: "Oturumu kapatınca giriş ekranına dönersin. Çıkış istemciyi kapatır.",
    cancel: "İptal",
    log_out: "Oturumu kapat",
    quit: "Çıkış",
};

pub fn for_hotel(hotel: Option<&str>) -> &'static Texts {
    match Language::for_hotel(hotel) {
        Language::Spanish => &SPANISH,
        Language::German => &GERMAN,
        Language::French => &FRENCH,
        Language::Italian => &ITALIAN,
        Language::Portuguese => &PORTUGUESE,
        Language::Dutch => &DUTCH,
        Language::Finnish => &FINNISH,
        Language::Turkish => &TURKISH,
        Language::English | Language::Polish | Language::Russian | Language::Swedish => &ENGLISH,
    }
}

impl Texts {
    pub fn captions(&self) -> [(&'static str, String); 6] {
        [
            ("exit_window", self.title.into()),
            ("question", self.question.into()),
            ("hint", self.hint.into()),
            ("cancel", self.cancel.into()),
            ("login", self.log_out.into()),
            ("quit", self.quit.into()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hotel_asks_in_its_own_language() {
        let hotels = ["com", "es", "de", "fr", "it", "com.br", "nl", "fi", "com.tr"];
        for (index, hotel) in hotels.iter().enumerate() {
            assert!(hotels[..index].iter().all(|other| for_hotel(Some(other)) != for_hotel(Some(hotel))), "{hotel}");
        }
    }
}
