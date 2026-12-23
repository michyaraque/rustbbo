use std::path::PathBuf;

use crate::arguments::Arguments;
use crate::compile::{self, Built};
use crate::project::Project;
use crate::{Trouble, build, client, dev};

const FOLDER: &str = "shot";
const PICTURE: &str = "shot.png";
const SECONDS: f32 = 9.0;
const SECONDS_FOR_EACH: f32 = 1.4;
/// The most seconds that are waited for before a picture.
const LONGEST_WAIT: f32 = 600.0;
const SIZE: &str = "1100,720";

/// What the picture is of.
pub struct Wanted {
    client: Option<PathBuf>,
    to: Option<PathBuf>,
    window: Option<String>,
    tabs: Vec<String>,
    after: Option<f32>,
    language: Option<String>,
    settings: Settings,
    lines: Vec<String>,
}

/// With which settings the plugin starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Settings {
    First,
    OfTheLastPicture,
}

impl Wanted {
    pub fn of(mut arguments: Arguments) -> Result<Self, Trouble> {
        let mut tabs = Vec::new();
        while let Some(tab) = arguments.option("--tab")? {
            tabs.push(tab);
        }
        let after = arguments.option("--after")?.map(|after| match after.parse() {
            Ok(seconds) if (0.0..=LONGEST_WAIT).contains(&seconds) => Ok(seconds),
            _ => Err(Trouble::Plain(format!("--after takes some seconds, up to {LONGEST_WAIT}: \"{after}\" is not that"))),
        });
        Ok(Self {
            tabs,
            after: after.transpose()?,
            client: arguments.option("--client")?.map(PathBuf::from),
            to: arguments.option("--to")?.map(PathBuf::from),
            window: arguments.option("--window")?,
            language: arguments.option("--language")?,
            settings: if arguments.has("--keep") { Settings::OfTheLastPicture } else { Settings::First },
            lines: arguments.rest(),
        })
    }
}

/// What is written in the chat box: a command as it is, and the rest is something for the demo hotel to do.
fn typed(line: &str) -> String {
    if line.starts_with(':') { line.to_owned() } else { format!(":try {line}") }
}

/// Takes a picture of the plugin in the demo hotel, without showing any window.
pub fn take(project: &Project, wanted: Wanted) -> Result<(), Trouble> {
    compile::prepare(project)?;
    let Built::Program(program) = compile::fast(project)? else { return Err(Trouble::Plain("it does not build".into())) };
    let folder = project.folder.join("target").join(FOLDER);
    if wanted.settings == Settings::First && folder.is_dir() {
        std::fs::remove_dir_all(&folder).map_err(Trouble::file(&folder))?;
    }
    dev::deliver(&build::contents(project, program)?, &folder.join(&project.about.id))?;
    let picture = wanted.to.unwrap_or_else(|| project.folder.join(PICTURE));
    let picture = std::path::absolute(&picture).map_err(Trouble::file(&picture))?;
    picture.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(Trouble::file(&picture))?;
    let program = client::find(wanted.client)?;
    let seconds = SECONDS + SECONDS_FOR_EACH * wanted.lines.len() as f32 + wanted.after.unwrap_or_default();
    let mut command = client::command(&program, &folder, wanted.language.as_deref())?;
    command.arg("--stop-at-trouble").arg("--snapshot").arg(&picture).args(["--size", SIZE, "--seconds", &seconds.to_string()]);
    let is_of_a_window = wanted.window.is_some() || wanted.lines.is_empty();
    if is_of_a_window {
        command.args(["--show-window", &wanted.window.unwrap_or_default(), "--crop-window"]);
    }
    for tab in &wanted.tabs {
        command.args(["--show-tab", tab]);
    }
    if let Some(after) = wanted.after {
        command.args(["--after", &after.to_string()]);
    }
    for line in &wanted.lines {
        command.args(["--type", &typed(line), "--key", "enter"]);
    }
    println!("The picture takes some {seconds:.0} seconds");
    let status = command.status().map_err(Trouble::file(&program))?;
    if !status.success() || !picture.is_file() {
        return Err(Trouble::Plain("there is no picture: it says why above".into()));
    }
    println!("{}", picture.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arguments::Order;

    #[test]
    fn a_line_is_a_command_or_something_for_the_hotel() {
        assert_eq!((typed(":tea 3"), typed("enter Pip")), (":tea 3".to_owned(), ":try enter Pip".to_owned()));
        let given = [":tea", "--to", "a.png", "--tab", "Room", "enter Pip", "--tab", "Light", "--after", "2.5"].map(str::to_owned).to_vec();
        let shot = Order::named("shot").expect("an order");
        let wanted = Arguments::of(shot, given).and_then(Wanted::of).expect("it is well written");
        assert_eq!((wanted.lines.len(), wanted.to, wanted.window), (2, Some("a.png".into()), None));
        assert_eq!((wanted.settings, wanted.tabs, wanted.after), (Settings::First, vec!["Room".to_owned(), "Light".to_owned()], Some(2.5)));
        let soon = Arguments::of(shot, vec!["--after".into(), "soon".into()]).and_then(Wanted::of);
        assert!(soon.is_err_and(|why| why.to_string().contains("soon")));
    }
}
