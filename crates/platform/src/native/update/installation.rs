use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::update::{InstallError, Keep, Record, Trial, Version};

const PREVIOUS: &str = ".previous";
const STAGED: &str = ".new";
const DISCARDED: &str = ".discarded";
const RECORD: &str = ".update";
const CHECK: &str = ".check";
const VERSION: &str = "--version";
const ANSWER: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(20);
const LONGEST_ANSWER: u64 = 256;
const LONGEST_RECORD: u64 = 1024;
const TRIES: u32 = 10;
const WAIT: Duration = Duration::from_millis(100);

#[derive(Debug)]
enum Silence {
    Blocked(io::Error),
    Stranger,
}

impl From<Silence> for InstallError {
    fn from(silence: Silence) -> Self {
        match silence {
            Silence::Blocked(error) => Self::Blocked(error),
            Silence::Stranger => Self::Unusable,
        }
    }
}

const NOT_A_PROGRAM: [i32; 2] = [193, 216];

fn is_no_program(error: &io::Error) -> bool {
    cfg!(windows) && error.raw_os_error().is_some_and(|code| NOT_A_PROGRAM.contains(&code))
        || matches!(error.kind(), io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData)
}

fn patiently<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 1;
    loop {
        match attempt() {
            Err(e) if cfg!(windows) && is_held(&e) && tries < TRIES => {
                tries += 1;
                std::thread::sleep(WAIT);
            }
            done => return done,
        }
    }
}

fn is_held(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy)
        || error.raw_os_error() == Some(SHARING_VIOLATION)
}

const SHARING_VIOLATION: i32 = 32;

trait Tools {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn version_of(&self, executable: &Path) -> Result<Version, Silence>;
}

struct System {
    private: &'static [&'static str],
}

impl System {
    fn command(&self, executable: &Path) -> Command {
        let mut command = Command::new(executable);
        for name in self.private {
            command.env_remove(name);
        }
        command.stdin(Stdio::null());
        command
    }
}

impl Tools for System {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        patiently(|| fs::rename(from, to))
    }

    fn version_of(&self, executable: &Path) -> Result<Version, Silence> {
        let ask = || self.command(executable).arg(VERSION).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let mut child = patiently(ask).map_err(|e| if is_no_program(&e) { Silence::Stranger } else { Silence::Blocked(e) })?;
        let start = Instant::now();
        let left = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() < ANSWER => std::thread::sleep(POLL),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Silence::Blocked(io::ErrorKind::TimedOut.into()));
                }
            }
        };
        let mut answer = String::new();
        let read = child.stdout.take().map(|out| out.take(LONGEST_ANSWER).read_to_string(&mut answer));
        let version = answer.split_whitespace().last().and_then(|version| version.parse().ok());
        version.filter(|_| left.success() && read.is_some_and(|read| read.is_ok())).ok_or(Silence::Stranger)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Swap {
    MoveAside,
    CopyAside,
}

const SWAP: Swap = if cfg!(windows) { Swap::MoveAside } else { Swap::CopyAside };

struct Guard {
    record: File,
}

impl Guard {
    fn over(record: File) -> Result<Self, InstallError> {
        record.try_lock().map_err(|_| InstallError::Busy)?;
        Ok(Self { record })
    }

    fn read(&mut self) -> Option<Record> {
        let mut text = String::new();
        self.record.seek(SeekFrom::Start(0)).ok()?;
        Read::take(&mut self.record, LONGEST_RECORD).read_to_string(&mut text).ok()?;
        Record::decode(&text)
    }

    fn write(&mut self, record: Option<&Record>) -> io::Result<()> {
        self.record.set_len(0)?;
        self.record.seek(SeekFrom::Start(0))?;
        self.record.write_all(record.map(Record::encode).unwrap_or_default().as_bytes())?;
        self.record.sync_all()
    }
}

#[derive(Debug, Clone)]
pub struct Installation {
    executable: PathBuf,
    previous: PathBuf,
    staged: PathBuf,
    discarded: PathBuf,
    record: PathBuf,
    check: PathBuf,
    private: &'static [&'static str],
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

