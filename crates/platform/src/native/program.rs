use std::io::{BufRead, BufReader, Read, Write};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use crate::exchange::{Errand, Launch, RunError};

#[cfg(windows)]
pub fn read_ahead() {
    super::task::spawn("read ahead", async || {
        let started = std::time::Instant::now();
        let bytes = super::windows::read_program();
        log::info!("{} MiB of the program are in memory after {} ms", bytes >> 20, started.elapsed().as_millis());
    });
}

#[cfg(not(windows))]
pub fn read_ahead() {}

const NEAR_HOME: [&str; 1] = [".local/bin"];
#[cfg(windows)]
const ENDINGS: [&str; 2] = ["exe", "cmd"];
#[cfg(not(windows))]
const ENDINGS: [&str; 1] = [""];
#[cfg(windows)]
const USUAL: [&str; 0] = [];
#[cfg(not(windows))]
const USUAL: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
pub const CLOSED: &str = "it was closed";
const MOST_WAITING: usize = 64;
const LOOK_AGAIN: Duration = Duration::from_millis(20);
#[cfg(windows)]
const WITHOUT_A_CONSOLE: u32 = 0x0800_0000;

pub fn find(name: &str) -> Option<PathBuf> {
    let listed = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect::<Vec<_>>()).unwrap_or_default();
    let home = std::env::home_dir().into_iter().flat_map(|home| NEAR_HOME.map(|folder| home.join(folder)));
    let folders = listed.into_iter().chain(home).chain(USUAL.map(PathBuf::from)).filter(|folder| folder.is_absolute());
    folders.flat_map(|folder| ENDINGS.map(|ending| folder.join(name).with_extension(ending))).find(|path| path.is_file())
}

fn told(error: &std::io::Error) -> RunError {
    RunError::Broken(error.to_string())
}

fn started(launch: &Launch) -> std::io::Result<Child> {
    let mut command = Command::new(launch.program);
    command.args(launch.arguments).current_dir(launch.folder);
    for name in launch.without {
        command.env_remove(name);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, WITHOUT_A_CONSOLE);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
}

pub async fn run(errand: Errand<'_>) -> Result<Vec<u8>, RunError> {
    let mut child = started(&errand.launch).map_err(|error| told(&error))?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    let (words, largest) = (errand.input.to_vec(), errand.largest);
    let writing = std::thread::spawn(move || input.map_or(Ok(()), |mut input| input.write_all(&words)));
    let reading = std::thread::spawn(move || {
        let mut read = Vec::new();
        output.map_or(Ok(0), |output| output.take(largest).read_to_end(&mut read)).map(|_| read)
    });
    let end = Instant::now() + errand.patience;
    let ended = loop {
        match child.try_wait() {
            Ok(Some(_)) => break Ok(()),
            Ok(None) if Instant::now() < end => std::thread::sleep(LOOK_AGAIN),
            Ok(None) => break Err(RunError::TooSlow),
            Err(error) => break Err(told(&error)),
        }
    };
    if ended.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = writing.join();
    let read = reading.join().map_err(|_| RunError::Broken("its answer could not be read".to_owned()))?;
    ended?;
    read.map_err(|error| told(&error))
}

pub struct Opened {
    child: Child,
    input: ChildStdin,
    lines: Receiver<std::io::Result<Vec<u8>>>,
}

pub fn open(launch: &Launch<'_>, longest_line: u64) -> Result<Opened, RunError> {
    let mut child = started(launch).map_err(|error| told(&error))?;
    let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err(RunError::Broken(CLOSED.to_owned())) };
    let (sender, lines) = sync_channel(MOST_WAITING);
    std::thread::spawn(move || {
        let mut output = BufReader::new(output);
        loop {
            let mut line = Vec::new();
            let read = output.by_ref().take(longest_line).read_until(b'\n', &mut line);
            if matches!(read, Ok(0)) || sender.send(read.map(|_| line)).is_err() {
                break;
            }
        }
    });
    Ok(Opened { child, input, lines })
}

impl Opened {
    pub fn say(&mut self, line: &str) -> Result<(), RunError> {
        writeln!(self.input, "{line}").and_then(|()| self.input.flush()).map_err(|error| told(&error))
    }

    pub fn next(&mut self, patience: Duration) -> Result<Option<Vec<u8>>, RunError> {
        match self.lines.recv_timeout(patience) {
            Ok(line) => line.map(Some).map_err(|error| told(&error)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(RunError::Broken(CLOSED.to_owned())),
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn errand<'a>(program: &'a Path, arguments: &'a [String], patience: Duration) -> Errand<'a> {
        let launch = Launch { program, arguments, folder: Path::new(env!("CARGO_MANIFEST_DIR")), without: &[] };
        Errand { launch, input: b"b\na\n", patience, largest: 100 }
    }

    #[test]
    fn a_program_reads_what_it_is_given_and_is_closed_when_it_takes_too_long() {
        let sort = find("sort").expect("every system can sort");
        let sorted = pollster::block_on(run(errand(&sort, &[], Duration::from_secs(20)))).expect("it ends");
        assert_eq!(String::from_utf8_lossy(&sorted).split_whitespace().collect::<Vec<_>>(), ["a", "b"]);
        let (name, arguments): (_, &[&str]) = if cfg!(windows) { ("ping", &["-n", "30", "127.0.0.1"]) } else { ("sleep", &["30"]) };
        let (slow, arguments) = (find(name).expect("it can wait"), arguments.iter().map(|&one| one.to_owned()).collect::<Vec<_>>());
        let began = Instant::now();
        assert_eq!(pollster::block_on(run(errand(&slow, &arguments, Duration::from_millis(200)))), Err(RunError::TooSlow));
        assert!(began.elapsed() < Duration::from_secs(10));
        assert_eq!(find("there-is-no-such-program"), None);
    }

    #[test]
    fn a_program_that_stays_open_answers_line_by_line_until_it_is_dropped() {
        let (name, arguments): (_, &[&str]) = if cfg!(windows) { ("findstr", &["/n", "o"]) } else { ("cat", &["-n"]) };
        let (program, arguments) = (find(name).expect("it repeats"), arguments.iter().map(|&one| one.to_owned()).collect::<Vec<_>>());
        let launch = Launch { program: &program, arguments: &arguments, folder: Path::new(env!("CARGO_MANIFEST_DIR")), without: &[] };
        let mut opened = open(&launch, 100).expect("it opens");
        assert_eq!(opened.next(Duration::from_millis(50)), Ok(None));
        for word in ["one", "two"] {
            opened.say(word).expect("it listens");
        }
        let began = Instant::now();
        drop(opened);
        assert!(began.elapsed() < Duration::from_secs(5));
    }
}
