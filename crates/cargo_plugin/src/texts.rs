//! What is wrong in the languages of a plugin.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use plugin_host::{Matter, Mistake};
use plugins::catalogue::ENUMS;
use plugins::phrases::{self, Flaw, HOLE, LANGUAGES, MAIN_LANGUAGE, Phrases, Read};
use plugins::ui::words;

use crate::source::{Source, Text, plain};

const FOLDER: &str = "texts";
/// The texts a new plugin comes with. The author who changes the code does not have to know about them.
const SAMPLE: &str = include_str!("../template/texts/es.json");
/// The one a new plugin comes with.
const FIRST: &str = "es.json";
const VIEWS: &str = "views";
const MOST_NAMED: usize = 4;

/// What there is to say about the languages of a plugin.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Findings {
    /// What has to be fixed: a text that the player will not see translated although somebody did it.
    pub wrong: Vec<Mistake>,
    /// What may be on purpose, such as a text that stays in English.
    pub doubts: Vec<Mistake>,
}

fn finding(file: &str, line: u32, message: String) -> Mistake {
    Mistake { message, file: file.to_owned(), line, matter: Matter::Texts }
}

/// The text that was meant, when one is written almost like it.
fn meant<'t>(written: &str, texts: impl IntoIterator<Item = &'t str>) -> Option<&'t str> {
    let farthest = (written.chars().count() / 5).clamp(1, 6);
    let far = |text: &str| strsim::levenshtein(&text.to_lowercase(), &written.to_lowercase());
    texts.into_iter().map(|text| (far(text), text)).filter(|(far, _)| *far <= farthest).min().map(|(_, text)| text)
}

/// Whether there is something to translate, and not only what changes with a sign beside it, such as `x{}`.
fn has_words(text: &str) -> bool {
    text.split(|letter: char| !letter.is_alphabetic()).any(|word| word.chars().count() > 1)
}

/// What the views say: every text, and those that no field of the code changes.
#[derive(Default)]
struct Views {
    known: BTreeSet<String>,
    fixed: Vec<Text>,
}

impl Views {
    fn of(project: &Path) -> Self {
        let mut views = Self::default();
        for file in project.join(VIEWS).read_dir().into_iter().flatten().flatten() {
            let html = std::fs::read_to_string(file.path()).unwrap_or_default();
            views.add(&html, &format!("{VIEWS}/{}", file.file_name().to_string_lossy()));
        }
        views
    }

    fn add(&mut self, html: &str, file: &str) {
        let mut line = 1;
        for piece in html.split('<') {
            let (tag, text) = piece.split_once('>').unwrap_or((piece, ""));
            let said = text.trim();
            if said.chars().any(char::is_alphabetic) && !tag.starts_with("style") {
                self.known.insert(said.to_owned());
                if !tag.contains("id=") {
                    self.fixed.push(Text { text: said.to_owned(), file: file.to_owned(), line });
                }
            }
            line += u32::try_from(piece.matches('\n').count()).unwrap_or_default();
        }
    }
}

/// Whether the client itself has a choice with this name, such as a sound, which a plugin can say in its own way.
fn is_of_the_client(text: &str) -> bool {
    ENUMS.iter().flat_map(|list| list.choices).any(|choice| words(choice.name) == text)
}

struct Checked<'c> {
    source: &'c Source,
    views: Views,
    findings: Findings,
    sample: BTreeSet<String>,
}

