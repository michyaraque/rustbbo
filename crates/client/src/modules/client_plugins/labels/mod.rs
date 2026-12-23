//! The choices of the client, such as sounds and keys, said in other languages for every plugin that shows them.

mod bubbles;
mod keys;
mod people;
mod places;
mod sounds;

/// The languages of the hotels besides English, in the order of the columns of the tables.
const LANGUAGES: [&str; 8] = ["es", "de", "fr", "it", "pt", "nl", "fi", "tr"];
const TABLES: [&[Row]; 5] = [sounds::ROWS, bubbles::ROWS, keys::ROWS, people::ROWS, places::ROWS];
/// The keys of the numbers are read the same everywhere.
const DIGITS: [Label; 10] = [
    ("Digit0", "0"),
    ("Digit1", "1"),
    ("Digit2", "2"),
    ("Digit3", "3"),
    ("Digit4", "4"),
    ("Digit5", "5"),
    ("Digit6", "6"),
    ("Digit7", "7"),
    ("Digit8", "8"),
    ("Digit9", "9"),
];

/// How a choice is written and how it is said.
type Label = (&'static str, &'static str);

/// How a choice is written and how it is said in each language.
type Row = (&'static str, [&'static str; LANGUAGES.len()]);

/// How the choices are said in a language. In one that has no column they stay in English.
pub fn labels(language: &str) -> impl Iterator<Item = Label> {
    let column = LANGUAGES.iter().position(|known| *known == language);
    let said = column.into_iter().flat_map(|column| TABLES.into_iter().flatten().map(move |(written, said)| (*written, said[column])));
    said.chain(DIGITS)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use plugins::prelude::*;

    use super::*;

    fn missing<T: Choice>(said: &BTreeMap<&str, &str>) -> Vec<String> {
        let is_same_everywhere = |label: &str| label.len() == 1 || label[1..].parse::<u8>().is_ok();
        let is_missing = |label: &String| !is_same_everywhere(label) && said.get(label.as_str()).is_none_or(|said| said.is_empty());
        T::OPTIONS.iter().map(|choice| choice.label().into_owned()).filter(is_missing).collect()
    }

    #[test]
    fn no_choice_is_left_in_english_in_any_language() {
        for language in LANGUAGES {
            let said = labels(language).collect();
            let left = [
                missing::<Sound>(&said),
                missing::<Volume>(&said),
                missing::<Bubble>(&said),
                missing::<Voice>(&said),
                missing::<Key>(&said),
                missing::<Modifier>(&said),
                missing::<Dance>(&said),
                missing::<Expression>(&said),
                missing::<Posture>(&said),
                missing::<Sign>(&said),
                missing::<Relationship>(&said),
                missing::<Gender>(&said),
                missing::<Page>(&said),
                missing::<ScreenPart>(&said),
                missing::<Zoom>(&said),
                missing::<RoomShow>(&said),
                missing::<Corner>(&said),
                missing::<Direction>(&said),
                missing::<Weekday>(&said),
            ];
            assert_eq!(left.concat(), Vec::<String>::new(), "write them in the tables of `labels`, for {language} and the others");
        }
    }

    #[test]
    fn a_choice_is_said_in_the_language_of_the_hotel() {
        let said = |language, wanted| labels(language).find(|(written, _)| *written == wanted).map(|(_, said)| said);
        assert_eq!((said("de", "Cuckoo clock"), said("fi", "Page up")), (Some("Kuckucksuhr"), Some("Page Up")));
        assert_eq!((said("en", "Cuckoo clock"), said("en", "Digit4"), said("tr", "F6")), (None, Some("4"), None));
    }
}
