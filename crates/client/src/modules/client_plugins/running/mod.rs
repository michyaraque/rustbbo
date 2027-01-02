mod effort;
mod heeded;
mod places;
mod saving;
mod talking;
mod tooling;
mod work;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use assets::replacements::Values;
use platform::clock::{Duration, Instant};
use plugin_host::{About, Fault, Machine, Package};
use plugins::actions::{Argument, Missing, Offer, Place, Replies};
use plugins::bubbles::Bubble;
use plugins::events::{Event, EventKind, Packed, SettingsChanged, Started, UserMoved};
use plugins::limits::SHORTEST_PERIOD;
use plugins::message::{Input, Output};
use plugins::overlay::Mark;
use plugins::packets::PacketName;
use plugins::permission::Permission;
use plugins::rhythm::Rhythm;
use plugins::ui::{Touch, Widget};
use ui::skin::Rect;

pub use self::effort::Effort;
use self::heeded::heeded;
use self::tooling::Tooling;
pub use self::work::{Asked, Finished, Job, is_about_the_same};
use self::work::{Haste, URGENT, Work};
use super::budget::Budget;
use super::changes::ChatChanges;
use super::cover::Cover;
use super::desk::{Desk, Wish};
use super::disk::Disk;
use super::kept::{Activity, Allowance, Automation, Crowd, Errands, Kept, Loans, Storage, Talks};
use super::manager::Bound;
use super::reach::{Commands, Reach};
use super::records::Records;
use super::scenery::Decor;
use super::store::{self, Saved};
use super::usage;
use super::window::Purpose;
use super::window::{tidy, touch_pictures};
use super::workbench::Diary;
use crate::host::Ctx;

#[derive(Clone)]
pub struct Shared {
    pub records: Rc<RefCell<Records>>,
    pub diary: Diary,
    pub commands: Commands,
    pub budget: Budget,
}

const TOLD_PICTURES: u32 = 8;
pub const AT_ONCE: Duration = Duration::from_millis(800);
const MOST_STEPS: usize = 50;

struct Timer {
    action: usize,
    period: f64,
    next: f64,
}

pub struct Running {
    path: PathBuf,
    cover: Cover,
    machine: Machine,
    fault: Option<Fault>,
    timers: Vec<Timer>,
    saved: Option<String>,
    windows: BTreeMap<String, Rect>,
    disk: Disk,
    unsaved_since: Option<f64>,
    spent: Duration,
    effort: Effort,
    budget: Budget,
    work: Work,
    is_reviving: bool,
    load: Option<Duration>,
    keys: Vec<Bound>,
    since: u64,
    kept: Kept,
    tooling: Option<Tooling>,
    is_led: bool,
    is_put_away: bool,
    pub chat: ChatChanges,
    pub variables: Values,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clicked {
    Inside,
    Nowhere,
}

impl Clicked {
    pub fn by(touch: Option<&Touch>) -> Self {
        if touch.is_some_and(Touch::is_a_click) { Self::Inside } else { Self::Nowhere }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Player,
    Clock,
}

impl Running {
    pub fn start(
        machine: Machine,
        path: PathBuf,
        package: Package,
        language: &'static str,
        shared: Shared,
        (saved, disk): (Saved, Disk),
    ) -> Self {
        let Saved { settings, windows, files } = saved;
        let timers = machine.description().actions.iter().enumerate().flat_map(|(action, places)| {
            places.places.iter().filter_map(move |place| match place {
                Place::Every(period) => Some(Timer { action, period: (*period).max(SHORTEST_PERIOD).as_secs_f64(), next: 0.0 }),
                _ => None,
            })
        });
        let timers = timers.collect();
        let kept = Kept {
            allowance: Allowance::default(),
            errands: Errands::default(),
            crowd: Crowd::default(),
            storage: Storage::new(store::data_folder(&path), files, disk.clone()),
            decor: Decor::default(),
            loans: Loans::default(),
            blocked: Default::default(),
            records: shared.records,
            diary: shared.diary,
            is_clicked: false,
            has_drawn_the_floor: false,
            rhythm: None,
            automation: Automation::of(machine.additions()),
            talks: Talks::default(),
            has_left_out: false,
            reach: Reach { permissions: machine.permissions().to_vec(), network: package.about.network() },
            commands: shared.commands,
        };
        let mut work = Work::default();
        work.queue(Job::new(Input::Start { settings: settings.clone() }, Cause::Clock));
        Self {
            kept,
            tooling: None,
            path,
            cover: Cover::new(package, language),
            machine,
            fault: None,
            timers,
            saved: settings,
            windows,
            disk,
            unsaved_since: None,
            spent: Duration::ZERO,
            effort: Effort::default(),
            budget: shared.budget,
            work,
            is_reviving: false,
            load: None,
            keys: Vec::new(),
            since: u64::MAX,
            is_led: false,
            is_put_away: false,
            chat: ChatChanges::default(),
            variables: Values::new(),
        }
    }

