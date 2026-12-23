mod words;

use plugins::actions::{Action, Argument, Asks, Missing, SMALL};
use plugins::phrases::{HOLE, Phrases};

use self::words::{Words, words};

fn filled(written: &str, values: &[&str]) -> String {
    values.iter().fold(written.to_owned(), |text, value| text.replacen(HOLE, value, 1))
}

fn wrong(words: &Words, word: &str, wanted: Asks) -> Option<String> {
    let written = match wanted {
        Asks::User | Asks::Bot | Asks::Pet | Asks::Furni => words.here,
        Asks::FurniClass => words.furni,
        Asks::Friend => words.friend,
        Asks::Color => words.color,
        Asks::Number { least, most } if most <= SMALL => {
            return Some(filled(words.between, &[word, &least.to_string(), &most.to_string()]));
        }
        Asks::Number { least: 0, .. } => words.positive,
        Asks::Number { .. } | Asks::Tile => words.whole,
        Asks::Decimal => words.decimal,
        Asks::Text => return None,
    };
    Some(filled(written, &[word]))
}

/// What the player is told when an action did not run, in their language: what is wrong and what to write. Nothing when it is not in
/// their hands.
pub fn told(language: &str, action: &Action, missing: &Missing, given: &Argument, phrases: &Phrases) -> Option<String> {
    let words = words(language);
    let usage = action.usage(|name| phrases.say(name)).map(|usage| filled(words.write, &[&usage]));
    match (missing, given) {
        (Missing::Other { word, wanted }, _) => {
            let wrong = wrong(words, word, *wanted);
            Some(wrong.into_iter().chain(usage).collect::<Vec<_>>().join(". ")).filter(|told| !told.is_empty())
        }
        (Missing::Word, Argument::Nothing) => match action.parameters.first().map(|parameter| parameter.asks) {
            Some(Asks::User) => Some(words.user_first.to_owned()),
            Some(Asks::Furni) => Some(words.furni_first.to_owned()),
            _ => usage,
        },
        (Missing::Word, Argument::Words(_)) => usage,
        (Missing::Word, _) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use plugins::actions::{Parameter, Place};
    use plugins::phrases::LANGUAGES;

    use super::*;

    fn timer(asks: Asks) -> Action {
        let parameters = vec![Parameter { name: "minutes".into(), asks, is_optional: false }];
        Action { places: vec![Place::Command("timer".into())].into(), parameters: parameters.into(), ..Action::default() }
    }

    #[test]
    fn a_command_written_badly_is_explained_in_the_language_of_the_player() {
        let phrases = Phrases::new(BTreeMap::from([("minutes".to_owned(), "minutos".to_owned())]));
        let action = timer(Asks::Number { least: 0, most: i64::from(u32::MAX) });
        let told = |missing: Missing, given: Argument| told("es", &action, &missing, &given, &phrases);
        assert_eq!(told(Missing::Word, Argument::Words(String::new())).as_deref(), Some("Escribe :timer <minutos>"));
        let wrong = Missing::Other { word: "doce".into(), wanted: action.parameters[0].asks };
        let expected = "\"doce\" no es un número entero de 0 o más. Escribe :timer <minutos>";
        assert_eq!(told(wrong, Argument::Words("doce".into())).as_deref(), Some(expected));
    }

    #[test]
    fn a_key_without_anybody_selected_says_what_to_do() {
        let told = told("en", &timer(Asks::User), &Missing::Word, &Argument::Nothing, &Phrases::default());
        assert_eq!(told.as_deref(), Some("Click on a user first"));
    }

    #[test]
    fn every_language_has_its_own_words_with_the_same_holes() {
        let holes = |text: &str| text.matches(HOLE).count();
        for language in LANGUAGES {
            let own = words(language);
            assert_eq!(own == words("en"), language == "en", "{language}");
            assert_eq!((holes(own.write), holes(own.here), holes(own.positive), holes(own.between)), (1, 1, 1, 3), "{language}");
        }
    }
}
