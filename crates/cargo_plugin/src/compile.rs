use std::path::PathBuf;

use plugin_host::{Matter, Mistake};

use crate::Trouble;
use crate::build::{self, TARGET, cargo};
use crate::diagnostics::{self, Told};
use crate::project::Project;

/// What makes a build for trying a plugin short: nothing is built twice, and small code is also quick to load.
const FAST: [&str; 5] = [
    "profile.dev.package.\"*\".opt-level=\"s\"",
    "profile.dev.opt-level=\"s\"",
    "profile.dev.debug=false",
    "profile.dev.incremental=true",
    "profile.dev.strip=true",
];

/// What came out of a build.
pub enum Built {
    Program(Vec<u8>),
    Mistakes(Vec<Mistake>),
}

/// Makes sure that Rust can build plugins, and fetches what it lacks the first time.
pub fn prepare(project: &Project) -> Result<(), Trouble> {
    let library = build::rustc(project).args(["--print", "target-libdir", "--target", TARGET]).output();
    let folder = library.map(|output| PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())).unwrap_or_default();
    if folder.is_dir() {
        return Ok(());
    }
    println!("Rust needs a part to build plugins. This is only done once: rustup target add {TARGET}");
    let status = std::process::Command::new("rustup").current_dir(&project.folder).args(["target", "add", TARGET]).status();
    match status {
        Ok(status) if status.success() => Ok(()),
        _ => {
            Err(Trouble::Plain(format!("it could not be fetched: install Rust from https://rustup.rs and run rustup target add {TARGET}")))
        }
    }
}

/// Builds a plugin to try it, shows what cargo says in the terminal and gives the errors apart.
pub fn fast(project: &Project) -> Result<Built, Trouble> {
    let mut command = cargo(project);
    command.args(["build", "--target", TARGET, "--message-format"]);
    command.arg(diagnostics::format());
    for setting in FAST {
        command.args(["--config", setting]);
    }
    if project.folder.join("target").is_dir() {
        command.arg("--quiet");
    }
    let (mut mistakes, mut program) = (Vec::new(), None);
    let status = diagnostics::follow(command, |told| match told {
        Told::CompilerMessage { message } => {
            message.show();
            mistakes.extend(message.mistake());
        }
        Told::CompilerArtifact { filenames } => {
            let own = filenames.into_iter().find(|file| file.file_name().is_some_and(|name| *name == *project.program()));
            program = own.or(program.take());
        }
        Told::Other => {}
    })?;
    if !status.success() {
        if mistakes.is_empty() {
            let message = "cargo cannot build it: the terminal says why".to_owned();
            mistakes.push(Mistake { message, file: "Cargo.toml".to_owned(), line: 1, matter: Matter::Build });
        }
        return Ok(Built::Mistakes(mistakes));
    }
    let path = program.ok_or_else(|| Trouble::Plain("Cargo.toml needs crate-type = [\"cdylib\"] in its [lib] section".into()))?;
    std::fs::read(&path).map(Built::Program).map_err(Trouble::file(&path))
}
