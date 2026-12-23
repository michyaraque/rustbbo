//! What the code of a plugin says, read without building it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::str::FromStr;

use plugins::phrases::HOLE;
use proc_macro2::{Delimiter, TokenStream, TokenTree};

const CODE: &str = "src";
const EXTENSION: &str = "rs";
/// The file or the folder with the tests of a module, whose texts nobody reads.
const TESTS: &str = "tests";

/// The methods of a window, of a view and of what is drawn over the room whose texts the player reads.
const SHOWN: [&str; 20] = [
    "button",
    "choice",
    "color",
    "confirm",
    "group",
    "input",
    "link",
    "none",
    "open_tab",
    "pick",
    "pick_text",
    "placeholder",
    "progress",
    "radio",
    "slider",
    "tab",
    "text",
    "tip",
    "title",
    "toggle",
];

/// The calls whose texts the player reads.
const TOLD: [(&str, &[&str]); 4] = [
    ("Hotel", &["translate"]),
    ("Chat", &["notice", "notice_with"]),
    ("Notifications", &["show", "show_with", "alert"]),
    ("Windows", &["confirm", "ask"]),
];

/// The places and the questions, whose texts the player reads.
const PLACES: [&str; 8] = ["ask", "confirm", "label", "menu", "panel", "tab", "toolbar", "window"];
const TOOLBAR: &str = "toolbar";
const COMMAND: &str = "command";
const WEB: &str = "Web";
const ASKED: [&str; 3] = ["ask", "send", "send_json"];

/// A text of the code and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    pub file: String,
    pub line: u32,
}

/// What the code of a plugin says.
#[derive(Debug, Default)]
pub struct Source {
    /// Every text between quotes, with `{}` where it changes, and every name as it is shown.
    pub known: BTreeSet<String>,
    /// The texts the player reads, once each one.
    pub shown: Vec<Text>,
    /// The addresses it asks for.
    pub addresses: Vec<Text>,
}

/// A text of `format!` as it is translated: whatever changes is `{}`.
pub fn plain(written: &str) -> String {
    let mut plain = String::with_capacity(written.len());
    let mut letters = written.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '{' | '}' if letters.peek() == Some(&letter) => {
                letters.next();
                plain.push(letter);
            }
            '{' => {
                letters.by_ref().take_while(|letter| *letter != '}').for_each(drop);
                plain.push_str(HOLE);
            }
            _ => plain.push(letter),
        }
    }
    plain
}

/// The text of a literal, when it is one.
fn text_of(token: &TokenTree) -> Option<String> {
    let TokenTree::Literal(literal) = token else { return None };
    syn::parse_str::<syn::LitStr>(&literal.to_string()).ok().map(|text| text.value())
}

pub fn is_mark(token: Option<&TokenTree>, mark: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == mark)
}

pub fn name_of(token: Option<&TokenTree>) -> Option<String> {
    if let Some(TokenTree::Ident(name)) = token { Some(name.to_string()) } else { None }
}

pub fn inside(token: Option<&TokenTree>, delimiter: Delimiter) -> Option<Vec<TokenTree>> {
    match token {
        Some(TokenTree::Group(group)) if group.delimiter() == delimiter => Some(group.stream().into_iter().collect()),
        _ => None,
    }
}

/// What a text is and what surrounds it, to know who reads it.
struct Reader<'s> {
    file: &'s str,
    source: &'s mut Source,
    constants: BTreeMap<String, String>,
}

