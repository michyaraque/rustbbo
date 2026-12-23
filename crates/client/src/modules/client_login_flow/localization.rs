use ahash::AHashMap;
use assets::gamedata::Variables;

pub const DEFAULT: &str = "default_localizations";
const FALLBACK: &str = "en";

pub struct Localization {
    sources: AHashMap<Box<str>, String>,
    texts: Variables,
    environment: Box<str>,
}

impl Localization {
    pub fn new(sources: AHashMap<Box<str>, String>) -> Self {
        let mut localization = Self { sources, texts: Variables::default(), environment: FALLBACK.into() };
        localization.load("");
        localization
    }

    pub fn load(&mut self, environment: &str) -> bool {
        let known = self.sources.contains_key(format!("{DEFAULT}_{environment}").as_str());
        self.environment = if known { environment } else { FALLBACK }.into();
        self.load_embedded(environment, true)
    }

    pub fn environment(&self) -> &str {
        &self.environment
    }

    fn load_embedded(&mut self, environment: &str, fall_back: bool) -> bool {
        let name = format!("{DEFAULT}_{environment}");
        if !self.sources.contains_key(name.as_str()) && environment != FALLBACK && fall_back {
            return self.load_embedded(FALLBACK, false);
        }
        if let Some(text) = self.sources.get(DEFAULT) {
            self.texts.merge_localization(text);
        }
        match self.sources.get(name.as_str()) {
            Some(text) => {
                self.texts.merge_localization(text);
                true
            }
            None => false,
        }
    }

    pub fn text(&self, key: &str) -> String {
        self.texts.get(key).unwrap_or_else(|| key.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> AHashMap<Box<str>, String> {
        [
            (DEFAULT, "shared=all"),
            ("default_localizations_en", "title=Sign In\nprompt=Login code"),
            ("default_localizations_es", "title=Entrar"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.to_string()))
        .collect()
    }

    #[test]
    fn starts_in_english_and_layers_the_environment_over_it() {
        let mut l = Localization::new(sources());
        assert_eq!((l.text("title"), l.text("shared")), ("Sign In".to_string(), "all".to_string()));
        assert!(l.load("es"));
        assert_eq!(l.environment(), "es");
        assert_eq!((l.text("title"), l.text("prompt")), ("Entrar".to_string(), "Login code".to_string()));
        assert!(l.load("xx"));
        assert_eq!(l.environment(), "en");
        assert_eq!(l.text("title"), "Sign In");
        assert_eq!(l.text("missing.key"), "missing.key");
    }
}
