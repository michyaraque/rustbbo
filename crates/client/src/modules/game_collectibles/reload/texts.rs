#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub caption: &'static str,
    pub hint: &'static str,
}

const ENGLISH: Texts = Texts { caption: "Reload", hint: "Load your collectibles, avatars and chat styles again" };
const SPANISH: Texts = Texts { caption: "Recargar", hint: "Vuelve a cargar tus coleccionables, avatares y estilos de chat" };
const GERMAN: Texts = Texts { caption: "Neu laden", hint: "Lädt deine Sammlerstücke, Avatare und Chat-Stile neu" };
const FRENCH: Texts = Texts { caption: "Recharger", hint: "Recharge tes objets de collection, avatars et styles de chat" };
const ITALIAN: Texts = Texts { caption: "Ricarica", hint: "Ricarica i tuoi collezionabili, avatar e stili di chat" };
const PORTUGUESE: Texts = Texts { caption: "Recarregar", hint: "Recarrega seus colecionáveis, avatares e estilos de chat" };
const DUTCH: Texts = Texts { caption: "Herladen", hint: "Laadt je collectibles, avatars en chatstijlen opnieuw" };
const FINNISH: Texts = Texts { caption: "Päivitä", hint: "Lataa keräilytuotteesi, hahmosi ja chat-tyylisi uudelleen" };
const TURKISH: Texts = Texts { caption: "Yenile", hint: "Koleksiyonlarını, avatarlarını ve sohbet stillerini yeniden yükler" };

pub fn of(language: &str) -> &'static Texts {
    match language {
        "es" => &SPANISH,
        "de" => &GERMAN,
        "fr" => &FRENCH,
        "it" => &ITALIAN,
        "pt" => &PORTUGUESE,
        "nl" => &DUTCH,
        "fi" => &FINNISH,
        "tr" => &TURKISH,
        _ => &ENGLISH,
    }
}

#[cfg(test)]
mod tests {
    use super::of;

    #[test]
    fn every_language_has_its_own_words() {
        let languages = ["en", "es", "de", "fr", "it", "pt", "nl", "fi", "tr"];
        for (index, language) in languages.iter().enumerate() {
            assert!(languages[..index].iter().all(|other| of(other).caption != of(language).caption), "{language}");
        }
    }
}