impl Reader<'_> {
    fn text(&self, token: &TokenTree, text: String) -> Text {
        Text { text, file: self.file.to_owned(), line: token.span().start().line.try_into().unwrap_or(1) }
    }

    /// The texts that are the value of an argument, without looking inside of its closures.
    fn values(&self, tokens: &[TokenTree]) -> Vec<Text> {
        if tokens.iter().any(|token| is_mark(Some(token), '|')) {
            let before = tokens.iter().take_while(|token| !is_mark(Some(token), '|'));
            return self.values(&before.cloned().collect::<Vec<_>>());
        }
        let mut found = Vec::new();
        for (at, token) in tokens.iter().enumerate() {
            let is_format = is_mark(at.checked_sub(1).and_then(|at| tokens.get(at)), '!')
                && name_of(at.checked_sub(2).and_then(|at| tokens.get(at))).is_some_and(|name| name == "format");
            match token {
                TokenTree::Literal(_) => found.extend(text_of(token).map(|text| self.text(token, text))),
                TokenTree::Group(group) if is_format => {
                    let first = group.stream().into_iter().next();
                    found.extend(first.as_ref().and_then(|token| Some(self.text(token, plain(&text_of(token)?)))));
                }
                TokenTree::Group(group) if group.delimiter() != Delimiter::Parenthesis => {
                    found.extend(self.values(&group.stream().into_iter().collect::<Vec<_>>()));
                }
                TokenTree::Ident(name) => {
                    found.extend(self.constants.get(&name.to_string()).map(|text| self.text(token, text.clone())));
                }
                _ => {}
            }
        }
        found
    }

    /// The first address among some arguments, with the constants it is made of.
    fn address(&self, tokens: &[TokenTree]) -> Option<Text> {
        tokens.iter().find_map(|token| match token {
            TokenTree::Group(group) => self.address(&group.stream().into_iter().collect::<Vec<_>>()),
            TokenTree::Ident(name) => self.constants.get(&name.to_string()).map(|text| self.text(token, text.clone())),
            _ => {
                let mut text = text_of(token)?;
                for (name, value) in &self.constants {
                    text = text.replace(&format!("{{{name}}}"), value);
                }
                Some(self.text(token, text))
            }
        })
    }

    fn learn_constants(&mut self, tokens: &[TokenTree]) {
        for (at, token) in tokens.iter().enumerate() {
            if let TokenTree::Group(group) = token {
                self.learn_constants(&group.stream().into_iter().collect::<Vec<_>>());
            }
            if !matches!(name_of(Some(token)).as_deref(), Some("const" | "static")) {
                continue;
            }
            let rest = &tokens[at + 1..];
            let value = rest.iter().position(|token| is_mark(Some(token), '=')).and_then(|at| text_of(rest.get(at + 1)?));
            if let Some((name, value)) = name_of(rest.first()).zip(value) {
                self.constants.insert(name, value);
            }
        }
    }

    fn show(&mut self, texts: Vec<Text>) {
        for text in texts {
            let says_something = plain(&text.text).replace(HOLE, "").chars().any(char::is_alphabetic);
            if says_something && !self.source.shown.iter().any(|known| known.text == text.text) {
                self.source.shown.push(text);
            }
        }
    }

    /// The names of the arguments of a method, which the player reads when they write its command badly.
    fn arguments(&self, tokens: &[TokenTree]) -> Vec<Text> {
        let at = tokens.iter().position(|token| name_of(Some(token)).is_some_and(|name| name == "fn"));
        let Some(arguments) = at.and_then(|at| inside(tokens.get(at + 2), Delimiter::Parenthesis)) else { return Vec::new() };
        let arguments = arguments.split(|token| is_mark(Some(token), ','));
        let written = arguments.filter(|argument| {
            is_mark(argument.get(1), ':') && !argument.iter().any(|token| matches!(name_of(Some(token)).as_deref(), Some("Ui" | "Tile")))
        });
        written.map(|argument| self.text(&argument[0], argument[0].to_string().trim_matches('_').replace('_', " "))).collect()
    }

    /// The attributes that begin here: how many tokens they take, and whether what follows is only for the tests.
    fn attributes(&mut self, tokens: &[TokenTree]) -> (usize, bool) {
        let (mut taken, mut is_test, mut is_command) = (0, false, false);
        let mut help: Option<Text> = None;
        while is_mark(tokens.get(taken), '#')
            && let Some(attribute) = inside(tokens.get(taken + 1), Delimiter::Bracket)
        {
            taken += 2;
            let name = name_of(attribute.first()).unwrap_or_default();
            let arguments = inside(attribute.get(1), Delimiter::Parenthesis).unwrap_or_default();
            is_test |= name == "cfg" && name_of(arguments.first()).is_some_and(|name| name == "test");
            is_command |= name == COMMAND;
            if name == "doc"
                && let Some((token, line)) = attribute.last().and_then(|token| Some((token, text_of(token)?)))
            {
                match &mut help {
                    Some(help) => help.text = format!("{} {}", help.text, line.trim()),
                    None => help = Some(self.text(token, line.trim().to_owned())),
                }
            }
            if PLACES.contains(&name.as_str()) {
                let mut texts = self.values(&arguments);
                if name == TOOLBAR && !texts.is_empty() {
                    texts.remove(0);
                }
                self.show(texts);
            }
        }
        if let Some(help) = help {
            self.source.known.insert(help.text.clone());
            if is_command {
                self.show(vec![help]);
            }
        }
        if is_command {
            let names = self.arguments(&tokens[taken..]);
            self.show(names);
        }
        (taken, is_test)
    }

    fn call(&mut self, tokens: &[TokenTree], at: usize) {
        if !is_mark(tokens.get(at), '.') {
            return;
        }
        let (Some(method), Some(arguments)) = (name_of(tokens.get(at + 1)), inside(tokens.get(at + 2), Delimiter::Parenthesis)) else {
            return;
        };
        let owner = at.checked_sub(1).and_then(|at| name_of(tokens.get(at))).filter(|name| name.starts_with(char::is_uppercase));
        let is_shown = match &owner {
            Some(owner) => TOLD.iter().any(|(area, methods)| area == owner && methods.contains(&method.as_str())),
            None => SHOWN.contains(&method.as_str()),
        };
        if is_shown {
            let texts = self.values(&arguments);
            self.show(texts);
        }
        if owner.as_deref() == Some(WEB) && ASKED.contains(&method.as_str()) {
            let first: Vec<TokenTree> = arguments.into_iter().take_while(|token| !is_mark(Some(token), ',')).collect();
            let address = self.address(&first);
            self.source.addresses.extend(address);
        }
    }

    fn read(&mut self, tokens: &[TokenTree]) {
        let mut at = 0;
        while at < tokens.len() {
            let (taken, is_test) = self.attributes(&tokens[at..]);
            if is_test {
                let ends = |token: &TokenTree| is_mark(Some(token), ';') || inside(Some(token), Delimiter::Brace).is_some();
                let body = tokens[at + taken..].iter().position(ends);
                at += taken + body.map_or(1, |body| body + 1);
                continue;
            }
            if taken > 0 {
                for attribute in tokens[at..at + taken].iter().filter_map(|token| inside(Some(token), Delimiter::Bracket)) {
                    self.read(&attribute);
                }
                at += taken;
                continue;
            }
            let Some(token) = tokens.get(at) else { break };
            self.call(tokens, at);
            match token {
                TokenTree::Group(group) => self.read(&group.stream().into_iter().collect::<Vec<_>>()),
                TokenTree::Ident(name) => {
                    let name = name.to_string();
                    self.source.known.insert(name.trim_matches('_').replace('_', " "));
                    self.source.known.insert(plugins::ui::words(&name));
                }
                _ => {
                    if let Some(text) = text_of(token) {
                        let said = plain(&text);
                        if said.matches(HOLE).count() == text.matches(HOLE).count() {
                            self.source.known.insert(text);
                        }
                        self.source.known.insert(said);
                    }
                }
            }
            at += 1;
        }
    }
}

