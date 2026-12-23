#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub hint: &'static str,
    of: &'static str,
}

const ENGLISH: Texts = Texts { hint: "Search by name or value", of: "of" };
const SPANISH: Texts = Texts { hint: "Buscar por nombre o valor", of: "de" };
const GERMAN: Texts = Texts { hint: "Nach Name oder Wert suchen", of: "von" };
const FRENCH: Texts = Texts { hint: "Chercher par nom ou valeur", of: "sur" };
const ITALIAN: Texts = Texts { hint: "Cerca per nome o valore", of: "di" };
const PORTUGUESE: Texts = Texts { hint: "Buscar por nome ou valor", of: "de" };
const DUTCH: Texts = Texts { hint: "Zoek op naam of waarde", of: "van" };
const FINNISH: Texts = Texts { hint: "Hae nimellä tai arvolla", of: "/" };
const TURKISH: Texts = Texts { hint: "Ad veya değere göre ara", of: "/" };

impl Texts {
    pub fn count(&self, found: usize, total: usize) -> String {
        format!("{found} {} {total}", self.of)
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
    fn every_language_has_its_own_hint() {
        let languages = ["en", "es", "de", "fr", "it", "pt", "nl", "fi", "tr"];
        for (index, language) in languages.iter().enumerate() {
            assert!(languages[..index].iter().all(|other| of(other).hint != of(language).hint), "{language}");
        }
        assert_eq!(of("es").count(5, 13), "5 de 13");
    }
}
