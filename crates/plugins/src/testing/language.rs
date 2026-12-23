use std::path::PathBuf;

use super::Client;
use crate::phrases::{Flaw, LANGUAGES, MAIN_LANGUAGE, Phrases, Read, read};
use crate::program::Program;

/// A file of the plugin whose tests are running.
pub(super) fn file(name: &str) -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default().join(name)
}

/// How the plugin says its texts in a language, or what is wrong in its file. In English it may have none.
fn phrases(language: &str) -> Result<Phrases, String> {
    let name = format!("texts/{language}.json");
    match std::fs::read(file(&name)) {
        Ok(text) => {
            let Read { texts, flaws } = read(&text);
            flaws.first().map_or(Ok(Phrases::new(texts)), |Flaw { line, message }| Err(format!("{name}, line {line}: {message}")))
        }
        Err(_) if language == MAIN_LANGUAGE => Ok(Phrases::default()),
        Err(why) => Err(format!("{name} cannot be read: {why}")),
    }
}

impl<P: Program> Client<P> {
    /// The hotel is in another language from now on, such as `es`: what the plugin shows is translated with its `texts/es.json`.
    #[track_caller]
    pub fn hotel_speaks(&mut self, language: &str) {
        self.speaks_in(language);
        self.redraw();
    }

    #[track_caller]
    pub(super) fn speaks_in(&mut self, language: &str) {
        let Some(known) = LANGUAGES.into_iter().find(|known| *known == language) else {
            panic!("no hotel speaks \"{language}\": there are {}", LANGUAGES.join(", "));
        };
        match phrases(known) {
            Ok(phrases) => {
                let mut world = self.world();
                (world.phrases, world.language) = (phrases, known);
            }
            Err(why) => panic!("{why}"),
        }
    }
}
