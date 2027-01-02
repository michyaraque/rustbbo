use platform::update::{InstallError, Record, TransferError, Trial, Version};

use super::release::Release;
use crate::engine::options::{DownloadConsent, LookTime, Updates};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    AtStart,
    ByButton,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Network,
    Damaged,
    NotSigned,
    ReadOnly,
    Busy,
    AlreadyReplaced,
    Unusable,
    Blocked,
    Files,
    NotRestored { left_in: String },
}

impl From<TransferError> for Problem {
    fn from(error: TransferError) -> Self {
        match error {
            TransferError::TooLarge { .. } => Self::Damaged,
            _ => Self::Network,
        }
    }
}

impl From<InstallError> for Problem {
    fn from(error: InstallError) -> Self {
        match error {
            InstallError::ReadOnly(_) => Self::ReadOnly,
            InstallError::Busy => Self::Busy,
            InstallError::AlreadyReplaced => Self::AlreadyReplaced,
            InstallError::Unusable | InstallError::NothingKept => Self::Unusable,
            InstallError::Blocked(_) => Self::Blocked,
            InstallError::Files(_) => Self::Files,
            InstallError::NotRestored { left_in, .. } => Self::NotRestored { left_in },
        }
    }
}

impl Problem {
    fn spoils_the_download(&self) -> bool {
        matches!(self, Self::Damaged | Self::NotSigned | Self::Unusable)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    Available(Release),
    Details(Release),
    Progress(Version),
    Ready(Version),
    Install(Version),
    Working,
    Problem(Problem),
    GoBack(Record),
    BadStart(Record),
}

impl Prompt {
    pub fn is_a_notice(&self) -> bool {
        matches!(self, Self::Available(_) | Self::Ready(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    No,
    Other,
    Yes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Unknown,
    Looking,
    UpToDate,
    LookFailed,
    Available(Version),
    Downloading(Version, u8),
    Ready(Version),
    OnClose(Version),
    Installing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Started { kept: Option<Version>, record: Option<Record>, running: Version },
    LookPressed,
    ShowPressed,
    GoBackPressed,
    Looked(Result<Option<Release>, TransferError>),
    Progressed(u8),
    Downloaded(Result<(), Problem>),
    Installed(Result<(), Problem>),
    Restored(Result<(), Problem>),
    Answered(Choice),
    PolicyChanged,
    RanWell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Look,
    NoteLook,
    Download(Release),
    Abandon,
    Clear,
    Install(Version),
    Restore,
    Skip(Version),
    OpenPage(Option<Version>),
    PassTrial,
    ForgetPrevious,
    Restart,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Offer {
    #[default]
    Nothing,
    Found(Release),
    Downloading {
        release: Release,
        percent: u8,
        consent: DownloadConsent,
    },
    Ready(Version),
    OnClose(Version),
    Installing(Version),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    UpToDate,
    Failed,
}

#[derive(Debug, Default)]
pub struct Machine {
    looking: Option<Asked>,
    outcome: Option<Outcome>,
    offer: Offer,
    prompt: Option<Prompt>,
    record: Option<Record>,
    running: Option<Version>,
}

impl Machine {
    pub fn prompt(&self) -> Option<&Prompt> {
        self.prompt.as_ref()
    }

    pub fn status(&self) -> Status {
        match &self.offer {
            Offer::Downloading { release, percent, .. } => Status::Downloading(release.version, *percent),
            Offer::Installing(_) => Status::Installing,
            Offer::OnClose(version) => Status::OnClose(*version),
            Offer::Ready(version) => Status::Ready(*version),
            _ if self.looking.is_some() => Status::Looking,
            Offer::Found(release) => Status::Available(release.version),
            Offer::Nothing => match self.outcome {
                Some(Outcome::UpToDate) => Status::UpToDate,
                Some(Outcome::Failed) => Status::LookFailed,
                None => Status::Unknown,
            },
        }
    }

    pub fn kept_version(&self) -> Option<Version> {
        self.record.filter(|record| Some(record.previous) != self.running).map(|record| record.previous)
    }

    pub fn install_on_close(&self) -> Option<Version> {
        match self.offer {
            Offer::OnClose(version) => Some(version),
            _ => None,
        }
    }

    pub fn is_looking_at_start(&self) -> bool {
        self.looking == Some(Asked::AtStart)
    }

    pub fn is_on_trial(&self) -> bool {
        let tried = self.record.is_some_and(|record| Some(record.version) == self.running && record.trial != Trial::Passed);
        tried && !matches!(self.prompt, Some(Prompt::BadStart(_)))
    }

    pub fn take(&mut self, input: Input, policy: &Updates) -> Vec<Command> {
        match input {
            Input::Started { kept, record, running } => self.started(kept, record, running, policy),
            Input::LookPressed => self.look(Asked::ByButton, policy),
            Input::ShowPressed => self.show(),
            Input::GoBackPressed => {
                if let Some(record) = self.record.filter(|_| self.kept_version().is_some() && !self.is_working()) {
                    self.prompt = Some(Prompt::GoBack(record));
                }
                Vec::new()
            }
            Input::Looked(found) => self.looked(found, policy),
            Input::Progressed(arrived) => {
                if let Offer::Downloading { percent, .. } = &mut self.offer {
                    *percent = arrived;
                }
                Vec::new()
            }
            Input::Downloaded(done) => self.downloaded(done),
            Input::Installed(Ok(())) => vec![Command::Restart],
            Input::Installed(Err(problem)) => self.not_installed(problem),
            Input::Restored(Ok(())) => vec![Command::Restart],
            Input::Restored(Err(problem)) => {
                self.prompt = Some(Prompt::Problem(problem));
                Vec::new()
            }
            Input::Answered(choice) => self.answered(choice, policy),
            Input::PolicyChanged => self.policy_changed(policy),
            Input::RanWell => self.ran_well(policy),
        }
    }

    fn is_working(&self) -> bool {
        matches!(self.offer, Offer::Installing(_)) || self.prompt == Some(Prompt::Working)
    }

    fn announce(&mut self, notice: Prompt) {
        if self.prompt.as_ref().is_none_or(Prompt::is_a_notice) {
            self.prompt = Some(notice);
        }
    }

    fn started(&mut self, kept: Option<Version>, record: Option<Record>, running: Version, policy: &Updates) -> Vec<Command> {
        self.running = Some(running);
        self.record = record;
        if let Some(record) = record {
            let failed = if record.version == running { record.trial == Trial::Started } else { record.trial != Trial::Passed };
            if failed {
                self.prompt = Some(Prompt::BadStart(record));
            }
        }
        if policy.look == LookTime::Never {
            return if kept.is_some() { vec![Command::Clear] } else { Vec::new() };
        }
        if let Some(version) = kept {
            self.offer = Offer::Ready(version);
        }
        if policy.look == LookTime::OnRequest {
            return Vec::new();
        }
        if let Some(version) = kept {
            self.announce(Prompt::Ready(version));
        }
        self.look(Asked::AtStart, policy)
    }

    fn look(&mut self, asked: Asked, policy: &Updates) -> Vec<Command> {
        let busy = self.is_working() || matches!(self.offer, Offer::Downloading { .. });
        if policy.look == LookTime::Never || self.looking.is_some() || busy {
            return Vec::new();
        }
        self.looking = Some(asked);
        vec![Command::Look]
    }

    fn looked(&mut self, found: Result<Option<Release>, TransferError>, policy: &Updates) -> Vec<Command> {
        let Some(asked) = self.looking.take() else { return Vec::new() };
        let Ok(found) = found else {
            self.outcome = Some(Outcome::Failed);
            return Vec::new();
        };
        self.outcome = Some(Outcome::UpToDate);
        let mut commands = vec![Command::NoteLook];
        let Some(release) = found.filter(|release| self.is_news(release, asked, policy)) else { return commands };
        self.offer = Offer::Found(release.clone());
        if asked == Asked::ByButton {
            self.prompt = Some(Prompt::Details(release));
        } else if policy.download == DownloadConsent::Automatic && release.archive.is_ok() {
            commands.extend(self.download(release, DownloadConsent::Automatic));
        } else {
            self.announce(Prompt::Available(release));
        }
        commands
    }

    fn is_news(&self, release: &Release, asked: Asked, policy: &Updates) -> bool {
        let known = match self.offer {
            Offer::Ready(version) | Offer::OnClose(version) | Offer::Installing(version) => release.version <= version,
            _ => false,
        };
        !known && (asked == Asked::ByButton || policy.skipped != Some(release.version))
    }

    fn download(&mut self, release: Release, consent: DownloadConsent) -> Vec<Command> {
        self.offer = Offer::Downloading { release: release.clone(), percent: 0, consent };
        vec![Command::Download(release)]
    }

    fn take_download(&mut self) -> Option<(Release, DownloadConsent)> {
        match std::mem::take(&mut self.offer) {
            Offer::Downloading { release, consent, .. } => Some((release, consent)),
            other => {
                self.offer = other;
                None
            }
        }
    }

    fn downloaded(&mut self, done: Result<(), Problem>) -> Vec<Command> {
        let Some((release, consent)) = self.take_download() else { return Vec::new() };
        let watching = matches!(self.prompt, Some(Prompt::Progress(_)));
        match done {
            Ok(()) => {
                self.offer = Offer::Ready(release.version);
                let notice = Prompt::Ready(release.version);
                if watching { self.prompt = Some(notice) } else { self.announce(notice) }
            }
            Err(problem) => {
                self.offer = Offer::Found(release.clone());
                if consent == DownloadConsent::Ask {
                    self.prompt = Some(Prompt::Problem(problem));
                } else {
                    self.announce(Prompt::Available(release));
                }
            }
        }
        Vec::new()
    }

    fn not_installed(&mut self, problem: Problem) -> Vec<Command> {
        let Offer::Installing(version) = self.offer else { return Vec::new() };
        let spoiled = problem.spoils_the_download();
        self.offer = if spoiled { Offer::Nothing } else { Offer::Ready(version) };
        self.prompt = Some(Prompt::Problem(problem));
        if spoiled { vec![Command::Clear] } else { Vec::new() }
    }

    fn show(&mut self) -> Vec<Command> {
        if self.is_working() {
            return Vec::new();
        }
        self.prompt = match &self.offer {
            Offer::Found(release) => Some(Prompt::Details(release.clone())),
            Offer::Downloading { release, .. } => Some(Prompt::Progress(release.version)),
            Offer::Ready(version) | Offer::OnClose(version) => Some(Prompt::Install(*version)),
            Offer::Nothing | Offer::Installing(_) => return Vec::new(),
        };
        Vec::new()
    }

    fn stop_download(&mut self) -> Vec<Command> {
        let Some((release, _)) = self.take_download() else { return Vec::new() };
        self.offer = Offer::Found(release);
        if matches!(self.prompt, Some(Prompt::Progress(_))) {
            self.prompt = None;
        }
        vec![Command::Abandon]
    }

    fn answered(&mut self, choice: Choice, policy: &Updates) -> Vec<Command> {
        let Some(prompt) = self.prompt.take() else { return Vec::new() };
        match (prompt, choice) {
            (Prompt::Available(release), Choice::Yes) => self.prompt = Some(Prompt::Details(release)),
            (Prompt::Details(release), Choice::Yes) if release.archive.is_ok() && policy.look != LookTime::Never => {
                self.prompt = Some(Prompt::Progress(release.version));
                return self.download(release, DownloadConsent::Ask);
            }
            (Prompt::Details(release), Choice::Yes) => return vec![Command::OpenPage(Some(release.version))],
            (Prompt::Details(release), Choice::Other) => {
                self.offer = Offer::Nothing;
                self.outcome = None;
                return vec![Command::Skip(release.version)];
            }
            (Prompt::Progress(_), Choice::No) => return self.stop_download(),
            (Prompt::Ready(version), Choice::Yes) => self.prompt = Some(Prompt::Install(version)),
            (Prompt::Install(version), Choice::Yes) => {
                self.offer = Offer::Installing(version);
                self.prompt = Some(Prompt::Working);
                return vec![Command::Install(version)];
            }
            (Prompt::Install(version), Choice::Other) => self.offer = Offer::OnClose(version),
            (Prompt::Install(version), Choice::No) => self.offer = Offer::Ready(version),
            (Prompt::Problem(_), Choice::Yes) => {
                let version = match &self.offer {
                    Offer::Found(release) => Some(release.version),
                    Offer::Ready(version) => Some(*version),
                    _ => None,
                };
                return vec![Command::OpenPage(version)];
            }
            (Prompt::GoBack(record) | Prompt::BadStart(record), Choice::Yes) => {
                self.prompt = Some(Prompt::Working);
                return vec![Command::Skip(record.version), Command::Restore];
            }
            (Prompt::BadStart(_), _) => match self.offer.clone() {
                Offer::Found(release) => self.announce(Prompt::Available(release)),
                Offer::Ready(version) => self.announce(Prompt::Ready(version)),
                _ => {}
            },
            (prompt @ (Prompt::Progress(_) | Prompt::Working), _) => self.prompt = Some(prompt),
            _ => {}
        }
        Vec::new()
    }

    fn policy_changed(&mut self, policy: &Updates) -> Vec<Command> {
        let mut commands = Vec::new();
        if policy.look == LookTime::Never {
            self.looking = None;
            self.outcome = None;
            if !self.is_working() {
                self.offer = Offer::Nothing;
                if !matches!(self.prompt, Some(Prompt::GoBack(_) | Prompt::BadStart(_))) {
                    self.prompt = None;
                }
                commands.extend([Command::Abandon, Command::Clear]);
            }
        } else if policy.download == DownloadConsent::Ask
            && matches!(self.offer, Offer::Downloading { consent: DownloadConsent::Automatic, .. })
        {
            commands.extend(self.stop_download());
        }
        if !policy.keep_previous
            && !self.is_working()
            && self.record.is_some_and(|record| record.trial == Trial::Passed && Some(record.version) == self.running)
        {
            self.record = None;
            if matches!(self.prompt, Some(Prompt::GoBack(_))) {
                self.prompt = None;
            }
            commands.push(Command::ForgetPrevious);
        }
        commands
    }

    fn ran_well(&mut self, policy: &Updates) -> Vec<Command> {
        if !self.is_on_trial() {
            return Vec::new();
        }
        self.record = self.record.map(|record| Record { trial: Trial::Passed, ..record }).filter(|_| policy.keep_previous);
        vec![Command::PassTrial]
    }
}

#[cfg(test)]
mod tests {
    use super::super::release::{Archive, Obstacle};
    use super::*;

    const OLD: Version = Version::new(1, 2, 0);
    const NEW: Version = Version::new(1, 3, 0);

    fn release(version: Version) -> Release {
        Release { version, notes: "notes".into(), archive: Ok(Archive { name: "a.zip".into(), size: 10, sha256: String::new() }) }
    }

    fn policy(look: LookTime, download: DownloadConsent) -> Updates {
        Updates { look, download, ..Updates::default() }
    }

    fn started(machine: &mut Machine, policy: &Updates) -> Vec<Command> {
        machine.take(Input::Started { kept: None, record: None, running: OLD }, policy)
    }

    fn found(policy: &Updates) -> Machine {
        let mut machine = Machine::default();
        started(&mut machine, policy);
        machine.take(Input::Looked(Ok(Some(release(NEW)))), policy);
        machine
    }

    fn answer(machine: &mut Machine, choice: Choice) -> Vec<Command> {
        machine.take(Input::Answered(choice), &Updates::default())
    }

    fn ready() -> Machine {
        let mut machine = found(&Updates::default());
        answer(&mut machine, Choice::Yes);
        assert_eq!(answer(&mut machine, Choice::Yes), [Command::Download(release(NEW))]);
        machine.take(Input::Downloaded(Ok(())), &Updates::default());
        machine
    }

    #[test]
    fn it_looks_at_start_only_when_the_setting_says_so() {
        let looks = |look| started(&mut Machine::default(), &policy(look, DownloadConsent::Ask));
        assert_eq!(looks(LookTime::AtStart), [Command::Look]);
        assert_eq!(looks(LookTime::OnRequest), []);
        assert_eq!(looks(LookTime::Never), []);
    }

    #[test]
    fn the_button_looks_unless_updates_are_off() {
        let presses = |look| Machine::default().take(Input::LookPressed, &policy(look, DownloadConsent::Ask));
        assert_eq!(presses(LookTime::OnRequest), [Command::Look]);
        assert_eq!(presses(LookTime::AtStart), [Command::Look]);
        assert_eq!(presses(LookTime::Never), []);
    }

    #[test]
    fn a_found_version_is_only_announced() {
        let policy = Updates::default();
        let mut machine = Machine::default();
        started(&mut machine, &policy);
        assert_eq!(machine.take(Input::Looked(Ok(Some(release(NEW)))), &policy), [Command::NoteLook]);
        assert_eq!(machine.prompt(), Some(&Prompt::Available(release(NEW))));
        assert_eq!(answer(&mut machine, Choice::No), []);
        assert_eq!((machine.prompt(), machine.status()), (None, Status::Available(NEW)));
    }

    #[test]
    fn saying_no_at_each_step_does_nothing() {
        let mut machine = found(&Updates::default());
        answer(&mut machine, Choice::Yes);
        assert_eq!(answer(&mut machine, Choice::No), []);
        assert_eq!(machine.prompt(), None);

        let mut machine = ready();
        assert_eq!(answer(&mut machine, Choice::No), []);
        assert_eq!((machine.prompt(), machine.status()), (None, Status::Ready(NEW)));

        let mut machine = ready();
        answer(&mut machine, Choice::Yes);
        assert_eq!(machine.prompt(), Some(&Prompt::Install(NEW)));
        assert_eq!(answer(&mut machine, Choice::No), []);
        assert_eq!((machine.prompt(), machine.install_on_close()), (None, None));
    }

    #[test]
    fn installing_always_needs_its_own_yes() {
        let policy = policy(LookTime::AtStart, DownloadConsent::Automatic);
        let mut machine = Machine::default();
        started(&mut machine, &policy);
        let commands = machine.take(Input::Looked(Ok(Some(release(NEW)))), &policy);
        assert_eq!(commands, [Command::NoteLook, Command::Download(release(NEW))]);
        assert_eq!(machine.prompt(), None);
        assert_eq!(machine.take(Input::Downloaded(Ok(())), &policy), []);
        assert_eq!(machine.prompt(), Some(&Prompt::Ready(NEW)));
        assert_eq!(answer(&mut machine, Choice::Yes), []);
        assert_eq!(answer(&mut machine, Choice::Yes), [Command::Install(NEW)]);
        assert_eq!(answer(&mut machine, Choice::Yes), [], "one yes installs once");
        assert_eq!(machine.take(Input::Installed(Ok(())), &policy), [Command::Restart]);
    }

    #[test]
    fn it_installs_on_close_only_when_that_was_chosen_and_it_can_be_undone() {
        let mut machine = ready();
        assert_eq!(machine.install_on_close(), None);
        answer(&mut machine, Choice::Yes);
        assert_eq!(answer(&mut machine, Choice::Other), []);
        assert_eq!(machine.install_on_close(), Some(NEW));
        machine.take(Input::ShowPressed, &Updates::default());
        answer(&mut machine, Choice::No);
        assert_eq!(machine.install_on_close(), None);
    }

    #[test]
    fn a_cancelled_download_is_abandoned_and_its_result_ignored() {
        let mut machine = found(&Updates::default());
        answer(&mut machine, Choice::Yes);
        answer(&mut machine, Choice::Yes);
        assert_eq!(machine.prompt(), Some(&Prompt::Progress(NEW)));
        assert_eq!(answer(&mut machine, Choice::No), [Command::Abandon]);
        assert_eq!(machine.take(Input::Downloaded(Ok(())), &Updates::default()), []);
        assert_eq!((machine.prompt(), machine.status()), (None, Status::Available(NEW)));
    }

    #[test]
    fn turning_updates_off_stops_and_deletes_everything() {
        let off = policy(LookTime::Never, DownloadConsent::Ask);
        let mut downloading = found(&Updates::default());
        answer(&mut downloading, Choice::Yes);
        answer(&mut downloading, Choice::Yes);
        let mut accepted = ready();
        answer(&mut accepted, Choice::Yes);
        answer(&mut accepted, Choice::Other);
        let mut looking = Machine::default();
        started(&mut looking, &Updates::default());
        for mut machine in [downloading, ready(), accepted, looking] {
            assert_eq!(machine.take(Input::PolicyChanged, &off), [Command::Abandon, Command::Clear]);
            assert_eq!((machine.prompt(), machine.status(), machine.install_on_close()), (None, Status::Unknown, None));
            assert_eq!(machine.take(Input::Looked(Ok(Some(release(NEW)))), &off), []);
            assert_eq!(machine.take(Input::Downloaded(Ok(())), &off), []);
            assert_eq!(machine.prompt(), None);
        }
        let kept = Input::Started { kept: Some(NEW), record: None, running: OLD };
        assert_eq!(Machine::default().take(kept, &off), [Command::Clear]);
    }

    #[test]
    fn taking_back_the_automatic_download_stops_it() {
        let automatic = policy(LookTime::AtStart, DownloadConsent::Automatic);
        let mut machine = found(&automatic);
        assert_eq!(machine.take(Input::PolicyChanged, &automatic), []);
        assert_eq!(machine.take(Input::PolicyChanged, &Updates::default()), [Command::Abandon]);
        assert_eq!(machine.status(), Status::Available(NEW));
    }

    #[test]
    fn a_skipped_version_stays_silent_until_asked_or_replaced() {
        let mut machine = found(&Updates::default());
        answer(&mut machine, Choice::Yes);
        assert_eq!(answer(&mut machine, Choice::Other), [Command::Skip(NEW)]);
        assert_eq!((machine.prompt(), machine.status()), (None, Status::Unknown));
        let skipping = Updates { skipped: Some(NEW), download: DownloadConsent::Automatic, ..Updates::default() };
        let mut machine = Machine::default();
        started(&mut machine, &skipping);
        assert_eq!(machine.take(Input::Looked(Ok(Some(release(NEW)))), &skipping), [Command::NoteLook]);
        assert_eq!(machine.prompt(), None);
        machine.take(Input::LookPressed, &skipping);
        assert_eq!(machine.take(Input::Looked(Ok(Some(release(NEW)))), &skipping), [Command::NoteLook]);
        assert_eq!(machine.prompt(), Some(&Prompt::Details(release(NEW))));
        assert!(matches!(found(&Updates { skipped: Some(OLD), ..Updates::default() }).prompt(), Some(Prompt::Available(_))));
    }

    #[test]
    fn a_release_that_cannot_be_checked_only_opens_the_page() {
        let unsigned = Release { archive: Err(Obstacle::NotSigned), ..release(NEW) };
        let automatic = policy(LookTime::AtStart, DownloadConsent::Automatic);
        let mut machine = Machine::default();
        started(&mut machine, &automatic);
        assert_eq!(machine.take(Input::Looked(Ok(Some(unsigned))), &automatic), [Command::NoteLook]);
        answer(&mut machine, Choice::Yes);
        assert_eq!(answer(&mut machine, Choice::Yes), [Command::OpenPage(Some(NEW))]);
    }

    #[test]
    fn a_failed_download_says_why_and_offers_the_page() {
        let mut machine = found(&Updates::default());
        answer(&mut machine, Choice::Yes);
        answer(&mut machine, Choice::Yes);
        machine.take(Input::Downloaded(Err(Problem::NotSigned)), &Updates::default());
        assert_eq!(machine.prompt(), Some(&Prompt::Problem(Problem::NotSigned)));
        assert_eq!(answer(&mut machine, Choice::Yes), [Command::OpenPage(Some(NEW))]);
    }

    #[test]
    fn a_failed_install_leaves_things_as_they_were() {
        for (problem, commands) in [(Problem::Files, vec![]), (Problem::NotSigned, vec![Command::Clear])] {
            let mut machine = ready();
            answer(&mut machine, Choice::Yes);
            answer(&mut machine, Choice::Yes);
            assert_eq!(machine.prompt(), Some(&Prompt::Working));
            assert_eq!(machine.take(Input::Installed(Err(problem.clone())), &Updates::default()), commands);
            assert_eq!(machine.prompt(), Some(&Prompt::Problem(problem)));
        }
    }

    #[test]
    fn a_look_that_fails_is_quiet() {
        let mut machine = Machine::default();
        started(&mut machine, &Updates::default());
        assert_eq!(machine.take(Input::Looked(Err(TransferError::Status(500))), &Updates::default()), []);
        assert_eq!((machine.prompt(), machine.status()), (None, Status::LookFailed));
    }

    #[test]
    fn a_download_from_another_day_is_offered_again() {
        let kept = |look| {
            let mut machine = Machine::default();
            machine.take(Input::Started { kept: Some(NEW), record: None, running: OLD }, &policy(look, DownloadConsent::Ask));
            machine
        };
        assert_eq!(kept(LookTime::AtStart).prompt(), Some(&Prompt::Ready(NEW)));
        let quiet = kept(LookTime::OnRequest);
        assert_eq!((quiet.prompt(), quiet.status()), (None, Status::Ready(NEW)));
        let mut machine = kept(LookTime::AtStart);
        machine.take(Input::Looked(Ok(Some(release(Version::new(1, 4, 0))))), &Updates::default());
        assert_eq!(machine.status(), Status::Available(Version::new(1, 4, 0)));
    }

    fn updated(trial: Trial, running: Version) -> (Machine, Vec<Command>) {
        let record = Record { version: NEW, previous: OLD, trial };
        let mut machine = Machine::default();
        let commands =
            machine.take(Input::Started { kept: None, record: Some(record), running }, &policy(LookTime::OnRequest, DownloadConsent::Ask));
        (machine, commands)
    }

    #[test]
    fn a_first_start_that_goes_well_ends_the_trial() {
        let (mut machine, commands) = updated(Trial::Untried, NEW);
        assert_eq!((commands, machine.prompt(), machine.kept_version()), (vec![], None, Some(OLD)));
        assert_eq!(machine.take(Input::RanWell, &Updates::default()), [Command::PassTrial]);
        assert_eq!(machine.take(Input::RanWell, &Updates::default()), []);
        assert_eq!(machine.kept_version(), Some(OLD));
        let (mut machine, _) = updated(Trial::Untried, NEW);
        machine.take(Input::RanWell, &Updates { keep_previous: false, ..Updates::default() });
        assert_eq!(machine.kept_version(), None);
    }

    #[test]
    fn a_bad_start_asks_before_going_back() {
        let (mut machine, commands) = updated(Trial::Started, NEW);
        assert_eq!(commands, []);
        assert!(matches!(machine.prompt(), Some(Prompt::BadStart(_))));
        assert_eq!(machine.take(Input::RanWell, &Updates::default()), [], "it waits for the answer");
        assert_eq!(answer(&mut machine, Choice::Yes), [Command::Skip(NEW), Command::Restore]);
        assert_eq!(machine.take(Input::Restored(Ok(())), &Updates::default()), [Command::Restart]);

        let (mut machine, _) = updated(Trial::Started, NEW);
        assert_eq!(answer(&mut machine, Choice::No), []);
        assert_eq!(machine.take(Input::RanWell, &Updates::default()), [Command::PassTrial]);
    }

    #[test]
    fn opening_the_kept_version_by_hand_offers_to_make_it_the_main_one() {
        assert!(matches!(updated(Trial::Untried, OLD).0.prompt(), Some(Prompt::BadStart(_))));
        assert_eq!(updated(Trial::Passed, OLD).0.prompt(), None);
    }

    #[test]
    fn going_back_is_asked_too() {
        let (mut machine, _) = updated(Trial::Passed, NEW);
        assert_eq!(machine.take(Input::GoBackPressed, &Updates::default()), []);
        assert!(matches!(machine.prompt(), Some(Prompt::GoBack(_))));
        assert_eq!(answer(&mut machine, Choice::No), []);
        machine.take(Input::GoBackPressed, &Updates::default());
        assert_eq!(answer(&mut machine, Choice::Yes), [Command::Skip(NEW), Command::Restore]);
    }

    #[test]
    fn not_keeping_the_previous_version_deletes_it_only_after_the_trial() {
        let nothing = Updates { keep_previous: false, look: LookTime::OnRequest, ..Updates::default() };
        assert_eq!(updated(Trial::Untried, NEW).0.take(Input::PolicyChanged, &nothing), []);
        let (mut machine, _) = updated(Trial::Passed, NEW);
        assert_eq!(machine.take(Input::PolicyChanged, &nothing), [Command::ForgetPrevious]);
        assert_eq!(machine.kept_version(), None);
    }
}