    pub fn begin(&mut self, ctx: &mut Ctx) -> Vec<Wish> {
        let is_first = self.saved.is_none();
        self.work_off(ctx, URGENT);
        let mut wishes = Vec::new();
        if self.hears(EventKind::Started) {
            wishes = self.hear(ctx, &Started { is_first }.into()).1;
        }
        if self.hears(EventKind::SettingsChanged) {
            wishes.extend(self.hear(ctx, &SettingsChanged {}.into()).1);
        }
        wishes
    }

    pub fn leave_room(&mut self) {
        self.kept.decor.leave_room();
        self.kept.crowd.forget();
    }

    pub fn decor(&self) -> &Decor {
        &self.kept.decor
    }

    pub fn loans(&self) -> &Loans {
        &self.kept.loans
    }

    pub fn take_loans(&mut self) -> Loans {
        std::mem::take(&mut self.kept.loans)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn about(&self) -> &About {
        self.cover.about()
    }

    pub fn cover(&self) -> &Cover {
        &self.cover
    }

    pub fn is_well(&self) -> bool {
        self.fault.is_none()
    }

    pub fn fault(&self) -> Option<&Fault> {
        self.fault.as_ref()
    }

    pub fn measure(&mut self, frames: u32) {
        self.load = std::mem::take(&mut self.spent).checked_div(frames);
    }

    pub fn load(&self) -> Option<Duration> {
        self.load
    }

    pub fn activity(&self) -> &Activity {
        self.kept.errands.activity()
    }

    pub fn needs(&self, permission: Permission) -> bool {
        self.is_well() && self.machine.permissions().contains(&permission)
    }

    pub fn packets(&self) -> &[PacketName] {
        if self.is_well() { &self.machine.description().packets } else { &[] }
    }

    pub fn blocked(&self) -> impl Iterator<Item = PacketName> + '_ {
        self.kept.blocked.iter().copied().filter(|_| self.is_well())
    }

    pub fn errands(&mut self, ctx: &mut Ctx, now: f64) -> Vec<Wish> {
        let mut wishes = Vec::new();
        self.follow(Cause::Clock);
        for (number, rhythm) in self.kept.errands.due(now) {
            let job = Job::new(Input::Wake { number }, Cause::Clock).in_rhythm(Some(rhythm));
            wishes.extend(self.attempt(ctx, job, Haste::Later).1);
        }
        for page in self.kept.errands.pages() {
            if self.hears(EventKind::WebPage) {
                wishes.extend(self.hear(ctx, &page.into()).1);
            }
        }
        for reply in self.kept.errands.replies() {
            if self.hears(EventKind::WebReply) {
                wishes.extend(self.hear(ctx, &reply.into()).1);
            }
        }
        wishes.extend(self.converse(ctx));
        wishes
    }

    pub fn heard(&self) -> &[EventKind] {
        &self.machine.description().heard
    }

    pub fn memory_size(&self) -> usize {
        self.machine.memory_size()
    }

    pub fn hears(&self, kind: EventKind) -> bool {
        self.is_well() && self.machine.description().heard.contains(&kind)
    }

    pub fn count(&mut self, took: Duration) {
        self.spent += took;
        self.budget.spend(took);
        self.effort.add(took);
    }

    pub fn leaves(&mut self) -> bool {
        !self.is_well() && !std::mem::replace(&mut self.is_put_away, true)
    }

    #[cfg(test)]
    pub fn fail(&mut self) {
        self.fault = Some(Fault::TooSlow("`evil`".to_owned()));
    }

    pub fn revive(&mut self) {
        self.is_reviving = true;
    }

    pub fn is_reviving(&self) -> bool {
        self.is_reviving
    }