fn add_files(folder: &Path, name: &str, found: &mut Vec<(String, String)>) {
    let mut paths: Vec<_> = folder.read_dir().into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths.into_iter().filter(|path| path.file_stem().is_none_or(|name| name != TESTS)) {
        let Some(file) = path.file_name().map(|file| format!("{name}/{}", file.to_string_lossy())) else { continue };
        if path.is_dir() {
            add_files(&path, &file, found);
        } else if path.extension().is_some_and(|extension| extension == EXTENSION) {
            found.push((file, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// Every file with code of a plugin and what it says, without its tests.
pub fn files(project: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    add_files(&project.join(CODE), CODE, &mut found);
    found
}

impl Source {
    /// Reads one file. One that cannot be read says nothing: the compiler explains why.
    fn add(&mut self, code: &str, file: &str) {
        let Ok(tokens) = TokenStream::from_str(code) else { return };
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        let mut reader = Reader { file, source: self, constants: BTreeMap::new() };
        reader.learn_constants(&tokens);
        reader.read(&tokens);
    }

    /// Reads all the code of a plugin.
    pub fn of(project: &Path) -> Self {
        let mut source = Self::default();
        for (file, code) in files(project) {
            source.add(&code, &file);
        }
        source
    }

    #[cfg(test)]
    pub fn from_code(code: &str) -> Self {
        let mut source = Self::default();
        source.add(code, "src/lib.rs");
        source
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = r##"
        const PAGE: &str = "https://api.example.com/advice";
        const FOLDER: &str = "https://example.com";

        #[actions]
        impl Clock {
            /// Rings after
            /// some minutes.
            #[command("timer")]
            #[confirm("Sure?")]
            fn start(&mut self, minutes_left: u32) {
                Web.ask(PAGE);
                Web.send(&format!("{FOLDER}/{minutes_left}"), &self.votes);
                Storage.text("not for the player");
                Chat.notice(&format!("{minutes_left} minutes {{left}}"));
            }

            #[toolbar("icon.png", "Clock")]
            #[window("The clock", width = 300)]
            fn panel(&mut self, ui: &mut Ui) {
                ui.group("Time", |ui| {
                    ui.text(if self.is_on { "Running" } else { "Stopped" }).tip("Now");
                    ui.text(format!("{}:{:02}", 1, 2));
                    self.words.push("a word");
                });
            }
        }

        #[derive(Choice)]
        enum Speed { VeryFast, #[label("Really slow")] Slow }

        #[cfg(test)]
        mod tests {
            fn nothing() { client.click("Only a test"); ui.text("Only a test"); }
        }
    "##;

    #[test]
    fn the_texts_of_the_player_are_told_from_the_others() {
        let source = Source::from_code(CODE);
        let shown: Vec<&str> = source.shown.iter().map(|text| text.text.as_str()).collect();
        let expected = [
            "Sure?",
            "Rings after some minutes.",
            "minutes left",
            "{} minutes {left}",
            "Clock",
            "The clock",
            "Time",
            "Running",
            "Stopped",
            "Now",
            "Really slow",
        ];
        assert_eq!(shown, expected);
        assert_eq!((source.shown[0].file.as_str(), source.shown[0].line), ("src/lib.rs", 10));
        for known in ["a word", "Very fast", "minutes left", "not for the player"] {
            assert!(source.known.contains(known), "{known}");
        }
        assert!(!source.known.contains("Only a test"));
    }

    #[test]
    fn the_addresses_are_followed_to_where_they_are_written() {
        let addresses: Vec<String> = Source::from_code(CODE).addresses.into_iter().map(|address| address.text).collect();
        assert_eq!(addresses, ["https://api.example.com/advice", "https://example.com/{minutes_left}"]);
    }

    #[test]
    fn what_comes_after_the_tests_of_another_file_is_read() {
        let source = Source::from_code("#[cfg(test)] mod tests; fn draw(ui: &mut Ui) { ui.text(\"Hello\"); }");
        assert_eq!(source.shown.iter().map(|text| text.text.as_str()).collect::<Vec<_>>(), ["Hello"]);
    }
}
