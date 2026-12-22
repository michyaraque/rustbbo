use platform::clock;
use platform::update::{Keep, Version};

use super::jobs::{self, Jobs};
use super::machine::{Choice, Command, Input, Machine, Prompt, Status};
use super::source::{self, Origin};
use super::workshop::Workshop;
use crate::engine::options::{DownloadConsent, LookTime, Updates};
use crate::host::Settings;

const GOOD_START: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateRequest {
    Look,
    Show,
    GoBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    BeforeTheFirstFrame,
    BeforeTheGame,
    Inspecting,
    Started,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Loading,
    Loaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    GoOn,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Decisions {
    look: LookTime,
    download: DownloadConsent,
    keep_previous: bool,
}

impl Decisions {
    fn of(policy: &Updates) -> Self {
        Self { look: policy.look, download: policy.download, keep_previous: policy.keep_previous }
    }
}

#[derive(Default)]
pub struct Updater {
    machine: Machine,
    jobs: Jobs,
    shop: Option<Workshop>,
    stage: Stage,
    found: Option<Input>,
    decisions: Option<Decisions>,
    clock: f32,
    restarting: bool,
}

fn keep(policy: &Updates) -> Keep {
    if policy.keep_previous { Keep::Previous } else { Keep::Nothing }
}

impl Updater {
    pub fn status(&self) -> Status {
        self.machine.status()
    }

    pub fn kept_version(&self) -> Option<Version> {
        self.machine.kept_version()
    }

    pub fn prompt(&self) -> Option<&Prompt> {
        self.machine.prompt()
    }

    pub fn shop(&self) -> Option<&Workshop> {
        self.shop.as_ref()
    }

    pub fn request(&mut self, request: UpdateRequest, policy: &mut Updates) -> Next {
        self.take(
            match request {
                UpdateRequest::Look => Input::LookPressed,
                UpdateRequest::Show => Input::ShowPressed,
                UpdateRequest::GoBack => Input::GoBackPressed,
            },
            policy,
        )
    }

    pub fn answer(&mut self, choice: Choice, policy: &mut Updates) -> Next {
        self.take(Input::Answered(choice), policy)
    }

    pub fn advance(&mut self, policy: &mut Updates, settings: &Settings, game: Game, dt: f32) -> Next {
        match self.stage {
            Stage::BeforeTheFirstFrame => self.stage = Stage::BeforeTheGame,
            Stage::BeforeTheGame => {
                self.stage = Stage::Inspecting;
                self.shop = Workshop::open(&settings.variables, settings.cache_dir.as_deref());
                if let Some(shop) = &self.shop {
                    self.jobs.inspect(shop);
                }
            }
            Stage::Inspecting => {
                if self.found.is_none() {
                    self.found = self.jobs.poll();
                }
                if game == Game::Loaded
                    && let Some(found) = self.found.take()
                {
                    self.stage = Stage::Started;
                    self.decisions = Some(Decisions::of(policy));
                    let quiet = settings.demo && self.shop.as_ref().is_some_and(|shop| shop.source.origin == Origin::Official);
                    if quiet && policy.look == LookTime::AtStart {
                        let mut quiet = Updates { look: LookTime::OnRequest, ..*policy };
                        return self.take(found, &mut quiet);
                    }
                    return self.take(found, policy);
                }
            }
            Stage::Started => return self.follow(policy, dt),
        }
        Next::GoOn
    }

    fn follow(&mut self, policy: &mut Updates, dt: f32) -> Next {
        let decisions = Some(Decisions::of(policy));
        if self.decisions != decisions {
            self.decisions = decisions;
            self.take(Input::PolicyChanged, policy);
        }
        if self.machine.is_on_trial() {
            self.clock += dt;
            if self.clock >= GOOD_START {
                self.take(Input::RanWell, policy);
            }
        }
        while let Some(input) = self.jobs.poll() {
            if self.take(input, policy) == Next::Quit {
                return Next::Quit;
            }
        }
        Next::GoOn
    }

    fn take(&mut self, input: Input, policy: &mut Updates) -> Next {
        let mut next = Next::GoOn;
        for command in self.machine.take(input, policy) {
            if self.run(command, policy) == Next::Quit {
                next = Next::Quit;
            }
        }
        next
    }

    fn run(&mut self, command: Command, policy: &mut Updates) -> Next {
        let Some(shop) = &self.shop else { return Next::GoOn };
        match command {
            Command::Look => self.jobs.look(shop),
            Command::NoteLook => policy.looked_ms = Some(clock::unix_millis()),
            Command::Download(release) => self.jobs.download(shop, release),
            Command::Abandon => {
                self.jobs.abandon();
                if policy.look == LookTime::Never {
                    self.jobs.forget_look();
                }
            }
            Command::Clear => jobs::quietly(shop, Workshop::clear),
            Command::Install(version) => self.jobs.install(shop, version),
            Command::Restore => self.jobs.restore(shop),
            Command::Skip(version) => policy.skipped = Some(version),
            Command::OpenPage(version) => crate::engine::browser::open(&source::page(version)),
            Command::PassTrial => {
                let keep = keep(policy);
                jobs::quietly(shop, move |shop| shop.pass_trial(keep));
            }
            Command::ForgetPrevious => jobs::quietly(shop, Workshop::forget_previous),
            Command::Restart => {
                self.restarting = true;
                return Next::Quit;
            }
        }
        Next::GoOn
    }

    pub fn leave(&mut self, policy: &Updates) {
        self.jobs.abandon();
        self.jobs.finish_step();
        let Some(shop) = self.shop.take() else { return };
        if self.restarting {
            return shop.start();
        }
        if self.machine.is_on_trial() {
            shop.pass_trial(keep(policy));
        }
        if let Some(version) = self.machine.install_on_close()
            && let Err(problem) = shop.install(version)
        {
            log::warn!("the update was not installed: {problem:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use super::*;

    fn visits(look: LookTime) -> u32 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let url = format!("client.update.url=http://{}/latest", listener.local_addr().expect("the port"));
        let visits = Arc::new(AtomicU32::new(0));
        let counted = visits.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                counted.fetch_add(1, Ordering::SeqCst);
                let _ = stream.read(&mut [0; 1024]);
            }
        });
        let settings = Settings { variables: vec![url], demo: true, ..Settings::default() };
        let mut policy = Updates { look, ..Updates::default() };
        let mut updater = Updater::default();
        for _ in 0..60 {
            updater.advance(&mut policy, &settings, Game::Loaded, 0.01);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(updater.stage, Stage::Started);
        visits.load(Ordering::SeqCst)
    }

    #[test]
    fn never_and_only_with_the_button_make_no_request_at_start() {
        assert_eq!(visits(LookTime::Never), 0);
        assert_eq!(visits(LookTime::OnRequest), 0);
        assert_eq!(visits(LookTime::AtStart), 1);
    }

    #[test]
    fn nothing_starts_before_the_first_frame() {
        let mut updater = Updater::default();
        updater.advance(&mut Updates::default(), &Settings { demo: true, ..Settings::default() }, Game::Loading, 0.01);
        assert!(updater.shop().is_none());
    }
}
