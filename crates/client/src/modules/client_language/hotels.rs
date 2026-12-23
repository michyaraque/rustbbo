const HOTELS: [(&str, &str); 9] =
    [("en", "com"), ("fi", "fi"), ("de", "de"), ("fr", "fr"), ("nl", "nl"), ("pt", "com.br"), ("es", "es"), ("it", "it"), ("tr", "com.tr")];

pub fn hotel_of(language: &str) -> Option<&'static str> {
    HOTELS.iter().find(|(code, _)| code.eq_ignore_ascii_case(language)).map(|(_, hotel)| *hotel)
}

pub fn known() -> String {
    HOTELS.map(|(code, _)| code).join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_found_in_any_case() {
        assert_eq!((hotel_of("ES"), hotel_of("en"), hotel_of("pt")), (Some("es"), Some("com"), Some("com.br")));
        assert_eq!((hotel_of(""), hotel_of("xx")), (None, None));
        assert!(known().starts_with("en, fi"));
    }
}
