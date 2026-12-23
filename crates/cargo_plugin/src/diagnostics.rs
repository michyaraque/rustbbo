//! What cargo says while it builds, read line by line.

use std::io::{BufRead, BufReader, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use plugin_host::{Matter, Mistake};
use serde::Deserialize;

use crate::Trouble;

const OUR_WAY: &str = "write #[saved] over your struct instead of what serde has: it needs nothing in Cargo.toml";
/// What the compiler says of a button that is not asked anything, and how it is written.
const NOT_ASKED: &str = "expected `bool`, found `Response";
const ASKED: &str = "ask it what the player did, with `.clicked()` or `.changed()`: `if ui.button(\"Go\").clicked() {`";
/// How the name of an advice of clippy begins. What Rust itself warns about has no such name.
const ADVICE: &str = "clippy::";
/// How the hint that only leads to the page of an advice begins.
const LINK: &str = "for further information visit";

/// A line of cargo.
#[derive(Deserialize)]
#[serde(tag = "reason", rename_all = "kebab-case")]
pub enum Told {
    CompilerMessage {
        message: Diagnostic,
    },
    CompilerArtifact {
        filenames: Vec<PathBuf>,
    },
    #[serde(other)]
    Other,
}

/// Something the compiler or clippy found.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Diagnostic {
    message: String,
    level: Level,
    code: Option<Code>,
    rendered: Option<String>,
    spans: Vec<Span>,
    children: Vec<Hint>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Level {
    Error,
    Warning,
    Help,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Hint {
    message: String,
    level: Level,
    #[serde(default)]
    spans: Vec<Change>,
}

/// A place of the code and what to write there instead.
#[derive(Deserialize)]
struct Change {
    suggested_replacement: Option<String>,
}

impl Hint {
    fn is_useful(&self) -> bool {
        self.level == Level::Help && !self.message.is_empty() && !self.message.starts_with(LINK)
    }

    fn told(&self) -> String {
        match self.spans.as_slice() {
            [Change { suggested_replacement: Some(better) }] if !better.trim().is_empty() => {
                format!("{}: `{}`", self.message, better.trim())
            }
            _ => self.message.clone(),
        }
    }
}

#[derive(Deserialize)]
struct Span {
    file_name: String,
    line_start: u32,
    is_primary: bool,
    label: Option<String>,
}

/// What has to be done about what was found.
#[derive(Debug, PartialEq, Eq)]
pub enum Finding {
    /// It does not build, or it is surely a mistake.
    Wrong,
    /// It works, and it could be written in a better way.
    Advice(Mistake),
}

impl Diagnostic {
    /// Whether it is about serde, which the plugin does not have and does not need.
    fn wants_serde(&self) -> bool {
        let is_missing =
            ["unresolved import", "cannot find", "unlinked crate", "can't find crate"].iter().any(|why| self.message.contains(why));
        let names = ["`serde`", "`Serialize`", "`Deserialize`"];
        is_missing && names.iter().any(|name| self.message.contains(name))
    }

    /// What to write in a plugin, when the compiler does not know it.
    fn our_way(&self) -> Option<&'static str> {
        if self.wants_serde() {
            return Some(OUR_WAY);
        }
        let label = self.spans.iter().find(|span| span.is_primary)?.label.as_deref()?;
        label.starts_with(NOT_ASKED).then_some(ASKED)
    }

    fn located(&self) -> Option<Mistake> {
        let span = self.spans.iter().find(|span| span.is_primary)?;
        let hint = || self.children.iter().find(|hint| hint.is_useful()).map(Hint::told);
        let hint = self.our_way().map(str::to_owned).or_else(hint);
        let message = hint.map_or_else(|| self.message.clone(), |hint| format!("{} ({hint})", self.message));
        Some(Mistake { message, file: span.file_name.replace('\\', "/"), line: span.line_start, matter: Matter::Build })
    }

    /// What does not let it build.
    pub fn mistake(&self) -> Option<Mistake> {
        self.located().filter(|_| self.level == Level::Error)
    }

    /// What it means for a plugin that is about to be shared. What only counts how many there were is nothing.
    pub fn finding(&self) -> Option<Finding> {
        let is_advice = self.code.as_ref().is_some_and(|code| code.code.starts_with(ADVICE));
        match self.level {
            Level::Error => Some(Finding::Wrong),
            Level::Warning if is_advice => self.located().map(Finding::Advice),
            Level::Warning => self.located().map(|_| Finding::Wrong),
            Level::Help | Level::Other => None,
        }
    }

    /// Shows it in the terminal as the compiler writes it.
    pub fn show(&self) {
        eprint!("{}", self.rendered.as_deref().unwrap_or_default());
        if let Some(way) = self.our_way() {
            eprintln!("{way}\n");
        }
    }
}

/// How cargo has to be asked for its messages, with colours when somebody reads them in a terminal.
pub fn format() -> &'static str {
    if std::io::stderr().is_terminal() { "json-diagnostic-rendered-ansi" } else { "json" }
}

