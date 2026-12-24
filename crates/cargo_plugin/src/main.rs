#![forbid(unsafe_code)]

mod arguments;
mod author;
mod build;
mod check;
mod client;
mod compile;
mod create;
mod declared;
mod dev;
mod diagnostics;
mod files;
mod home;
mod index;
mod language;
mod project;
mod session;
mod shot;
mod source;
mod texts;
mod uses;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use self::arguments::{Arguments, ORDERS, Order};
use self::project::Project;

const HELP: [&str; 3] = ["--help", "-h", "help"];

#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    #[error("{0}")]
    Plain(String),
    #[error("{path}: {why}")]
    File { path: String, why: std::io::Error },
    #[error("Cargo.toml: {0}")]
    Manifest(#[from] toml::de::Error),
    #[error(transparent)]
    Package(#[from] plugin_host::PackageError),
    #[error(transparent)]
    Fault(#[from] plugin_host::Fault),
}

impl Trouble {
    fn file(path: &Path) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.display().to_string();
        move |why| Self::File { path, why }
    }
}

fn needed(given: Option<String>, what: &str) -> Result<String, Trouble> {
    given.ok_or_else(|| Trouble::Plain(what.to_owned()))
}

fn run(order: &Order, mut arguments: Arguments) -> Result<(), Trouble> {
    let current = || std::env::current_dir().map_err(Trouble::file(Path::new(".")));
    let here = || Project::find(&current()?);
    match order.name {
        "new" => {
            let author = arguments.option("--author")?;
            let name = needed(arguments.next(), "give it a name: cargo plugin new night-light")?;
            arguments.end()?;
            create::create(&name, author)
        }
        "dev" => {
            let client = arguments.option("--client")?.map(PathBuf::from);
            let language = arguments.option("--language")?;
            arguments.end()?;
            dev::follow(Project::all(&current()?)?, client, language.as_deref())
        }
        "shot" => shot::take(&here()?, shot::Wanted::of(arguments)?),
        "test" => {
            let passed_on = arguments.passed_on();
            let name = arguments.next();
            arguments.end()?;
            check::tests(&here()?, name.as_deref(), &passed_on)
        }
        "check" => {
            let is_about_texts = arguments.has("--texts");
            arguments.end()?;
            if is_about_texts { check::untranslated(&here()?) } else { check::report(&here()?) }
        }
        "pack" => {
            let to = arguments.option("--to")?.map(PathBuf::from);
            arguments.end()?;
            let project = here()?;
            check::report(&project)?;
            let file = match to {
                Some(list) => build::pack_for_a_list(&project, &list)?,
                None => build::pack_alone(&project, &project.folder.join("dist"))?,
            };
            println!("{}", file.display());
            Ok(())
        }
        _ => {
            let before = arguments.option("--before")?.map(PathBuf::from);
            let from = arguments.option("--from")?.map(PathBuf::from);
            let gallery = from.zip(arguments.option("--at")?).map(|(folder, commit)| index::Gallery { folder, commit });
            let folder = needed(arguments.next(), "say which folder has the packed plugins")?;
            arguments.end()?;
            index::write(Path::new(&folder), gallery.as_ref(), before.as_deref())
        }
    }
}

fn answer(mut words: Vec<String>) -> Result<(), Trouble> {
    if words.first().is_some_and(|first| first == "plugin") {
        words.remove(0);
    }
    let asks_for_help = |word: &String| HELP.contains(&word.as_str());
    let Some(first) = words.first().filter(|first| !asks_for_help(first)) else {
        println!("{}", words.get(1).and_then(|name| Order::named(name)).map_or_else(arguments::help, Order::described));
        return Ok(());
    };
    let Some(order) = Order::named(first) else {
        let names = ORDERS.map(|order| order.name).join(", ");
        return Err(Trouble::Plain(format!("cargo plugin does not know \"{first}\". It can: {names}. cargo plugin --help explains them")));
    };
    words.remove(0);
    if words.iter().any(asks_for_help) {
        println!("{}", order.described());
        return Ok(());
    }
    run(order, Arguments::of(order, words)?)
}

fn main() -> ExitCode {
    match answer(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(trouble) => {
            eprintln!("{trouble}");
            ExitCode::FAILURE
        }
    }
}
