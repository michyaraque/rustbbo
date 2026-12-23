use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use plugin_host::check_author;

use crate::{Trouble, home};

const REMEMBERED: &str = "author.txt";
const QUESTION: &str = "Who makes it? Players see this name beside your plugin, and any name will do: ";

/// Where the name comes from. It is never taken from the computer without asking.
#[derive(Debug, PartialEq, Eq)]
enum Origin {
    Said(String),
    LastTime(String),
    Unknown,
}

fn origin(said: Option<String>, remembered: Option<String>) -> Origin {
    match (said, remembered.filter(|name| check_author(name).is_ok())) {
        (Some(name), _) => Origin::Said(name),
        (None, Some(name)) => Origin::LastTime(name),
        (None, None) => Origin::Unknown,
    }
}

/// Asks until there is a name that can be shown.
fn ask(mut answers: impl BufRead, mut screen: impl Write) -> Result<String, Trouble> {
    let trouble = || Trouble::file(Path::new("the terminal"));
    loop {
        write!(screen, "{QUESTION}").and_then(|()| screen.flush()).map_err(trouble())?;
        let mut line = String::new();
        if answers.read_line(&mut line).map_err(trouble())? == 0 {
            return Err(Trouble::Plain("a plugin needs an author".into()));
        }
        let name = line.trim();
        match check_author(name) {
            Ok(()) => return Ok(name.to_owned()),
            Err(e) => writeln!(screen, "{e}").map_err(trouble())?,
        }
    }
}

fn path() -> Result<PathBuf, Trouble> {
    Ok(home::folder()?.join(REMEMBERED))
}

/// The author of a new plugin: the one that is said, the one of the last time, or the one who answers. It is remembered.
pub fn find(plugin: &str, said: Option<String>) -> Result<String, Trouble> {
    let path = path()?;
    let remembered = std::fs::read_to_string(&path).ok().map(|name| name.trim().to_owned());
    let name = match origin(said, remembered) {
        Origin::LastTime(name) => {
            println!("By {name}, as the last time. For another name: --author \"…\"");
            return Ok(name);
        }
        Origin::Said(name) => {
            check_author(&name).map_err(|e| Trouble::Plain(format!("--author: {e}")))?;
            name.trim().to_owned()
        }
        Origin::Unknown if std::io::stdin().is_terminal() => ask(std::io::stdin().lock(), std::io::stdout())?,
        Origin::Unknown => return Err(Trouble::Plain(format!("say who makes it: cargo plugin new {plugin} --author \"Your name\""))),
    };
    std::fs::write(&path, &name).map_err(Trouble::file(&path))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_counts_more_than_the_last_time() {
        let name = |name: &str| Some(name.to_owned());
        assert_eq!(origin(name("Alma"), name("Pip")), Origin::Said("Alma".into()));
        assert_eq!(origin(None, name("Pip")), Origin::LastTime("Pip".into()));
        assert_eq!((origin(None, None), origin(None, name("pip@example.com"))), (Origin::Unknown, Origin::Unknown));
    }

    #[test]
    fn it_is_asked_again_until_there_is_a_name() {
        let mut screen = Vec::new();
        let name = ask(&b"\npip@example.com\n Pip \n"[..], &mut screen).expect("a name");
        let screen = String::from_utf8(screen).expect("some text");
        assert_eq!((name.as_str(), screen.matches(QUESTION).count()), ("Pip", 3));
        assert!(ask(&b""[..], Vec::new()).is_err(), "nobody answers");
    }
}