impl Checked<'_> {
    fn is_known(&self, text: &str) -> bool {
        self.source.known.contains(text) || self.views.known.contains(text) || is_of_the_client(text)
    }

    /// Whether it is one of the texts with something in the place of what changes, such as "1 rooms" for `"{} rooms"`.
    fn is_one_of_many(&self, key: &str) -> bool {
        let shown = self.source.shown.iter().filter(|text| plain(&text.text).contains(HOLE));
        shown.into_iter().any(|text| {
            let once = Phrases::new([(plain(&text.text), format!("{HOLE}\n").repeat(plain(&text.text).matches(HOLE).count()))].into());
            let filled = once.say(key);
            let parts: Vec<&str> = filled.lines().collect();
            filled != key && parts.iter().all(|part| part.parse::<i64>().is_ok())
        })
    }

    fn is_sample(&self, key: &str) -> bool {
        self.sample.contains(key)
    }

    fn check_key(&mut self, file: &str, line: u32, key: &str, translated: &[&str]) {
        if self.is_known(key) || self.is_one_of_many(key) {
            return;
        }
        if plain(key) != key && self.is_known(&plain(key)) {
            let message = format!("write {HOLE} for what changes in the text: \"{}\" instead of \"{key}\"", plain(key));
            return self.findings.wrong.push(finding(file, line, message));
        }
        let without = self.source.shown.iter().map(|text| text.text.as_str()).filter(|text| !translated.contains(text));
        match meant(key, without) {
            Some(meant) => {
                let message = format!("the plugin has no text \"{key}\": did you mean \"{meant}\"?");
                self.findings.wrong.push(finding(file, line, message));
            }
            None if self.is_sample(key) => {}
            None => {
                let message = format!("the plugin has no text \"{key}\": take the line away, or write it as in the code");
                self.findings.doubts.push(finding(file, line, message));
            }
        }
    }

    fn check_said(&mut self, file: &str, line: u32, (key, said): (&str, &str)) {
        let holes = |text: &str| text.matches(HOLE).count();
        if plain(key).contains(HOLE) && plain(said) != said {
            let message = format!("write only {HOLE} for what changes in the translation, and not a name: \"{}\"", plain(said));
            self.findings.wrong.push(finding(file, line, message));
        } else if holes(said) > holes(&plain(key)) {
            let message = format!("the translation of \"{key}\" has {} times {HOLE}, and the text {}", holes(said), holes(key));
            self.findings.wrong.push(finding(file, line, message));
        }
    }

    fn missing(&self, translated: &[&str]) -> Vec<&Text> {
        let shown = self.source.shown.iter().chain(&self.views.fixed).filter(|text| has_words(&text.text));
        shown.filter(|text| !translated.contains(&text.text.as_str())).collect()
    }

    fn check_missing(&mut self, file: &str, translated: &[&str]) {
        let missing = self.missing(translated);
        if missing.is_empty() {
            return;
        }
        let named = missing.iter().take(MOST_NAMED).map(|Text { text, file, line }| format!("\"{text}\" ({file}, line {line})"));
        let mut named: Vec<String> = named.collect();
        if let Some(more) = missing.len().checked_sub(MOST_NAMED).filter(|more| *more > 0) {
            named.push(format!("and {more} more. `cargo plugin check --texts` lists them all"));
        }
        let message = format!("these have no translation and stay in English: {}", named.join(", "));
        self.findings.doubts.push(finding(file, 1, message));
    }

    fn check_file(&mut self, path: &Path, name: &str) {
        let file = format!("{FOLDER}/{name}");
        let language = name.strip_suffix(".json").filter(|language| LANGUAGES.contains(language));
        let Some(language) = language else {
            let message = format!(
                "no hotel has this language. Call the file as one of these: {}",
                LANGUAGES.map(|tag| format!("{tag}.json")).join(", ")
            );
            return self.findings.wrong.push(finding(&file, 1, message));
        };
        let bytes = std::fs::read(path).unwrap_or_default();
        let written = String::from_utf8_lossy(&bytes);
        let Read { texts, flaws } = phrases::read(&bytes);
        let is_unreadable = texts.is_empty() && !flaws.is_empty();
        self.findings.wrong.extend(flaws.into_iter().map(|Flaw { line, message }| finding(&file, line, message)));
        let translated = translated(&texts);
        for (key, said) in &texts {
            let line = phrases::line_of(&written, key);
            self.check_key(&file, line, key, &translated);
            self.check_said(&file, line, (key, said));
        }
        let is_begun = translated.is_empty() || translated.iter().any(|key| !self.is_sample(key) || self.is_known(key));
        if language == MAIN_LANGUAGE || is_unreadable {
            return;
        }
        if is_begun {
            self.check_missing(&file, &translated);
        } else {
            let message = "it only has the texts a new plugin comes with, and yours has others: translate them here, or delete the file. \
                           `cargo plugin check --texts` lists them";
            self.findings.doubts.push(finding(&file, 1, message.to_owned()));
        }
    }
}