    pub fn effort(&self) -> &Effort {
        &self.effort
    }

    pub fn effort_mut(&mut self) -> &mut Effort {
        &mut self.effort
    }

    pub fn reach(&self) -> &Reach {
        &self.kept.reach
    }

    pub fn hear(&mut self, ctx: &mut Ctx, event: &Event) -> (Option<Event>, Vec<Wish>) {
        self.hear_by(ctx, event, Cause::Clock)
    }

    pub fn hear_by(&mut self, ctx: &mut Ctx, event: &Event, cause: Cause) -> (Option<Event>, Vec<Wish>) {
        self.follow(cause);
        let haste = if event.kind().can_be_changed() { Haste::Now } else { Haste::Later };
        let (output, wishes) = self.attempt(ctx, Job::new(Input::Hear(event.clone()), cause), haste);
        let Some(Output::Heard(answer)) = output else { return (None, wishes) };
        let is_admitted = match (event, &answer) {
            (Event::Speak(before), Event::Speak(after)) => {
                before.text == after.text || self.kept.commands.admit(&after.text, &self.kept.reach)
            }
            _ => true,
        };
        (if is_admitted { heeded(event, answer) } else { None }, wishes)
    }

    pub fn hear_steps(&mut self, ctx: &mut Ctx, moves: &[UserMoved]) -> Vec<Wish> {
        if self.kept.diary.is_open() {
            self.kept.crowd.forget();
            return moves.iter().flat_map(|moved| self.hear(ctx, &moved.clone().into()).1).collect();
        }
        self.follow(Cause::Clock);
        let mut wishes = Vec::new();
        for moves in moves.chunks(MOST_STEPS) {
            if self.is_well() {
                let steps = Packed::steps(&self.kept.crowd.tell(moves));
                wishes.extend(self.attempt(ctx, Job::steps(steps), Haste::Later).1);
            }
        }
        wishes
    }

    pub fn is_led(&self) -> bool {
        self.is_led
    }

    fn follow(&mut self, cause: Cause) {
        self.is_led = cause == Cause::Player;
        if self.is_led {
            self.kept.allowance.welcome();
        }
    }

    pub fn act(
        &mut self,
        ctx: &mut Ctx,
        action: usize,
        (given, replies): (Argument, Replies),
        cause: Cause,
    ) -> (Option<(String, Purpose)>, Vec<Wish>) {
        self.follow(cause);
        let input = Input::Act { action: action as u32, given: given.clone(), replies: replies.clone() };
        let job = Job::new(input, cause).in_rhythm((cause == Cause::Clock).then_some(Rhythm::Repeated));
        let (output, wishes) = self.attempt(ctx, job, Haste::Later);
        (output.and_then(|output| self.question(ctx, action, (given, replies), &output)), wishes)
    }

    pub fn question(
        &mut self,
        ctx: &mut Ctx,
        action: usize,
        (given, replies): (Argument, Replies),
        output: &Output,
    ) -> Option<(String, Purpose)> {
        let known = self.machine.description().actions.get(action)?;
        match output {
            Output::Unanswered => Some((known.ask.to_string(), Purpose::Write { action, given })),
            Output::Unconfirmed => Some((known.confirm.to_string(), Purpose::Agree { action, given, text: replies.text })),
            Output::Missing(missing) => {
                self.explain(ctx, action, missing, &given);
                None
            }
            _ => None,
        }
    }

    fn explain(&mut self, ctx: &mut Ctx, action: usize, missing: &Missing, given: &Argument) {
        if let Some(action) = self.machine.description().actions.get(action) {
            let (id, now, why) = (&self.cover.about().id, ctx.time(), action.explain(missing, given));
            if self.kept.diary.is_kept() {
                self.kept.diary.trouble(id, &format!("`{}` did not run: {why}", action.name), now);
            }
            if let Some(told) = usage::told(self.cover.language(), action, missing, given, self.cover.phrases()) {
                Desk::new(ctx, self.cover.package(), self.cover.phrases(), &mut self.kept).tell(&told, Bubble::Notice);
            }
        }
    }

    fn first_view(&mut self, ctx: &mut Ctx, job: Job, haste: Haste) -> (Option<Vec<Widget>>, Vec<Wish>) {
        self.follow(Cause::Clock);
        if let Some(Input::View { action, given, .. }) = job.plain()
            && let Some(widgets) = self.work.take_ready(*action as usize, given)
        {
            return (Some(widgets), Vec::new());
        }
        self.see(ctx, job, haste)
    }

