//! The texts of a plugin in other languages: the files of `texts/`.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::overlay::{Drawing, Mark};
use crate::ui::{Figure, Kind, PartValue, Shape, Widget};

/// What stands for whatever changes in a text.
pub const HOLE: &str = "{}";

const LONGEST: usize = 10_000;
const MOST_HOLES: usize = 10;
const MOST_TEXTS: usize = 10_000;
const MOST_PATTERNS: usize = 500;

/// The language in which plugins are written, and the one that is shown when there is no other.
pub const MAIN_LANGUAGE: &str = "en";
/// The languages of the hotels, as the files of `texts/` are called.
pub const LANGUAGES: [&str; 9] = ["de", "en", "es", "fi", "fr", "it", "nl", "pt", "tr"];

/// Something wrong in a file of `texts/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flaw {
    /// Its line, where the first one is 1.
    pub line: u32,
    /// What is wrong and what to write.
    pub message: String,
}

/// A file of `texts/`: what can be used of it, and what is wrong.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// Each text of the plugin and how it is said.
    pub texts: BTreeMap<String, String>,
    /// What had to be left out.
    pub flaws: Vec<Flaw>,
}

/// The line of a file where a text is translated.
pub fn line_of(file: &str, written: &str) -> u32 {
    let key = serde_json::to_string(written).unwrap_or_default();
    let is_there = |line: &str| line.split_once(&key).is_some_and(|(_, rest)| rest.trim_start().starts_with(':'));
    file.lines().zip(1..).find(|(line, _)| is_there(line)).map_or(1, |(_, number)| number)
}

/// Reads a file of `texts/`. What is wrong is left out, so that it stays in English.
pub fn read(file: &[u8]) -> Read {
    let text = String::from_utf8_lossy(file);
    let text = text.trim_start_matches('\u{feff}');
    let written: Map<String, Value> = match serde_json::from_str(text) {
        Ok(written) => written,
        Err(e) => {
            let why = e.to_string();
            let why = why.split_once(" at line ").map_or(why.as_str(), |(why, _)| why);
            let advice = if why.starts_with("expected `,`") { ": the line before needs a comma at its end" } else { "" };
            let message = format!("this file is not good JSON, so nothing of it is used: {why}{advice}");
            return Read { texts: BTreeMap::new(), flaws: vec![Flaw { line: e.line().try_into().unwrap_or(1).max(1), message }] };
        }
    };
    let mut read = Read::default();
    for (written, said) in written {
        match said {
            Value::String(said) => _ = read.texts.insert(written, said),
            _ => read.flaws.push(Flaw {
                line: line_of(text, &written),
                message: format!("the translation of \"{written}\" has to be a text between quotes"),
            }),
        }
    }
    read
}

struct Pattern {
    written: Vec<String>,
    said: Vec<String>,
}

/// How the texts of a plugin are said in the language of the hotel.
///
/// `{}` stands for what changes in a text: `"{} users"` is also the translation of `"12 users"`.
#[derive(Default)]
pub struct Phrases {
    whole: BTreeMap<String, String>,
    patterns: Vec<Pattern>,
    choices: BTreeMap<&'static str, &'static str>,
}

fn pieces(text: &str) -> Vec<String> {
    text.split(HOLE).map(str::to_owned).collect()
}

impl Pattern {
    fn say(&self, text: &str) -> Option<String> {
        let (first, others) = self.written.split_first()?;
        let mut rest = text.strip_prefix(first.as_str())?;
        let mut filled = Vec::with_capacity(others.len());
        for (index, piece) in others.iter().enumerate() {
            let is_last = index + 1 == others.len();
            let at = if is_last {
                rest.len().checked_sub(piece.len()).filter(|&at| rest.is_char_boundary(at) && rest[at..] == **piece)?
            } else {
                rest.find(piece.as_str())?
            };
            filled.push(&rest[..at]);
            rest = &rest[at + piece.len()..];
        }
        let mut said = self.said.first()?.clone();
        for (index, piece) in self.said.iter().skip(1).enumerate() {
            said.push_str(filled.get(index).copied().unwrap_or_default());
            said.push_str(piece);
        }
        Some(said)
    }
}

impl Phrases {
    /// The same, with how the client says the names of what it has to choose from.
    pub fn with_choices(mut self, choices: impl IntoIterator<Item = (&'static str, &'static str)>) -> Self {
        self.choices.extend(choices);
        self
    }