/// Runs cargo and gives each thing it says, and how it ended.
pub fn follow(mut cargo: Command, mut each: impl FnMut(Told)) -> Result<ExitStatus, Trouble> {
    let mut running = cargo.stdout(Stdio::piped()).spawn().map_err(Trouble::file(Path::new("cargo")))?;
    let output = running.stdout.take().map(BufReader::new);
    for line in output.into_iter().flat_map(BufRead::lines).map_while(Result::ok) {
        if let Ok(told) = serde_json::from_str(&line) {
            each(told);
        }
    }
    running.wait().map_err(Trouble::file(Path::new("cargo")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Diagnostic {
        let Ok(Told::CompilerMessage { message }) = serde_json::from_str(line) else { panic!("it is a message") };
        message
    }

    #[test]
    fn an_error_keeps_its_place_and_its_advice() {
        let message = read(
            r#"{"reason":"compiler-message","message":{"message":"cannot find type `Wlk`","level":"error","rendered":"","spans":[
            {"file_name":"src\\other.rs","line_start":3,"is_primary":false},{"file_name":"src\\lib.rs","line_start":12,"is_primary":true}],
            "children":[{"message":"a struct with a similar name exists","level":"help"}]}}"#,
        );
        let mistake = message.mistake().expect("it is an error").to_string();
        assert_eq!(mistake, "src/lib.rs, line 12: cannot find type `Wlk` (a struct with a similar name exists)");
    }

    #[test]
    fn who_lacks_serde_is_told_what_to_write_instead() {
        let message = read(
            r#"{"reason":"compiler-message","message":{"message":"unresolved import `serde`","level":"error","rendered":"","spans":[
            {"file_name":"src/lib.rs","line_start":2,"is_primary":true}],"children":[{"message":"run `cargo add serde`","level":"help"}]}}"#,
        );
        let mistake = message.mistake().expect("it is an error").message;
        assert_eq!(mistake, format!("unresolved import `serde` ({OUR_WAY})"));
    }

    #[test]
    fn a_button_that_is_not_asked_anything_says_how_it_is_asked() {
        let message = read(
            r#"{"reason":"compiler-message","message":{"message":"mismatched types","level":"error","rendered":"","spans":[
            {"file_name":"src/lib.rs","line_start":9,"is_primary":true,"label":"expected `bool`, found `Response<'_, Button>`"}],"children":[]}}"#,
        );
        let mistake = message.mistake().expect("it is an error").message;
        assert!(mistake.contains("if ui.button(\"Go\").clicked() {"), "{mistake}");
    }

    #[test]
    fn what_cargo_says_besides_is_let_go() {
        assert!(matches!(serde_json::from_str(r#"{"reason":"build-finished","success":true}"#), Ok(Told::Other)));
        let counted = Diagnostic { message: "2 warnings emitted".into(), level: Level::Warning, ..Diagnostic::default() };
        assert_eq!((counted.mistake(), counted.finding()), (None, None));
    }

    #[test]
    fn only_the_advice_of_clippy_can_be_left_as_it_is() {
        let found = |level: &str, code: &str| {
            let line = format!(
                r#"{{"reason":"compiler-message","message":{{"message":"look","level":"{level}","code":{code},"rendered":null,"children":[
                {{"message":"for further information visit a page","level":"help"}},
                {{"message":"replace it with","level":"help","spans":[{{"suggested_replacement":"x.is_multiple_of(100)"}}]}}],
                "spans":[{{"file_name":"src/lib.rs","line_start":7,"is_primary":true}}]}}}}"#
            );
            read(&line).finding().expect("something to say")
        };
        let Finding::Advice(advice) = found("warning", r#"{"code":"clippy::manual_is_multiple_of"}"#) else { panic!("it is an advice") };
        assert_eq!(advice.to_string(), "src/lib.rs, line 7: look (replace it with: `x.is_multiple_of(100)`)");
        for (level, code) in [("warning", r#"{"code":"unused_variables"}"#), ("error", r#"{"code":"clippy::eq_op"}"#), ("error", "null")] {
            assert!(matches!(found(level, code), Finding::Wrong), "{level} {code}");
        }
    }
}
