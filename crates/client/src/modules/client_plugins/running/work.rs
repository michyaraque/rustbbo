use std::collections::VecDeque;

use ahash::AHashMap;
use platform::clock::{Duration, Instant};
use plugin_host::Turn;
use plugins::actions::{Argument, Offer};
use plugins::events::{Event, Packed};
use plugins::message::{Input, Output};
use plugins::rhythm::Rhythm;
use plugins::ui::{Touch, Widget};

use super::{Cause, Clicked, Running};
use crate::host::Ctx;
use crate::modules::client_plugins::desk::{Desk, Wish};

pub const URGENT: Duration = Duration::from_millis(30);
const MOST_WAITING: usize = 500;
const BETWEEN_RENEWALS: f64 = 5.0;

pub fn is_about_the_same(one: &Argument, other: &Argument) -> bool {
    match (one, other) {
        (Argument::User(one), Argument::User(other)) => one.index == other.index,
        (Argument::Bot(one), Argument::Bot(other)) => one.index == other.index,
        (Argument::Pet(one), Argument::Pet(other)) => one.index == other.index,
        (Argument::Furni(one), Argument::Furni(other)) => one.id == other.id,
        (Argument::Friend(one), Argument::Friend(other)) => one.id == other.id,
        (one, other) => one == other,
    }
}

pub enum Asked {
    Plain(Input),
    Steps(Input<Packed>),
}

pub struct Job {
    pub asked: Asked,
    pub cause: Cause,
    pub(super) rhythm: Option<Rhythm>,
    pub(super) clicked: Clicked,
    pub opens: bool,
    pub(super) took: Duration,
}

impl Job {
    fn of(asked: Asked, cause: Cause) -> Self {
        Self { asked, cause, rhythm: None, clicked: Clicked::Nowhere, opens: false, took: Duration::ZERO }
    }

    pub(super) fn new(input: Input, cause: Cause) -> Self {
        Self::of(Asked::Plain(input), cause)
    }

    pub(super) fn steps(steps: Packed) -> Self {
        Self::of(Asked::Steps(Input::Hear(steps)), Cause::Clock)
    }

    pub(super) fn view(action: usize, given: Argument, touch: Option<Touch>) -> Self {
        Self::new(Input::View { action: action as u32, given, touch }, Cause::Clock)
    }

    pub(super) fn in_rhythm(self, rhythm: Option<Rhythm>) -> Self {
        Self { rhythm, ..self }
    }

    pub(super) fn plain(&self) -> Option<&Input> {
        match &self.asked {
            Asked::Plain(input) => Some(input),
            Asked::Steps(_) => None,
        }
    }

    fn repeats(&self, other: &Self) -> bool {
        let Some((own, other_input)) = self.plain().zip(other.plain()) else { return false };
        match own {
            Input::View { touch: None, .. } => own == other_input && self.opens == other.opens,
            Input::Overlay { .. } | Input::Wake { .. } | Input::Save => own == other_input,
            Input::Act { .. } => self.cause == Cause::Clock && other.cause == Cause::Clock && own == other_input,
            _ => false,
        }
    }

    fn takes_the_place_of(&self, other: &Self) -> bool {
        let Some((Input::View { action, given, touch: None }, Input::View { action: other_action, given: other_given, touch: None })) =
            self.plain().zip(other.plain())
        else {
            return false;
        };
        (action, self.opens) == (other_action, other.opens) && is_about_the_same(given, other_given)
    }

    fn can_be_forgotten(&self) -> bool {
        match &self.asked {
            Asked::Steps(_) | Asked::Plain(Input::Hear(_)) => true,
            Asked::Plain(Input::View { touch: Some(touch), .. }) => !touch.is_on_purpose(),
            Asked::Plain(_) => false,
        }
    }

    fn is_useless_later(&self) -> bool {
        matches!(&self.asked, Asked::Plain(Input::Hear(Event::TextShown(_) | Event::MessageShown(_))))
    }