impl Installation {
    pub fn current(private: &'static [&'static str]) -> Option<Self> {
        Self::of(&std::env::current_exe().ok()?, private)
    }

    fn of(running: &Path, private: &'static [&'static str]) -> Option<Self> {
        let stem = running.file_stem()?.to_str()?;
        let stem = stem.strip_suffix(PREVIOUS).unwrap_or(stem);
        let extension = running.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
        let named = |mark: &str| running.with_file_name(format!("{stem}{mark}{extension}"));
        Some(Self {
            executable: named(""),
            previous: named(PREVIOUS),
            staged: named(STAGED),
            discarded: named(DISCARDED),
            record: running.with_file_name(format!("{stem}{RECORD}")),
            check: running.with_file_name(format!("{stem}{CHECK}")),
            private,
        })
    }

    fn system(&self) -> System {
        System { private: self.private }
    }

    pub fn executable(&self) -> &Path {
        &self.executable
    }

    pub fn previous(&self) -> &Path {
        &self.previous
    }

    pub fn check_writable(&self) -> Result<(), InstallError> {
        static CHECKS: AtomicU32 = AtomicU32::new(0);
        let mut check = self.check.clone().into_os_string();
        check.push(format!(".{}.{}", std::process::id(), CHECKS.fetch_add(1, Ordering::Relaxed)));
        File::create_new(&check).and_then(|_| fs::remove_file(&check)).map_err(InstallError::ReadOnly)
    }

    fn lock(&self) -> Result<Guard, InstallError> {
        let record = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&self.record);
        Guard::over(record.map_err(InstallError::ReadOnly)?)
    }

    fn lock_existing(&self) -> Option<Guard> {
        Guard::over(OpenOptions::new().read(true).write(true).open(&self.record).ok()?).ok()
    }

    pub fn inspect(&self, running: Version) -> Option<Record> {
        let mut guard = self.lock_existing()?;
        for leftover in [&self.staged, &self.discarded] {
            let _ = remove(leftover);
        }
        let record = guard.read()?;
        if !self.previous.is_file() || (record.version != running && record.previous != running) {
            let _ = guard.write(None);
            return None;
        }
        if record.version == running && record.trial == Trial::Untried {
            let _ = guard.write(Some(&Record { trial: Trial::Started, ..record }));
        }
        Some(record)
    }

    pub fn pass_trial(&self, keep: Keep) {
        let Some(mut guard) = self.lock_existing() else { return };
        let Some(record) = guard.read() else { return };
        let _ = guard.write(Some(&Record { trial: Trial::Passed, ..record }));
        if keep == Keep::Nothing {
            self.drop_previous(&mut guard);
        }
    }

    pub fn forget_previous(&self) {
        let Some(mut guard) = self.lock_existing() else { return };
        if guard.read().is_some_and(|record| record.trial == Trial::Passed) {
            self.drop_previous(&mut guard);
        }
    }

    fn drop_previous(&self, guard: &mut Guard) {
        if remove(&self.previous).is_ok() {
            let _ = guard.write(None);
        }
    }

    pub fn install(&self, binary: &[u8], wanted: Version, running: Version) -> Result<(), InstallError> {
        self.install_with(&self.system(), SWAP, binary, wanted, running)
    }

    fn install_with(&self, tools: &impl Tools, swap: Swap, binary: &[u8], wanted: Version, running: Version) -> Result<(), InstallError> {
        self.check_writable()?;
        let mut guard = self.lock()?;
        match tools.version_of(&self.executable) {
            Ok(version) if version == running => {}
            Err(Silence::Blocked(error)) if self.executable.is_file() => return Err(InstallError::Blocked(error)),
            _ => return Err(InstallError::AlreadyReplaced),
        }
        let kept = guard.read();
        let done = self.stage(binary).map_err(InstallError::from).and_then(|()| {
            if tools.version_of(&self.staged)? != wanted {
                return Err(InstallError::Unusable);
            }
            guard.write(Some(&Record { version: wanted, previous: running, trial: Trial::Untried }))?;
            self.put_in_place(tools, swap)
        });
        if done.is_err() {
            let _ = remove(&self.staged);
            let _ = guard.write(kept.filter(|_| tools.version_of(&self.previous).is_ok_and(|version| version != running)).as_ref());
        }
        done
    }

    fn stage(&self, binary: &[u8]) -> io::Result<()> {
        remove(&self.staged)?;
        let mut file = File::create_new(&self.staged)?;
        file.write_all(binary)?;
        file.sync_all()?;
        drop(file);
        fs::set_permissions(&self.staged, fs::metadata(&self.executable)?.permissions())
    }

    fn put_in_place(&self, tools: &impl Tools, swap: Swap) -> Result<(), InstallError> {
        if swap == Swap::CopyAside {
            fs::copy(&self.executable, &self.previous)?;
            return tools.rename(&self.staged, &self.executable).map_err(|error| {
                let _ = remove(&self.previous);
                error.into()
            });
        }
        tools.rename(&self.executable, &self.previous)?;
        let Err(error) = tools.rename(&self.staged, &self.executable) else { return Ok(()) };
        self.put_back(tools, &self.previous)?;
        Err(error.into())
    }

    fn put_back(&self, tools: &impl Tools, aside: &Path) -> Result<(), InstallError> {
        let copied = |_| fs::copy(aside, &self.executable).map(drop);
        tools
            .rename(aside, &self.executable)
            .or_else(copied)
            .map_err(|error| InstallError::NotRestored { left_in: aside.display().to_string(), error })
    }

    pub fn restore(&self) -> Result<(), InstallError> {
        self.restore_with(&self.system(), SWAP)
    }

    fn restore_with(&self, tools: &impl Tools, swap: Swap) -> Result<(), InstallError> {
        self.check_writable()?;
        let mut guard = self.lock()?;
        if !self.previous.is_file() {
            return Err(InstallError::NothingKept);
        }
        tools.version_of(&self.previous)?;
        let aside = swap == Swap::MoveAside && self.executable.is_file();
        if aside {
            remove(&self.discarded)?;
            tools.rename(&self.executable, &self.discarded)?;
        }
        if let Err(error) = tools.rename(&self.previous, &self.executable) {
            if aside {
                self.put_back(tools, &self.discarded)?;
            }
            return Err(error.into());
        }
        let _ = remove(&self.discarded);
        let _ = guard.write(None);
        Ok(())
    }

    pub fn start(&self, arguments: &[&str], secrets: &[(&str, &str)]) -> io::Result<()> {
        self.opening(arguments, secrets).spawn().map(drop)
    }

    fn opening(&self, arguments: &[&str], secrets: &[(&str, &str)]) -> Command {
        let mut command = self.system().command(&self.executable);
        command.args(arguments).envs(secrets.iter().copied());
        command
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const OLD: Version = Version::new(1, 2, 0);
    const NEW: Version = Version::new(1, 3, 0);

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("installation-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("a temporary folder");
            Self(path)
        }

        fn installation(&self) -> Installation {
            let installation = Installation::of(&self.0.join("app.exe"), &[]).expect("a file name");
            fs::write(&installation.executable, OLD.to_string()).expect("the running client");
            installation
        }

        fn files(&self) -> Vec<String> {
            let mut names: Vec<String> =
                fs::read_dir(&self.0).expect("the folder").filter_map(|f| f.ok()?.file_name().into_string().ok()).collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Default)]
    struct Fake {
        renames: Cell<u32>,
        failing: &'static [u32],
        blocked: &'static str,
    }

    impl Tools for Fake {
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            self.renames.set(self.renames.get() + 1);
            if self.failing.contains(&self.renames.get()) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            fs::rename(from, to)
        }

        fn version_of(&self, executable: &Path) -> Result<Version, Silence> {
            if executable.file_name().is_some_and(|name| name == self.blocked) {
                return Err(Silence::Blocked(io::ErrorKind::PermissionDenied.into()));
            }
            content(executable).parse().map_err(|_| Silence::Stranger)
        }
    }

    fn content(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn install(installation: &Installation, tools: &Fake, swap: Swap) -> Result<(), InstallError> {
        installation.install_with(tools, swap, NEW.to_string().as_bytes(), NEW, OLD)
    }

    #[test]
    fn the_new_version_takes_the_place_and_the_old_one_is_kept() {
        for swap in [Swap::MoveAside, Swap::CopyAside] {
            let folder = Folder::new("swap");
            let installation = folder.installation();
            install(&installation, &Fake::default(), swap).expect("an update");
            assert_eq!((content(&installation.executable), content(&installation.previous)), (NEW.to_string(), OLD.to_string()));
            assert_eq!(folder.files(), ["app.exe", "app.previous.exe", "app.update"]);
        }
    }

    #[test]
    fn a_failure_between_the_renames_leaves_the_working_version() {
        for (swap, failing) in [(Swap::MoveAside, &[1][..]), (Swap::MoveAside, &[2]), (Swap::MoveAside, &[2, 3]), (Swap::CopyAside, &[1])] {
            let folder = Folder::new("between");
            let installation = folder.installation();
            let tools = Fake { failing, ..Fake::default() };
            assert!(matches!(install(&installation, &tools, swap), Err(InstallError::Files(_))), "{swap:?} {failing:?}");
            assert_eq!(content(&installation.executable), OLD.to_string(), "{swap:?} {failing:?}");
            assert!(!installation.staged.exists());
            assert_eq!(installation.inspect(OLD), None);
        }
    }

    #[test]
    fn a_failed_update_keeps_the_older_version_that_was_kept() {
        let folder = Folder::new("older");
        let installation = folder.installation();
        fs::write(&installation.previous, "1.1.0").expect("an older version");
        let record = Record { version: OLD, previous: Version::new(1, 1, 0), trial: Trial::Passed };
        fs::write(&installation.record, record.encode()).expect("its record");
        let tools = Fake { failing: &[1], ..Fake::default() };
        assert!(install(&installation, &tools, Swap::MoveAside).is_err());
        assert_eq!(installation.inspect(OLD), Some(record));
    }

    #[test]
    fn an_executable_of_another_version_is_not_installed() {
        let folder = Folder::new("version");
        let installation = folder.installation();
        for binary in [&b"1.2.9"[..], b"broken"] {
            let done = installation.install_with(&Fake::default(), SWAP, binary, NEW, OLD);
            assert!(matches!(done, Err(InstallError::Unusable)));
            assert_eq!(folder.files(), ["app.exe", "app.update"]);
            assert_eq!(content(&installation.executable), OLD.to_string());
        }
    }

    #[test]
    fn an_executable_the_system_does_not_open_is_told_apart_from_a_wrong_one() {
        for blocked in ["app.exe", "app.new.exe"] {
            let folder = Folder::new("blocked");
            let installation = folder.installation();
            let tools = Fake { blocked, ..Fake::default() };
            assert!(matches!(install(&installation, &tools, SWAP), Err(InstallError::Blocked(_))), "{blocked}");
            assert_eq!(folder.files(), ["app.exe", "app.update"]);
            assert_eq!(content(&installation.executable), OLD.to_string());
        }
    }

    #[test]
    fn two_copies_do_not_update_over_each_other() {
        let folder = Folder::new("copies");
        let installation = folder.installation();
        let held = installation.lock().expect("the first copy");
        assert!(matches!(install(&installation, &Fake::default(), SWAP), Err(InstallError::Busy)));
        drop(held);
        install(&installation, &Fake::default(), SWAP).expect("an update");
        assert!(matches!(install(&installation, &Fake::default(), SWAP), Err(InstallError::AlreadyReplaced)));
        assert_eq!(content(&installation.previous), OLD.to_string());
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_told_apart() {
        let folder = Folder::new("closed");
        let installation = Installation::of(&folder.0.join("missing").join("app.exe"), &[]).expect("a file name");
        assert!(matches!(installation.check_writable(), Err(InstallError::ReadOnly(_))));
        assert!(matches!(install(&installation, &Fake::default(), SWAP), Err(InstallError::ReadOnly(_))));
    }

    #[test]
    fn a_start_that_never_ended_well_is_seen_at_the_next_one() {
        let folder = Folder::new("trial");
        let installation = folder.installation();
        assert_eq!(installation.inspect(OLD), None);
        assert_eq!(folder.files(), ["app.exe"]);
        install(&installation, &Fake::default(), SWAP).expect("an update");
        let trial = || installation.inspect(NEW).map(|record| record.trial);
        assert_eq!(trial(), Some(Trial::Untried));
        assert_eq!(trial(), Some(Trial::Started));
        installation.forget_previous();
        assert!(installation.previous.exists(), "it is needed until the new one has started well");
        installation.pass_trial(Keep::Previous);
        assert_eq!(trial(), Some(Trial::Passed));
        installation.forget_previous();
        assert_eq!((trial(), installation.previous.exists()), (None, false));
    }

    #[test]
    fn nothing_is_kept_when_the_user_does_not_want_it() {
        let folder = Folder::new("nothing");
        let installation = folder.installation();
        install(&installation, &Fake::default(), SWAP).expect("an update");
        installation.pass_trial(Keep::Nothing);
        assert_eq!((installation.inspect(NEW), installation.previous.exists()), (None, false));
        assert!(matches!(installation.restore_with(&Fake::default(), SWAP), Err(InstallError::NothingKept)));
    }

    #[test]
    fn going_back_puts_the_previous_version_in_place() {
        for swap in [Swap::MoveAside, Swap::CopyAside] {
            let folder = Folder::new("back");
            let installation = folder.installation();
            install(&installation, &Fake::default(), swap).expect("an update");
            installation.restore_with(&Fake::default(), swap).expect("the previous version");
            assert_eq!(content(&installation.executable), OLD.to_string());
            assert_eq!(folder.files(), ["app.exe", "app.update"]);
        }
    }

    #[test]
    fn a_failure_while_going_back_leaves_the_running_version() {
        for failing in [&[1][..], &[2]] {
            let folder = Folder::new("back-fails");
            let installation = folder.installation();
            install(&installation, &Fake::default(), Swap::MoveAside).expect("an update");
            let tools = Fake { failing, ..Fake::default() };
            assert!(installation.restore_with(&tools, Swap::MoveAside).is_err());
            assert_eq!((content(&installation.executable), content(&installation.previous)), (NEW.to_string(), OLD.to_string()));
        }
    }

    #[test]
    fn the_kept_version_knows_the_place_of_the_main_one() {
        let folder = Folder::new("names");
        let installation = Installation::of(&folder.0.join("app.previous.exe"), &[]).expect("a file name");
        assert_eq!(installation.executable, folder.0.join("app.exe"));
        assert_eq!(installation.previous, folder.0.join("app.previous.exe"));
        assert_eq!(Installation::of(&folder.0.join("app"), &[]).map(|i| i.previous), Some(folder.0.join("app.previous")));
    }

    #[test]
    fn the_new_process_gets_no_arguments_and_no_private_variables() {
        let command = System { private: &["TICKET"] }.command(Path::new("app.exe"));
        assert_eq!(command.get_args().count(), 0);
        assert_eq!(command.get_envs().collect::<Vec<_>>(), [("TICKET".as_ref(), None)]);
    }

    #[test]
    fn an_update_cut_between_the_renames_is_mended_from_the_kept_version() {
        let folder = Folder::new("cut");
        let installation = folder.installation();
        let record = Record { version: NEW, previous: OLD, trial: Trial::Untried };
        fs::write(&installation.record, record.encode()).expect("the record");
        fs::rename(&installation.executable, &installation.previous).expect("the first rename");
        assert_eq!(installation.inspect(OLD), Some(record));
        installation.restore_with(&Fake::default(), Swap::MoveAside).expect("the main file");
        assert_eq!(content(&installation.executable), OLD.to_string());
    }

    #[test]
    fn a_program_that_is_not_the_client_has_no_version() {
        let folder = Folder::new("answer");
        let system = System { private: &[] };
        assert!(matches!(system.version_of(&folder.0.join("missing.exe")), Err(Silence::Blocked(_))));
        assert!(system.version_of(&folder.installation().executable).is_err());
    }

    #[test]
    fn a_secret_is_handed_in_the_environment_and_never_in_the_arguments() {
        let installation = Installation::of(Path::new("app.exe"), &["SECRET", "OTHER"]).expect("a file name");
        let command = installation.opening(&["--hotel", "es"], &[("SECRET", "invented")]);
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["--hotel", "es"]);
        let variables: Vec<_> = command.get_envs().map(|(name, value)| (name.to_str(), value.and_then(|value| value.to_str()))).collect();
        assert_eq!(variables, [(Some("OTHER"), None), (Some("SECRET"), Some("invented"))]);
    }
}