    /// Each text of the plugin and how it is said. One that says nothing is not translated yet.
    pub fn new(texts: BTreeMap<String, String>) -> Self {
        let is_sane = |text: &String| text.len() <= LONGEST && text.matches(HOLE).count() <= MOST_HOLES;
        let is_said = |said: &String| !said.is_empty() && is_sane(said);
        let texts = texts.into_iter().filter(|(written, said)| is_sane(written) && is_said(said)).take(MOST_TEXTS);
        let (patterns, whole): (BTreeMap<_, _>, BTreeMap<_, _>) = texts.partition(|(written, _)| written.contains(HOLE));
        let mut patterns: Vec<Pattern> =
            patterns.iter().take(MOST_PATTERNS).map(|(written, said)| Pattern { written: pieces(written), said: pieces(said) }).collect();
        patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.written.iter().map(String::len).sum::<usize>()));
        Self { whole, patterns, choices: BTreeMap::new() }
    }

    /// A text in the language of the hotel, or as it is when it has no translation.
    pub fn say(&self, text: &str) -> String {
        self.find(text).unwrap_or_else(|| text.to_owned())
    }

    /// Says the name of something to choose from, which can be one of the client that the plugin has not translated.
    pub fn say_choice(&self, label: &str) -> String {
        self.find(label).or_else(|| self.choices.get(label).map(|said| (*said).to_owned())).unwrap_or_else(|| label.to_owned())
    }

    fn find(&self, text: &str) -> Option<String> {
        self.whole.get(text).cloned().or_else(|| self.patterns.iter().find_map(|pattern| pattern.say(text)))
    }

    fn change(&self, text: &mut String) {
        if let Some(said) = self.find(text) {
            *text = said;
        }
    }

    /// Translates what a window shows.
    pub fn translate(&self, widgets: &mut [Widget]) {
        for widget in widgets {
            self.change(&mut widget.tip);
            match &mut widget.kind {
                Kind::Text { text, .. } | Kind::ItalicText { text, .. } | Kind::Title(text) | Kind::Link(text) => self.change(text),
                Kind::Button { label, question } => {
                    self.change(label);
                    self.change(question);
                }
                Kind::Input { label, placeholder, .. } => {
                    self.change(label);
                    self.change(placeholder);
                }
                Kind::Choice { label, options, .. } | Kind::Radio { label, options, .. } => {
                    self.change(label);
                    options.iter_mut().for_each(|option| *option = self.say_choice(option));
                }
                Kind::Toggle { label, .. }
                | Kind::Slider { label, .. }
                | Kind::Number { label, .. }
                | Kind::Color { label, .. }
                | Kind::Progress { label, .. } => {
                    self.change(label);
                }
                Kind::Group { title, .. } => self.change(title),
                Kind::Tabs { heads, .. } => {
                    for head in heads {
                        self.change(&mut head.title);
                        self.change(&mut head.tip);
                    }
                }
                Kind::View { parts, .. } => {
                    for part in parts {
                        match &mut part.value {
                            PartValue::Text(text) | PartValue::Button { text: Some(text), .. } => self.change(text),
                            PartValue::Picked { options, .. } => options.iter_mut().for_each(|option| *option = self.say_choice(option)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            if let Some(inside) = widget.kind.inside_mut() {
                self.translate(inside);
            }
        }
    }

    /// Translates what is written in a canvas.
    pub fn translate_figures(&self, figures: &mut [Figure]) {
        for figure in figures {
            if let Shape::Text { text, .. } = &mut figure.shape {
                self.change(text);
            }
        }
    }

    /// Translates what is written over the room.
    pub fn translate_marks(&self, marks: &mut [Mark]) {
        for mark in marks {
            if let Drawing::Text { text, .. } = &mut mark.drawing {
                self.change(text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phrases(texts: &[(&str, &str)]) -> Phrases {
        Phrases::new(texts.iter().map(|(written, said)| ((*written).to_owned(), (*said).to_owned())).collect())
    }

    #[test]
    fn the_translations_of_a_plugin_have_a_limit() {
        let many = |hole: &'static str| (0..50_000).map(move |n| (format!("{n}{hole}"), "x".to_owned()));
        let long = ("{}".repeat(MOST_HOLES + 1), "x".to_owned());
        let phrases = Phrases::new(many("").chain(many("{}")).chain([long, ("a".repeat(LONGEST + 1), "x".to_owned())]).collect());
        assert!(phrases.whole.len() <= MOST_TEXTS && phrases.patterns.len() <= MOST_PATTERNS);
        assert!(phrases.patterns.iter().all(|pattern| pattern.written.len() <= MOST_HOLES + 1));
    }

    #[test]
    fn a_text_is_said_in_the_language_of_the_hotel() {
        let phrases = phrases(&[("On", "Encendida"), ("{} of {} users", "{} de {} usuarios"), ("Hello {}", "Hola {}")]);
        assert_eq!(phrases.say("On"), "Encendida");
        assert_eq!(phrases.say("3 of 12 users"), "3 de 12 usuarios");
        assert_eq!((phrases.say("Hello Pip"), phrases.say("Off")), ("Hola Pip".to_owned(), "Off".to_owned()));
        let phrases = phrases.with_choices([("On", "Puesta"), ("Red", "Rojo")]);
        assert_eq!((phrases.say_choice("On"), phrases.say_choice("Red")), ("Encendida".to_owned(), "Rojo".to_owned()));
        assert_eq!(phrases.say("Red"), "Red");
    }

    #[test]
    fn a_whole_text_wins_over_the_one_with_a_hole_and_an_empty_one_is_not_a_translation() {
        let phrases = phrases(&[("{} rooms", "{} salas"), ("1 rooms", "1 sala"), ("Off", "")]);
        assert_eq!((phrases.say("1 rooms"), phrases.say("2 rooms"), phrases.say("Off")), ("1 sala".into(), "2 salas".into(), "Off".into()));
    }

    #[test]
    fn what_is_wrong_in_a_file_has_its_line_and_the_rest_is_used() {
        let Read { texts, flaws } = read(b"{\n  \"On\": \"Encendida\",\n  \"Off\": 3\n}");
        assert_eq!((texts.len(), texts["On"].as_str()), (1, "Encendida"));
        assert_eq!(flaws, [Flaw { line: 3, message: "the translation of \"Off\" has to be a text between quotes".into() }]);
        let Read { texts, flaws } = read(b"{\n  \"On\": \"Encendida\"\n  \"Off\": \"Apagada\"\n}");
        assert!(texts.is_empty());
        assert!(flaws[0].line == 3 && flaws[0].message.ends_with("the line before needs a comma at its end"), "{flaws:?}");
    }
}
