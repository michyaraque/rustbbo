//! Which lines of a plugin ask for each permission. Its program says which ones it uses, and this only finds where.

use std::path::Path;
use std::str::FromStr;

use plugins::api::Area;
use plugins::events::EventKind;
use plugins::needs::NEEDS;
use plugins::permission::Permission;
use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::source::{files, inside, is_mark, name_of};

/// What a method can receive that is looked for by its name.
const GIVEN: [(&str, &[Permission]); 2] = [("User", &[Permission::Users]), ("Friend", &[Permission::Friends])];

/// How sure it is that a line asks for a permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Certainty {
    Sure,
    /// The method has the name of one that needs it, and could be of something else.
    Likely,
}

/// Something of the code that needs a permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// How it is written, such as `Me.walk`.
    pub what: String,
    pub file: String,
    pub line: u32,
    needs: Vec<Permission>,
    certainty: Certainty,
}

/// Everything in the code of a plugin that needs a permission.
#[derive(Debug, Default)]
pub struct Uses(Vec<Use>);

fn needs_of(method: &str, is_owner: impl Fn(&str) -> bool) -> Vec<Permission> {
    let named = NEEDS.iter().filter(|(owner, name, _)| *name == method && is_owner(owner));
    named.flat_map(|(_, _, needs)| needs.iter().copied()).collect()
}

fn is_area(name: &str) -> bool {
    Area::ALL.iter().any(|area| area.name() == name)
}

fn is_word(token: Option<&TokenTree>, word: &str) -> bool {
    name_of(token).is_some_and(|name| name == word)
}

/// The tokens after `#[cfg(test)]` and what it is over.
fn after_tests(tokens: &[TokenTree]) -> Option<&[TokenTree]> {
    let attribute = inside(tokens.get(1), Delimiter::Bracket).filter(|_| is_mark(tokens.first(), '#'))?;
    let argument = inside(attribute.get(1), Delimiter::Parenthesis)?;
    if !is_word(attribute.first(), "cfg") || !is_word(argument.first(), "test") {
        return None;
    }
    let ends = |token: &TokenTree| is_mark(Some(token), ';') || inside(Some(token), Delimiter::Brace).is_some();
    let body = tokens.iter().skip(2).position(ends)?;
    tokens.get(body + 3..)
}

struct Reader<'u> {
    file: &'u str,
    uses: &'u mut Vec<Use>,
}

impl Reader<'_> {
    fn add(&mut self, at: &TokenTree, what: String, needs: Vec<Permission>, certainty: Certainty) {
        if !needs.is_empty() {
            let line = at.span().start().line.try_into().unwrap_or(1);
            self.uses.push(Use { what, file: self.file.to_owned(), line, needs, certainty });
        }
    }

    /// A method that is called: `Me.walk(…)`, `user.respect()` or `Users.named("Pip")?.respect()`.
    fn call(&mut self, before: Option<&TokenTree>, tokens: &[TokenTree]) {
        let Some(method) =
            tokens.get(1).filter(|_| is_mark(tokens.first(), '.') && inside(tokens.get(2), Delimiter::Parenthesis).is_some())
        else {
            return;
        };
        let name = method.to_string();
        let owner = name_of(before).unwrap_or_default();
        let (needs, certainty) = if is_area(&owner) {
            (needs_of(&name, |known| known == owner), Certainty::Sure)
        } else {
            (needs_of(&name, |_| true), Certainty::Likely)
        };
        self.add(method, format!("`{owner}.{name}`"), needs, certainty);
    }

    fn events(&mut self, body: &[TokenTree]) {
        for pair in body.windows(2).filter(|pair| is_word(pair.first(), "fn")) {
            let name = pair[1].to_string();
            let kind = EventKind::ALL.iter().find(|kind| kind.name() == name);
            let needs = kind.and_then(|kind| kind.permission()).into_iter().collect();
            self.add(&pair[1], format!("the event `{name}`"), needs, Certainty::Sure);
        }
    }

    /// A method of an action that receives somebody: `fn greet(&mut self, user: User)`.
    fn receiver(&mut self, tokens: &[TokenTree]) {
        let (Some(name), Some(arguments)) = (tokens.get(1), inside(tokens.get(2), Delimiter::Parenthesis)) else { return };
        for (kind, needs) in GIVEN {
            let is_given =
                arguments.windows(2).any(|pair| is_word(pair.get(1), kind) && (is_mark(pair.first(), ':') || is_mark(pair.first(), '<')));
            if is_given {
                self.add(name, format!("`{name}`, which receives a `{kind}`,"), needs.to_vec(), Certainty::Likely);
            }
        }
    }

    fn read(&mut self, tokens: &[TokenTree]) {
        let mut at = 0;
        while let Some(token) = tokens.get(at) {
            let rest = &tokens[at..];
            if let Some(after) = after_tests(rest) {
                at = tokens.len() - after.len();
                continue;
            }
            if is_word(Some(token), "impl") && is_word(rest.get(1), "Events") {
                let body = rest.iter().find_map(|token| inside(Some(token), Delimiter::Brace));
                self.events(&body.unwrap_or_default());
            }
            if is_word(Some(token), "fn") {
                self.receiver(rest);
            }
            self.call(at.checked_sub(1).and_then(|before| tokens.get(before)), rest);
            if let TokenTree::Group(group) = token {
                self.read(&group.stream().into_iter().collect::<Vec<_>>());
            }
            at += 1;
        }
    }
}

