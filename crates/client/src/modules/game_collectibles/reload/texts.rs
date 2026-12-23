#[derive(Debug, PartialEq, Eq)]
struct Counted {
    one: &'static str,
    many: &'static str,
}

const fn counted(one: &'static str, many: &'static str) -> Counted {
    Counted { one, many }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub caption: &'static str,
    pub hint: &'static str,
    pub nothing: &'static str,
    arrived: &'static str,
    kinds: [Counted; 4],
}

const ENGLISH: Texts = Texts {
    caption: "Reload",
    hint: "Load your collectibles, avatars and chat styles again",
    nothing: "There are no new collectibles",
    arrived: "New:",
    kinds: [counted("collectible", "collectibles"), counted("avatar", "avatars"), counted("chat style", "chat styles"), counted("reward", "rewards")],
};
const SPANISH: Texts = Texts {
    caption: "Recargar",
    hint: "Vuelve a cargar tus coleccionables, avatares y estilos de chat",
    nothing: "No hay coleccionables nuevos",
    arrived: "Nuevo:",
    kinds: [
        counted("coleccionable", "coleccionables"),
        counted("avatar", "avatares"),
        counted("estilo de chat", "estilos de chat"),
        counted("recompensa", "recompensas"),
    ],
};
const GERMAN: Texts = Texts {
    caption: "Neu laden",
    hint: "Lädt deine Sammlerstücke, Avatare und Chat-Stile neu",
    nothing: "Es gibt keine neuen Sammlerstücke",
    arrived: "Neu:",
    kinds: [counted("Sammlerstück", "Sammlerstücke"), counted("Avatar", "Avatare"), counted("Chat-Stil", "Chat-Stile"), counted("Belohnung", "Belohnungen")],
};
const FRENCH: Texts = Texts {
    caption: "Recharger",
    hint: "Recharge tes objets de collection, avatars et styles de chat",
    nothing: "Il n'y a pas de nouvel objet de collection",
    arrived: "Nouveau :",
    kinds: [
        counted("objet de collection", "objets de collection"),
        counted("avatar", "avatars"),
        counted("style de chat", "styles de chat"),
        counted("récompense", "récompenses"),
    ],
};
const ITALIAN: Texts = Texts {
    caption: "Ricarica",
    hint: "Ricarica i tuoi collezionabili, avatar e stili di chat",
    nothing: "Non ci sono nuovi collezionabili",
    arrived: "Novità:",
    kinds: [counted("collezionabile", "collezionabili"), counted("avatar", "avatar"), counted("stile di chat", "stili di chat"), counted("ricompensa", "ricompense")],
};
const PORTUGUESE: Texts = Texts {
    caption: "Recarregar",
    hint: "Recarrega seus colecionáveis, avatares e estilos de chat",
    nothing: "Não há colecionáveis novos",
    arrived: "Novidades:",
    kinds: [
        counted("colecionável", "colecionáveis"),
        counted("avatar", "avatares"),
        counted("estilo de chat", "estilos de chat"),
        counted("recompensa", "recompensas"),
    ],
};
const DUTCH: Texts = Texts {
    caption: "Herladen",
    hint: "Laadt je collectibles, avatars en chatstijlen opnieuw",
    nothing: "Er zijn geen nieuwe collectibles",
    arrived: "Nieuw:",
    kinds: [counted("collectible", "collectibles"), counted("avatar", "avatars"), counted("chatstijl", "chatstijlen"), counted("beloning", "beloningen")],
};
const FINNISH: Texts = Texts {
    caption: "Päivitä",
    hint: "Lataa keräilytuotteesi, hahmosi ja chat-tyylisi uudelleen",
    nothing: "Ei uusia keräilytuotteita",
    arrived: "Uutta:",
    kinds: [counted("keräilytuote", "keräilytuotetta"), counted("hahmo", "hahmoa"), counted("chat-tyyli", "chat-tyyliä"), counted("palkinto", "palkintoa")],
};
const TURKISH: Texts = Texts {
    caption: "Yenile",
    hint: "Koleksiyonlarını, avatarlarını ve sohbet stillerini yeniden yükler",
    nothing: "Yeni koleksiyon ürünü yok",
    arrived: "Yeni:",
    kinds: [counted("koleksiyon ürünü", "koleksiyon ürünü"), counted("avatar", "avatar"), counted("sohbet stili", "sohbet stili"), counted("ödül", "ödül")],
};

impl Texts {
    pub fn arrived(&self, amounts: [usize; 4]) -> String {
        let parts: Vec<String> = amounts
            .into_iter()
            .zip(&self.kinds)
            .filter(|(amount, _)| *amount > 0)
            .map(|(amount, kind)| format!("{amount} {}", if amount == 1 { kind.one } else { kind.many }))
            .collect();
        format!("{} {}", self.arrived, parts.join(", "))
    }
}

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

    #[test]
    fn only_what_arrived_is_counted() {
        assert_eq!(of("es").arrived([0, 1, 2, 0]), "Nuevo: 1 avatar, 2 estilos de chat");
        assert_eq!(of("en").arrived([3, 0, 0, 1]), "New: 3 collectibles, 1 reward");
    }
}