/// The texts of a file that are already said in its language.
fn translated(texts: &BTreeMap<String, String>) -> Vec<&str> {
    texts.iter().filter(|(_, said)| !said.is_empty()).map(|(written, _)| written.as_str()).collect()
}

/// The files of `texts/` with their names.
fn files(project: &Path) -> Vec<(PathBuf, String)> {
    let found = project.join(FOLDER).read_dir().into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.is_file());
    let mut files: Vec<_> = found.filter_map(|path| Some((path.clone(), path.file_name()?.to_str()?.to_owned()))).collect();
    files.sort();
    files
}

impl<'s> Checked<'s> {
    fn of(project: &Path, source: &'s Source) -> Self {
        let sample = phrases::read(SAMPLE.as_bytes()).texts.into_keys().collect();
        Self { source, views: Views::of(project), findings: Findings::default(), sample }
    }
}

/// Looks at every file of `texts/` of a plugin.
pub fn check(project: &Path, source: &Source) -> Findings {
    let mut checked = Checked::of(project, source);
    for (path, name) in files(project) {
        checked.check_file(&path, &name);
    }
    checked.findings
}

/// Every text without a translation, by the file where it is missing, as the lines that go in it. Without any file, those of a
/// first one.
pub fn untranslated(project: &Path, source: &Source) -> Vec<(String, Vec<String>)> {
    let checked = Checked::of(project, source);
    let is_main = |name: &str| name.strip_suffix(".json") == Some(MAIN_LANGUAGE);
    let mut files: Vec<_> = files(project).into_iter().filter(|(_, name)| !is_main(name)).collect();
    if files.is_empty() {
        files.push((PathBuf::new(), FIRST.to_owned()));
    }
    let lines = |path: &Path| {
        let texts = phrases::read(&std::fs::read(path).unwrap_or_else(|_| b"{}".to_vec())).texts;
        let missing = checked.missing(&translated(&texts)).into_iter();
        let mut lines: Vec<String> = missing.map(|text| format!("  {}: \"\"", serde_json::Value::from(text.text.as_str()))).collect();
        lines.dedup();
        lines
    };
    files.into_iter().map(|(path, name)| (format!("{FOLDER}/{name}"), lines(&path))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = r#"
        fn panel(&mut self, ui: &mut Ui) {
            ui.toggle("Stand still", &mut self.is_still);
            ui.text(format!("{count} people"));
            ui.button("Go on");
            ui.button("Stop");
            ui.text(format!("x{count}"));
        }
    "#;

    fn told(files: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
        let name = std::thread::current().name().unwrap_or_default().replace(':', "-");
        let project = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir_all(project.join(FOLDER)).expect("a folder for the test");
        for (name, text) in files {
            std::fs::write(project.join(FOLDER).join(name), text).expect("a file");
        }
        let Findings { wrong, doubts } = check(&project, &Source::from_code(CODE));
        std::fs::remove_dir_all(&project).expect("the folder of the test");
        let written = |found: Vec<Mistake>| found.into_iter().map(|found| found.to_string()).collect();
        (written(wrong), written(doubts))
    }

    #[test]
    fn a_text_that_is_not_of_the_plugin_says_which_one_was_meant() {
        let file = "{\n  \"Stand stil\": \"Quieto\",\n  \"{count} people\": \"{} personas\",\n  \"Go on\": \"Seguir\",\n  \"Respect\": \"Respeto\",\n  \"Old thing\": \"Cosa\"\n}";
        let (wrong, doubts) = told(&[("es.json", file)]);
        let expected = [
            "texts/es.json, line 2: the plugin has no text \"Stand stil\": did you mean \"Stand still\"?",
            "texts/es.json, line 3: write {} for what changes in the text: \"{} people\" instead of \"{count} people\"",
        ];
        assert_eq!(wrong, expected);
        assert_eq!(
            doubts[0],
            "texts/es.json, line 6: the plugin has no text \"Old thing\": take the line away, or write it as in the code"
        );
        assert!(doubts[1].contains("stay in English: \"Stand still\" (src/lib.rs, line 3), \"{} people\""), "{doubts:?}");
    }

    #[test]
    fn the_texts_a_new_plugin_comes_with_are_not_of_the_author() {
        let (wrong, doubts) = told(&[("es.json", SAMPLE)]);
        assert_eq!((wrong.len(), doubts.len()), (0, 1), "the code has changed and nobody has translated anything: {doubts:?}");
        assert!(doubts[0].contains("translate them here, or delete the file"), "{doubts:?}");
        let begun = SAMPLE.replacen('{', "{ \"Go on\": \"Seguir\", \"Old thing\": \"Cosa\",", 1);
        let (wrong, doubts) = told(&[("es.json", &begun)]);
        assert_eq!((wrong.len(), doubts.len()), (0, 2), "{doubts:?}");
        assert!(doubts[0].contains("\"Old thing\"") && doubts[1].contains("stay in English"), "{doubts:?}");
    }

    #[test]
    fn one_of_many_can_be_said_in_its_own_way() {
        let file =
            r#"{ "Stop": "Parar", "{} people": "{} personas", "1 people": "1 persona", "Stand still": "Quieto", "Go on": "Seguir" }"#;
        assert_eq!(told(&[("es.json", file), ("en.json", r#"{ "1 people": "1 person" }"#)]), (Vec::new(), Vec::new()));
        let (wrong, doubts) = told(&[("en.json", r#"{ "one people": "1 person" }"#)]);
        assert_eq!(wrong.len() + doubts.len(), 1);
    }

    #[test]
    fn what_is_not_translated_is_listed_as_the_lines_that_are_missing() {
        let listed = untranslated(Path::new("nowhere"), &Source::from_code(CODE));
        assert_eq!(
            listed,
            [(
                "texts/es.json".to_owned(),
                ["Stand still", "{} people", "Go on", "Stop"].map(|text| format!("  \"{text}\": \"\"")).to_vec()
            )]
        );
    }

    #[test]
    fn the_texts_of_a_view_are_texts_of_the_plugin() {
        let mut views = Views::default();
        views.add("<div>\n  <p id=\"who\">Pip</p>\n  <p>Go on</p>\n</div>\n<style>p { color: red; }</style>", "views/a.html");
        assert_eq!(views.known.iter().collect::<Vec<_>>(), ["Go on", "Pip"]);
        assert_eq!(views.fixed, [Text { text: "Go on".into(), file: "views/a.html".into(), line: 3 }]);
    }

    #[test]
    fn what_cannot_be_read_is_wrong_and_nothing_else_is_said_of_it() {
        let (wrong, doubts) = told(&[("es.json", "{ \"Stop\": \"Parar\", }"), ("xx.json", "{}")]);
        assert!(wrong[0].starts_with("texts/es.json, line 1: this file is not good JSON"), "{wrong:?}");
        assert!(wrong[1].starts_with("texts/xx.json, line 1: no hotel has this language"), "{wrong:?}");
        assert_eq!((wrong.len(), doubts.len()), (2, 0));
    }

    #[test]
    fn a_translation_cannot_have_more_that_changes_than_its_text() {
        let file = r#"{ "Stop": "Parar {}", "{} people": "{count} personas", "Stand still": "Quieto", "Go on": "Seguir" }"#;
        let (wrong, doubts) = told(&[("es.json", file)]);
        assert_eq!((wrong.len(), doubts.len()), (2, 0), "{wrong:?} {doubts:?}");
        assert!(wrong.iter().any(|wrong| wrong.contains("has 1 times {}, and the text 0")), "{wrong:?}");
    }
}