    fn changes_the_plugin(&self) -> bool {
        match &self.asked {
            Asked::Steps(_) => true,
            Asked::Plain(input) => {
                matches!(input, Input::Hear(_) | Input::Wake { .. } | Input::Act { .. } | Input::Tool { .. } | Input::StopTool)
                    || matches!(input, Input::View { touch: Some(_), .. })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Haste {
    Now,
    Later,
    Within(Duration),
}

pub struct Finished {
    pub job: Job,
    pub output: Output,
}

#[derive(Default)]
pub struct Work {
    current: Option<Job>,
    waiting: VecDeque<Job>,
    finished: Vec<Finished>,
    owed: Vec<Wish>,
    has_missed: bool,
    renewed: f64,
    is_far_behind: bool,
    offers: AHashMap<(usize, usize), (Argument, Offer)>,
    ready: AHashMap<usize, (Argument, Vec<Widget>)>,
}

impl Work {
    pub fn is_busy(&self) -> bool {
        self.current.is_some() || !self.waiting.is_empty()
    }

    pub fn queue(&mut self, job: Job) -> bool {
        if job.is_useless_later() || self.current.iter().chain(&self.waiting).any(|other| job.repeats(other)) {
            return true;
        }
        if let Some(other) = self.waiting.iter_mut().find(|other| job.takes_the_place_of(other)) {
            *other = job;
            return true;
        }
        if self.waiting.len() >= MOST_WAITING && job.can_be_forgotten() {
            return false;
        }
        self.waiting.push_back(job);
        true
    }

    pub fn offered(&self, action: usize, place: usize, given: &Argument) -> Option<Offer> {
        self.offers.get(&(action, place)).filter(|(about, _)| is_about_the_same(about, given)).map(|(_, offer)| *offer)
    }

    pub fn keep_offer(&mut self, action: usize, place: usize, given: Argument, offer: Offer) {
        self.offers.insert((action, place), (given, offer));
    }

    pub fn take_ready(&mut self, action: usize, given: &Argument) -> Option<Vec<Widget>> {
        let (about, widgets) = self.ready.remove(&action)?;
        is_about_the_same(&about, given).then_some(widgets)
    }
}

impl Running {
    pub fn is_busy(&self) -> bool {
        self.is_well() && self.work.is_busy()
    }

    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.work.waiting.len()
    }

    pub fn has_news(&self) -> bool {
        !self.work.finished.is_empty() || !self.work.owed.is_empty() || self.work.has_missed
    }

    pub fn take_news(&mut self) -> (Vec<Finished>, Vec<Wish>) {
        (std::mem::take(&mut self.work.finished), std::mem::take(&mut self.work.owed))
    }

    pub fn has_missed_something(&mut self, now: f64) -> bool {
        if !self.work.has_missed || self.work.is_busy() || now - self.work.renewed < BETWEEN_RENEWALS {
            return false;
        }
        (self.work.renewed, self.work.has_missed) = (now, false);
        true
    }

    pub fn keep_ready(&mut self, action: usize, given: Argument, widgets: Vec<Widget>) {
        self.work.ready.insert(action, (given, widgets));
    }

    pub(super) fn attempt(&mut self, ctx: &mut Ctx, job: Job, haste: Haste) -> (Option<Output>, Vec<Wish>) {
        let start = Instant::now();
        let given = match haste {
            Haste::Now => self.effort.shortened(URGENT),
            Haste::Later => self.budget.left(),
            Haste::Within(lasts) => lasts,
        };
        if haste != Haste::Later {
            self.work_off(ctx, given);
        }
        if !self.is_well() {
            return (None, Vec::new());
        }
        let lasts = given.saturating_sub(start.elapsed());
        if self.work.is_busy() || lasts.is_zero() {
            self.work.has_missed |= haste == Haste::Now;
            if !self.work.queue(job) {
                self.kept.crowd.forget();
                if !std::mem::replace(&mut self.work.is_far_behind, true) {
                    log::warn!("plugin {} is too far behind: it does not hear everything that happens", self.cover.about().id);
                }
            }
            return (None, Vec::new());
        }
        let (done, wishes) = self.turn(ctx, job, lasts);
        (done.map(|done| done.output), wishes)
    }

    pub fn work_off(&mut self, ctx: &mut Ctx, lasts: Duration) {
        let start = Instant::now();
        while self.is_busy()
            && let Some(job) = self.work.current.take().or_else(|| self.work.waiting.pop_front())
        {
            let (done, wishes) = self.turn(ctx, job, lasts.saturating_sub(start.elapsed()));
            self.work.owed.extend(wishes);
            if let Some(done) = done {
                let news = self.conclude(done);
                self.work.finished.extend(news);
            }
            if self.work.current.is_some() || start.elapsed() >= lasts {
                break;
            }
        }
    }

    fn prepare(&mut self, ctx: &Ctx, job: &Job) {
        match job.plain() {
            Some(Input::View { .. }) => self.kept.has_drawn_the_floor = false,
            Some(Input::Tool { .. }) => self.kept.has_left_out = false,
            _ => {}
        }
        if let Some(input) = job.plain() {
            self.kept.diary.begin(&self.cover.about().id, input, &self.machine.description().actions, ctx.time());
        }
    }

    fn turn(&mut self, ctx: &mut Ctx, mut job: Job, lasts: Duration) -> (Option<Finished>, Vec<Wish>) {
        let is_new = !self.machine.is_paused();
        if is_new {
            self.prepare(ctx, &job);
        } else {
            self.kept.diary.goes_on(&self.cover.about().id);
        }
        self.is_led = job.cause == Cause::Player;
        (self.kept.rhythm, self.kept.is_clicked) = (job.rhythm, job.clicked == Clicked::Inside);
        let starts = matches!(job.plain(), Some(Input::Start { .. }));
        let (start, before) = (Instant::now(), self.spent);
        let mut desk = Desk::new(ctx, self.cover.package(), self.cover.phrases(), &mut self.kept);
        let mut client = |call| if starts { Vec::new() } else { desk.answer(call) };
        let mut is_over = || start.elapsed() >= lasts;
        let turn = match &job.asked {
            _ if !is_new => self.machine.go_on(&mut client, &mut is_over),
            Asked::Plain(input) => self.machine.begin(input, &mut client, &mut is_over),
            Asked::Steps(input) => self.machine.begin(input, &mut client, &mut is_over),
        };
        let wishes = desk.wishes;
        if self.kept.is_clicked {
            self.kept.is_clicked = false;
        } else {
            job.clicked = Clicked::Nowhere;
        }
        self.kept.rhythm = None;
        self.count(start.elapsed());
        job.took += self.spent - before;
        let output = match turn {
            Ok(Turn::NotYet) => {
                self.work.current = Some(job);
                return (None, wishes);
            }
            Ok(Turn::Done(output)) => Some(*output),
            Err(fault) => {
                self.fault = Some(fault);
                None
            }
        };
        if job.plain().is_some() {
            self.kept.diary.end(&self.cover.about().id, output.as_ref(), job.took, ctx.time());
        }
        if job.changes_the_plugin() {
            self.unsaved_since.get_or_insert(ctx.time());
        }
        (output.map(|output| Finished { job, output }), wishes)
    }

    pub(super) fn conclude(&mut self, Finished { job, output }: Finished) -> Option<Finished> {
        match (job.asked, output) {
            (Asked::Plain(Input::Save), Output::Saved(text)) => self.write(text),
            (Asked::Plain(Input::Offer { action, place, given }), output) => {
                let (action, place) = (action as usize, place as usize);
                let offer = self.offer_in(action, place, output);
                self.work.keep_offer(action, place, given, offer);
            }
            (Asked::Plain(Input::Tool { .. }), output) => self.end_tool(output),
            (asked, output) => return Some(Finished { job: Job { asked, ..job }, output }),
        }
        None
    }
}
