mod effort;
mod heeded;
mod places;
mod saving;
mod talking;
pub(crate) mod tooling;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use assets::replacements::Values;
use platform::clock::{Duration, Instant};
use plugin_host::{About, Fault, Machine, Package};
use plugins::actions::{Argument, Missing, Offer, Place, Replies};
use plugins::bubbles::Bubble;
use plugins::events::{Event, EventKind, Happening, Packed, SettingsChanged, Started, UserMoved};
use plugins::limits::SHORTEST_PERIOD;
use plugins::message::{Input, Output};
use plugins::overlay::Mark;
use plugins::packets::PacketName;
use plugins::permission::Permission;
use plugins::rhythm::Rhythm;
use plugins::ui::{Touch, Widget};
use ui::skin::Rect;

use self::effort::Effort;
use self::heeded::heeded;
use self::tooling::Tooling;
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
}

const TOLD_PICTURES: u32 = 8;
const TOGETHER: &str = "all its methods together";
const LONGEST_ANSWERS: Duration = Duration::from_millis(250);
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
        mut machine: Machine,
        path: PathBuf,
        package: Package,
        language: &'static str,
        shared: Shared,
        (saved, disk): (Saved, Disk),
    ) -> Result<Self, Fault> {
        let Saved { settings, windows, files } = saved;
        machine.ask(&Input::Start { settings: settings.clone() }, &mut |_| Vec::new())?;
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
        Ok(Self {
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
            load: None,
            keys: Vec::new(),
            since: u64::MAX,
            is_led: false,
            is_put_away: false,
            chat: ChatChanges::default(),
            variables: Values::new(),
        })
    }

    pub fn begin(&mut self, ctx: &mut Ctx) -> Vec<Wish> {
        let is_first = self.saved.is_none();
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
            wishes.extend(self.ask_in(ctx, &Input::Wake { number }, Some(rhythm)).1);
            self.touched(ctx);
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

    fn ask(&mut self, ctx: &mut Ctx, input: &Input) -> (Option<Output>, Vec<Wish>) {
        if !self.is_well() {
            return (None, Vec::new());
        }
        let (diary, now) = (self.kept.diary.clone(), ctx.time());
        diary.begin(&self.cover.about().id, input, &self.machine.description().actions, now);
        let before = self.spent;
        let (output, wishes) = self.consult(ctx, input);
        diary.end(&self.cover.about().id, output.as_ref(), self.spent - before, now);
        (output, wishes)
    }

    fn ask_in(&mut self, ctx: &mut Ctx, input: &Input, rhythm: Option<Rhythm>) -> (Option<Output>, Vec<Wish>) {
        self.kept.rhythm = rhythm;
        let answer = self.ask(ctx, input);
        self.kept.rhythm = None;
        answer
    }

    fn consult<E: Happening>(&mut self, ctx: &mut Ctx, input: &Input<E>) -> (Option<Output>, Vec<Wish>) {
        let mut wishes = self.finish_tool(ctx);
        if !self.is_well() {
            return (None, wishes);
        }
        let start = Instant::now();
        let mut desk = Desk::new(ctx, self.cover.package(), self.cover.phrases(), &mut self.kept);
        let mut answering = Duration::ZERO;
        let answer = self.machine.ask_while(input, &mut |call| {
            let start = Instant::now();
            let reply = desk.answer(call);
            answering += start.elapsed();
            (answering <= LONGEST_ANSWERS).then_some(reply)
        });
        wishes.extend(desk.wishes);
        self.count(start.elapsed());
        match answer {
            Ok(output) => (Some(output), wishes),
            Err(fault) => {
                self.fault = Some(fault);
                (None, wishes)
            }
        }
    }

    pub fn count(&mut self, took: Duration) {
        self.spent += took;
        self.effort.add(took);
        if self.effort.is_too_much() {
            self.tire();
        }
    }

    pub fn leaves(&mut self) -> bool {
        !self.is_well() && !std::mem::replace(&mut self.is_put_away, true)
    }

    pub fn tire(&mut self) {
        self.fault.get_or_insert_with(|| Fault::TooSlow(TOGETHER.to_owned()));
    }

    pub fn effort(&self) -> Duration {
        self.effort.lately()
    }

    pub fn reach(&self) -> &Reach {
        &self.kept.reach
    }

    fn touched(&mut self, ctx: &Ctx) {
        self.unsaved_since.get_or_insert(ctx.time());
    }

    pub fn hear(&mut self, ctx: &mut Ctx, event: &Event) -> (Option<Event>, Vec<Wish>) {
        self.hear_by(ctx, event, Cause::Clock)
    }

    pub fn hear_by(&mut self, ctx: &mut Ctx, event: &Event, cause: Cause) -> (Option<Event>, Vec<Wish>) {
        self.follow(cause);
        let (output, wishes) = self.ask(ctx, &Input::Hear(event.clone()));
        self.touched(ctx);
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
                wishes.extend(self.consult(ctx, &Input::Hear(steps)).1);
            }
        }
        self.touched(ctx);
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
        let (output, wishes) = self.ask_in(ctx, &input, (cause == Cause::Clock).then_some(Rhythm::Repeated));
        self.touched(ctx);
        let Some(known) = self.machine.description().actions.get(action) else { return (None, wishes) };
        let question = match output {
            Some(Output::Unanswered) => Some((known.ask.to_string(), Purpose::Write { action, given })),
            Some(Output::Unconfirmed) => Some((known.confirm.to_string(), Purpose::Agree { action, given, text: replies.text })),
            Some(Output::Missing(missing)) => {
                self.explain(ctx, action, &missing, &given);
                None
            }
            _ => None,
        };
        (question, wishes)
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

    pub fn view(&mut self, ctx: &mut Ctx, action: usize, given: Argument, touch: Option<Touch>) -> (Option<Vec<Widget>>, Vec<Wish>) {
        let clicked = Clicked::by(touch.as_ref());
        self.view_after(ctx, action, given, (touch, clicked))
    }

    pub fn view_after(
        &mut self,
        ctx: &mut Ctx,
        action: usize,
        given: Argument,
        (touch, clicked): (Option<Touch>, Clicked),
    ) -> (Option<Vec<Widget>>, Vec<Wish>) {
        if touch.is_some() {
            self.touched(ctx);
        }
        self.follow(if touch.as_ref().is_some_and(Touch::is_on_purpose) { Cause::Player } else { Cause::Clock });
        (self.kept.is_clicked, self.kept.has_drawn_the_floor) = (clicked == Clicked::Inside, false);
        let (output, wishes) = self.ask(ctx, &Input::View { action: action as u32, given, touch });
        self.kept.is_clicked = false;
        let Some(Output::View(mut widgets)) = output else { return (None, wishes) };
        let start = Instant::now();
        tidy(&mut widgets);
        if self.machine.additions() < TOLD_PICTURES {
            touch_pictures(&mut widgets);
        }
        self.cover.phrases().translate(&mut widgets);
        self.count(start.elapsed());
        (Some(widgets), wishes)
    }

    pub fn act_for_tool(&mut self, ctx: &mut Ctx, action: usize, given: Argument) -> (Option<Output>, Vec<Wish>) {
        if !self.is_well() {
            return (None, Vec::new());
        }
        self.follow(Cause::Clock);
        (self.kept.is_clicked, self.kept.has_left_out) = (false, false);
        let input = Input::Act { action: action as u32, given, replies: Replies::default() };
        let (output, wishes) = self.ask_in(ctx, &input, Some(Rhythm::Once));
        self.touched(ctx);
        (output, wishes)
    }

    pub fn view_for_tool(
        &mut self,
        ctx: &mut Ctx,
        action: usize,
        given: Argument,
        touch: Option<Touch>,
    ) -> (Option<Vec<Widget>>, Vec<Wish>) {
        if !self.is_well() {
            return (None, Vec::new());
        }
        if touch.is_some() {
            self.touched(ctx);
        }
        self.follow(Cause::Clock);
        (self.kept.is_clicked, self.kept.has_drawn_the_floor) = (false, false);
        let (output, wishes) = self.ask_in(ctx, &Input::View { action: action as u32, given, touch }, Some(Rhythm::Once));
        let Some(Output::View(mut widgets)) = output else { return (None, wishes) };
        let start = Instant::now();
        tidy(&mut widgets);
        if self.machine.additions() < TOLD_PICTURES {
            touch_pictures(&mut widgets);
        }
        self.cover.phrases().translate(&mut widgets);
        self.count(start.elapsed());
        (Some(widgets), wishes)
    }

    pub fn pending_work(&self) -> usize {
        self.kept.errands.pending_count()
    }

    pub fn offer(&mut self, ctx: &mut Ctx, action: usize, place: usize, given: Argument) -> Offer {
        if !self.action(action).is_some_and(|action| action.asked.contains(&(place as u32))) {
            return Offer::default();
        }
        let given_place = self.action(action).and_then(|action| action.places.get(place)).cloned();
        match self.ask(ctx, &Input::Offer { action: action as u32, place: place as u32, given }).0 {
            Some(Output::Offer(offer)) => offer,
            Some(Output::Missing(_)) if matches!(given_place, Some(Place::Command(_))) => Offer::default(),
            _ => Offer { is_shown: false, ..Offer::default() },
        }
    }

    pub fn overlay(&mut self, ctx: &mut Ctx, action: usize) -> Vec<Mark> {
        let Some(Output::Overlay(mut marks)) = self.ask(ctx, &Input::Overlay { action: action as u32 }).0 else { return Vec::new() };
        self.cover.phrases().translate_marks(&mut marks);
        marks
    }
}
