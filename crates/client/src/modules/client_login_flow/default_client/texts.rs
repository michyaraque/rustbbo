#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub choose: &'static str,
    pub chosen: &'static str,
    pub leave: &'static str,
}

const ENGLISH: Texts = Texts { choose: "Use as default client", chosen: "This is your default client", leave: "Stop using it" };
const SPANISH: Texts =
    Texts { choose: "Usar como cliente predeterminado", chosen: "Es tu cliente predeterminado", leave: "Dejar de usarlo" };
const GERMAN: Texts =
    Texts { choose: "Als Standard-Client verwenden", chosen: "Das ist dein Standard-Client", leave: "Nicht mehr verwenden" };
const FRENCH: Texts =
    Texts { choose: "Utiliser comme client par défaut", chosen: "C'est ton client par défaut", leave: "Ne plus l'utiliser" };
const ITALIAN: Texts = Texts { choose: "Usa come client predefinito", chosen: "È il tuo client predefinito", leave: "Non usarlo più" };
const PORTUGUESE: Texts = Texts { choose: "Usar como cliente padrão", chosen: "É o seu cliente padrão", leave: "Deixar de usar" };
const DUTCH: Texts = Texts { choose: "Als standaardclient gebruiken", chosen: "Dit is je standaardclient", leave: "Niet meer gebruiken" };
const FINNISH: Texts = Texts { choose: "Käytä oletusohjelmana", chosen: "Tämä on oletusohjelmasi", leave: "Lopeta käyttö" };
const TURKISH: Texts = Texts { choose: "Varsayılan istemci yap", chosen: "Varsayılan istemcin bu", leave: "Kullanmayı bırak" };

pub fn of(environment: &str) -> &'static Texts {
    match environment {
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
    fn every_environment_reads_it_in_its_own_language() {
        let environments = ["en", "es", "de", "fr", "it", "pt", "nl", "fi", "tr"];
        for (index, environment) in environments.iter().enumerate() {
            assert!(environments[..index].iter().all(|other| of(other) != of(environment)), "{environment}");
        }
        assert_eq!(of("s2"), of("en"));
    }
}
