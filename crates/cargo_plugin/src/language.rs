use plugins::phrases::LANGUAGES;

use crate::Trouble;

/// The hotel that speaks a language, as the client calls it.
pub fn hotel(language: &str) -> Result<&'static str, Trouble> {
    Ok(match language {
        "en" => "com",
        "es" => "es",
        "pt" => "com.br",
        "de" => "de",
        "fr" => "fr",
        "it" => "it",
        "nl" => "nl",
        "fi" => "fi",
        "tr" => "com.tr",
        _ => return Err(Trouble::Plain(format!("no hotel speaks {language}. There are {}", LANGUAGES.join(", ")))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_hotel() {
        assert!(LANGUAGES.iter().all(|language| hotel(language).is_ok()));
        assert!(hotel("xx").is_err_and(|e| e.to_string().contains("de, en, es")));
    }
}