    pub fn opening_view(&mut self, ctx: &mut Ctx, action: usize, given: Argument) -> (Option<Vec<Widget>>, Vec<Wish>) {
        self.first_view(ctx, Job { opens: true, ..Job::view(action, given, None) }, Haste::Later)
    }

    pub fn panel_view(&mut self, ctx: &mut Ctx, action: usize, given: Argument) -> (Option<Vec<Widget>>, Vec<Wish>) {
        self.first_view(ctx, Job::view(action, given, None), Haste::Later)
    }

    pub fn view_at_once(&mut self, ctx: &mut Ctx, action: usize, given: Argument) -> (Option<Vec<Widget>>, Vec<Wish>) {
        self.first_view(ctx, Job::view(action, given, None), Haste::Within(AT_ONCE))
    }

    pub fn view_after(
        &mut self,
        ctx: &mut Ctx,
        action: usize,
        given: Argument,
        (touch, clicked): (Option<Touch>, Clicked),
    ) -> (Option<Vec<Widget>>, Vec<Wish>) {
        let cause = if touch.as_ref().is_some_and(Touch::is_on_purpose) { Cause::Player } else { Cause::Clock };
        self.follow(cause);
        self.see(ctx, Job { cause, clicked, ..Job::view(action, given, touch) }, Haste::Later)
    }

    fn see(&mut self, ctx: &mut Ctx, job: Job, haste: Haste) -> (Option<Vec<Widget>>, Vec<Wish>) {
        let (output, wishes) = self.attempt(ctx, job, haste);
        let Some(Output::View(widgets)) = output else { return (None, wishes) };
        (Some(self.polished(widgets)), wishes)
    }

    pub fn polished(&mut self, mut widgets: Vec<Widget>) -> Vec<Widget> {
        let start = Instant::now();
        tidy(&mut widgets);
        if self.machine.additions() < TOLD_PICTURES {
            touch_pictures(&mut widgets);
        }
        self.cover.phrases().translate(&mut widgets);
        self.count(start.elapsed());
        widgets
    }

    pub fn offer(&mut self, ctx: &mut Ctx, action: usize, place: usize, given: Argument) -> Offer {
        if !self.action(action).is_some_and(|action| action.asked.contains(&(place as u32))) {
            return Offer::default();
        }
        if !self.is_well() {
            return Offer { is_shown: false, ..Offer::default() };
        }
        if !self.is_busy() && !self.effort.rests() {
            let input = Input::Offer { action: action as u32, place: place as u32, given: given.clone() };
            if let Some(output) = self.attempt(ctx, Job::new(input, Cause::Clock), Haste::Now).0 {
                let offer = self.offer_in(action, place, output);
                self.work.keep_offer(action, place, given, offer);
                return offer;
            }
        }
        self.work.offered(action, place, &given).unwrap_or_else(|| {
            let place = self.action(action).and_then(|action| action.places.get(place));
            let waits = matches!(place, Some(Place::Toolbar { .. } | Place::Tab { .. } | Place::Panel { .. } | Place::Overlay));
            Offer { is_shown: self.is_well() && !waits, ..Offer::default() }
        })
    }

    fn offer_in(&self, action: usize, place: usize, output: Output) -> Offer {
        let place = self.action(action).and_then(|action| action.places.get(place));
        match output {
            Output::Offer(offer) => offer,
            Output::Missing(_) if matches!(place, Some(Place::Command(_))) => Offer::default(),
            _ => Offer { is_shown: false, ..Offer::default() },
        }
    }

    pub fn overlay(&mut self, ctx: &mut Ctx, action: usize) -> Option<Vec<Mark>> {
        let job = Job::new(Input::Overlay { action: action as u32 }, Cause::Clock);
        match self.attempt(ctx, job, Haste::Later).0 {
            Some(Output::Overlay(marks)) => Some(self.translated(marks)),
            Some(_) => Some(Vec::new()),
            None => None,
        }
    }

    pub fn translated(&self, mut marks: Vec<Mark>) -> Vec<Mark> {
        self.cover.phrases().translate_marks(&mut marks);
        marks
    }
}