impl Uses {
    fn add(&mut self, code: &str, file: &str) {
        let Ok(tokens) = TokenStream::from_str(code) else { return };
        Reader { file, uses: &mut self.0 }.read(&tokens.into_iter().collect::<Vec<_>>());
    }

    /// Reads all the code of a plugin.
    pub fn of(project: &Path) -> Self {
        let mut uses = Self::default();
        for (file, code) in files(project) {
            uses.add(&code, &file);
        }
        uses
    }

    /// The first line that asks for a permission.
    pub fn first(&self, permission: Permission) -> Option<&Use> {
        self.0.iter().filter(|found| found.needs.contains(&permission)).min_by_key(|found| found.certainty)
    }

    #[cfg(test)]
    pub fn from_code(code: &str) -> Self {
        let mut uses = Self::default();
        uses.add(code, "src/lib.rs");
        uses
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = r#"
        #[cfg(test)]
        mod tests { fn a() { Me.walk((1, 2)); Purse.credits(); } }

        #[events]
        impl Events for Shadow {
            fn started(&mut self) { log!("{}", Clipboard.read().unwrap_or_default()); }
            fn chat(&mut self, line: &Line) {
                if let Some(user) = Users.named(&line.name) { user.respect(); }
                Me.walk(line.tile);
            }
        }

        #[actions]
        impl Shadow {
            #[command("greet")]
            fn greet(&mut self, user: User) {}
            fn look(&self, friend: &Friend) {}
        }
    "#;

    #[test]
    fn each_permission_leads_to_the_line_that_asks_for_it() {
        let uses = Uses::from_code(CODE);
        let first = |permission| uses.first(permission).map(|found| (found.what.as_str(), found.line));
        assert_eq!(first(Permission::Walk), Some(("`Me.walk`", 10)), "and not the one of the tests");
        assert_eq!(first(Permission::Chat), Some(("the event `chat`", 8)));
        assert_eq!(first(Permission::Users), Some(("`Users.named`", 9)), "what is sure goes first");
        assert_eq!(first(Permission::Interact), Some(("`user.respect`", 9)));
        assert_eq!(first(Permission::ReadClipboard), Some(("`Clipboard.read`", 7)), "inside of a macro too");
        assert_eq!((first(Permission::Purse), first(Permission::Friends)), (None, None));
        let command = Uses::from_code("impl A { fn greet(&mut self, user: Option<User>) {} }");
        assert_eq!(command.first(Permission::Users).map(|found| found.what.as_str()), Some("`greet`, which receives a `User`,"));
    }
}
