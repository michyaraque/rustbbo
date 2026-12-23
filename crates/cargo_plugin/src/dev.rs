use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use plugin_host::{MISTAKES, Matter, Mistake, PROGRAM};

use crate::compile::{self, Built};
use crate::files;
use crate::project::Project;
use crate::session::{Followed, Session};
use crate::texts::Findings;
use crate::{Trouble, build, check, client, language};

const LOOK_AGAIN: Duration = Duration::from_millis(80);
const TIDY_AGAIN: Duration = Duration::from_secs(1);
const WATCHED: [&str; 5] = ["src", "images", "texts", "views", "Cargo.toml"];
const RUNNING: &str = "dev";
const HELP: &str = "\
Save a file to see it again. Write here what should happen in the demo room, such as
  enter Pip        say Pip hello        trade        :night-light
In the client, :dev opens the developer window. Close the client, or press Ctrl + C, to finish.";

fn last_change(path: &Path) -> Option<SystemTime> {
    let own = path.metadata().and_then(|data| data.modified()).ok();
    let inside = path.read_dir().into_iter().flatten().flatten().filter_map(|entry| last_change(&entry.path())).max();
    own.max(inside)
}

/// Leaves the files of a plugin where the client looks for them. The program goes the last: it is what the client waits for.
pub fn deliver(files: &[(String, Vec<u8>)], folder: &Path) -> Result<(), Trouble> {
    let (program, others): (Vec<_>, Vec<_>) = files.iter().partition(|(name, _)| name == PROGRAM);
    for (name, bytes) in others.into_iter().chain(program) {
        files::replace(&folder.join(name), bytes)?;
    }
    Ok(())
}

/// A plugin that is built again when something of it changes.
struct Watched {
    project: Project,
    place: Followed,
    built: Option<SystemTime>,
    delivered: Vec<(String, Vec<u8>)>,
    is_wrong: bool,
    findings: Findings,
}

impl Watched {
    fn follow(&mut self) -> Result<(), Trouble> {
        let changed = WATCHED.iter().filter_map(|name| last_change(&self.project.folder.join(name))).max();
        if changed == self.built {
            return Ok(());
        }
        self.built = changed;
        let start = Instant::now();
        let id = self.project.about.id.clone();
        let built = Project::open(&self.project.folder).and_then(|project| {
            self.project = project;
            compile::fast(&self.project)
        });
        let was_wrong = std::mem::replace(&mut self.is_wrong, true);
        let mistakes = match built {
            Ok(Built::Program(program)) => {
                self.is_wrong = false;
                let findings = check::findings(&self.project, &program);
                let files = build::contents(&self.project, program)?;
                if files != self.delivered {
                    deliver(&files, &self.place.folder)?;
                    self.delivered = files;
                    println!("{id} is ready ({:.1} s)", start.elapsed().as_secs_f32());
                } else if was_wrong {
                    println!("{id} builds again: it is the version the client already has");
                }
                self.tell_findings(findings)
            }
            Ok(Built::Mistakes(mistakes)) => {
                eprintln!("{id} does not build: the client goes on with the last one that did");
                mistakes
            }
            Err(trouble) => {
                eprintln!("{trouble}");
                vec![Mistake { message: trouble.to_string(), file: "Cargo.toml".to_owned(), line: 1, matter: Matter::Build }]
            }
        };
        self.tell(&mistakes)
    }

    /// Says in the terminal what is new among what could be better, and gives what the client shows too.
    fn tell_findings(&mut self, findings: Findings) -> Vec<Mistake> {
        let Findings { wrong, doubts } = &findings;
        for (now, before) in [(wrong, &self.findings.wrong), (doubts, &self.findings.doubts)] {
            now.iter().filter(|found| !before.contains(found)).for_each(|found| println!("{}: {found}", self.project.about.id));
        }
        self.findings = findings;
        self.findings.wrong.clone()
    }

    /// Leaves the errors where the client shows them.
    fn tell(&self, mistakes: &[Mistake]) -> Result<(), Trouble> {
        let path = self.place.folder.join(MISTAKES);
        if mistakes.is_empty() {
            return if path.exists() { std::fs::remove_file(&path).map_err(Trouble::file(&path)) } else { Ok(()) };
        }
        files::replace(&path, &serde_json::to_vec(mistakes).map_err(|e| Trouble::Plain(e.to_string()))?)
    }
}

/// A line of the client without its date.
fn plain(line: &str) -> &str {
    line.strip_prefix('[').and_then(|rest| rest.split_once("] ")).map_or(line, |(_, text)| text)
}

fn open(program: &Path, folder: &Path, language: Option<&str>) -> Result<Child, Trouble> {
    let mut command = client::command(program, folder, language)?;
    command.arg("--follow-terminal").stdin(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(Trouble::file(program))?;
    if let Some(told) = child.stderr.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(told).lines().map_while(Result::ok) {
                println!("{}", plain(&line));
            }
        });
    }
    if let Some(input) = child.stdin.take() {
        std::thread::spawn(move || pass_on(input));
    }
    Ok(child)
}

/// Gives to the client what is written in the terminal. The client closes when this ends, so it never ends by itself.
fn pass_on(mut input: ChildStdin) {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if writeln!(input, "{line}").is_err() {
            return;
        }
    }
    loop {
        std::thread::park();
    }
}

fn names(projects: &[Project]) -> String {
    projects.iter().map(|project| project.about.id.as_str()).collect::<Vec<_>>().join(", ")
}

/// Opens the client with these plugins and builds each one again when it changes, until the client is closed.
pub fn follow(projects: Vec<Project>, said: Option<PathBuf>, language: Option<&str>) -> Result<(), Trouble> {
    let Some(first) = projects.first() else { return Err(Trouble::Plain("there is no plugin here".into())) };
    language.map(language::hotel).transpose()?;
    for project in &projects {
        project.gaps().iter().for_each(|gap| println!("{}: {gap}", project.about.id));
    }
    compile::prepare(first)?;
    let session = Session::join(&first.folder.join("target").join(RUNNING))?;
    let names = names(&projects);
    let mut watched = Vec::new();
    for project in projects {
        if let Some(place) = session.follow(&project.about.id)? {
            watched.push(Watched { project, place, built: None, delivered: Vec::new(), is_wrong: false, findings: Findings::default() });
        }
    }
    if watched.is_empty() {
        println!("{names} is already in the client that is open");
        return Ok(());
    }
    let mut child = None;
    if session.is_first() {
        session.tidy();
        let program = client::find(said)?;
        println!("Opening {names} in {}\n{HELP}", program.display());
        child = Some(open(&program, session.folder(), language)?);
    } else {
        println!("{names} goes to the client that is already open. What it says is in the terminal that opened it");
        if language.is_some() {
            println!("That client stays in its language: close it first to open one in another");
        }
    }
    let mut tidied = Instant::now();
    loop {
        for plugin in &mut watched {
            plugin.follow()?;
        }
        let is_open = match &mut child {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => session.is_open(),
        };
        if !is_open {
            println!("The client is closed");
            return Ok(());
        }
        if session.is_first() && tidied.elapsed() >= TIDY_AGAIN {
            tidied = Instant::now();
            session.tidy();
        }
        sleep(LOOK_AGAIN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_the_client_lose_their_date() {
        assert_eq!(plain("[2030-06-03T12:00:00Z INFO  plugin] night-light: hello [1] there"), "night-light: hello [1] there");
        assert_eq!(plain("thread 'main' panicked"), "thread 'main' panicked");
    }
}
