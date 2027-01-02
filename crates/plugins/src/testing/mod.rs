//! A pretend client to test a plugin without opening the real one: `cargo test`.
//!
//! ```
//! use plugins::prelude::*;
//! use plugins::testing::Client;
//!
//! #[plugin]
//! struct Statue {
//!     still: bool,
//! }
//!
//! #[events]
//! impl Events for Statue {
//!     fn walk(&mut self, step: &mut Walk) {
//!         if self.still {
//!             step.cancel();
//!             Chat.notice("Not now");
//!         }
//!     }
//! }
//!
//! let mut client = Client::with(Statue { still: true });
//! assert!(client.walk((4, 5)).is_cancelled());
//! assert!(client.did(|| Chat.notice("Not now")));
//! ```

mod ai;
mod boxes;
mod building;
mod calendar;
mod language;
mod marks;
mod pages;
mod patience;
mod people;
mod places;
mod shown;
mod steps;
mod verdict;
mod window;
mod world;

use std::cell::{RefCell, RefMut};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::panic::Location;
use std::rc::Rc;
use std::time::Duration;

use serde::Serialize;

use self::patience::Watch;
pub use self::people::Thing;
pub use self::window::Window;
use self::world::{Asked, Echo, World};
use crate::actions::{Action, Argument, Place, Replies};
use crate::api::Call;
use crate::bubbles::{Bubble, Voice};
use crate::events::{
    Answered, Cancel, EnterRoom, Event, FloorChange, PacketIn, PacketOut, PrivateMessage, RoomEntered, SettingsChanged, Speech, Started, Turn, UseFurni,
    Walk, Wear,
};
use crate::guest::native;
use crate::limits::{MOST_QUESTIONS, REDRAW, SHORTEST_PERIOD};
use crate::message::{Input, Output};
use crate::packets::PacketName;
use crate::phrases::MAIN_LANGUAGE;
use crate::program::{Program, Runtime};
use crate::rhythm::Rhythm;
use crate::ui::Touch;
use crate::wire;

const FIRST_THING: i32 = 1_000;
const MOST_ECHOES: u32 = 50;
const MOST_DRAWINGS: u32 = 240;

enum Purpose {
    Tell(String),
    Write { action: usize, given: Argument },
    Agree { action: usize, given: Argument, text: Option<String> },
    Touch { action: usize, given: Argument, touch: Touch },
}

struct Pending {
    question: String,
    first: String,
    purpose: Purpose,
}

/// A pretend client with a plugin in it.
///
/// You are in a room, alone and with nothing. Describe the rest with `is_here`, `has_furni`, `has_friend`, `has`…, make things
/// happen with `walk`, `says`, `enters`, `command`, `press`…, and ask what the plugin did with `did`.
pub struct Client<P: Program> {
    runtime: Runtime<P>,
    actions: Vec<Action>,
    world: Rc<RefCell<World>>,
    open: BTreeMap<usize, Argument>,
    timers: BTreeMap<usize, Duration>,
    /// The panels the client has opened by itself, about what is selected.
    panels: BTreeSet<usize>,
    pending: Vec<Pending>,
    next_id: i32,
    echoes: u32,
}

impl<P: Program> Client<P> {
    /// A plugin in the shop of plugins of the pretend client: `client.shop_has(PluginOffer { … })`.
    pub fn shop_has(&mut self, offer: crate::api::PluginOffer) {
        self.world().shop_plugins.push(offer);
    }

    /// The shop of plugins is still loading: `client.shop_not_ready()`.
    pub fn shop_not_ready(&mut self) {
        self.world().shop_ready = false;
    }

    /// Opens the pretend client with a plugin that has these settings.
    #[track_caller]
    pub fn with(plugin: P) -> Self {
        let world = Rc::<RefCell<World>>::default();
        let mut client = Self {
            actions: plugin.actions(),
            runtime: Runtime::of(plugin),
            world,
            open: BTreeMap::new(),
            timers: BTreeMap::new(),
            panels: BTreeSet::new(),
            pending: Vec::new(),
            next_id: FIRST_THING,
            echoes: 0,
        };
        client.connect();
        client.speaks_in(MAIN_LANGUAGE);
        client.starts(Started { is_first: true });
        client
    }

    /// What the client does when a plugin starts, in the same order.
    #[track_caller]
    fn starts(&mut self, started: Started) {
        self.happens(started);
        self.happens(SettingsChanged {});
        let (now, room) = {
            let world = self.world();
            (world.now, world.room.clone())
        };
        self.happens(RoomEntered { room, was_here: true });
        let repeats = |action: &Action| action.places.iter().any(|place| matches!(place, Place::Every(_)));
        self.timers = self.actions.iter().enumerate().filter(|(_, action)| repeats(action)).map(|(index, _)| (index, now)).collect();
        self.run_due(now);
        self.redraw();
    }

    /// The plugin as it is now: `client.plugin().stand_still`.
    pub fn plugin(&self) -> &P {
        self.runtime.plugin()
    }

    fn connect(&self) {
        let world = Rc::clone(&self.world);
        native::answer_with(move |call| world.borrow_mut().answer(call));
    }

    fn world(&self) -> RefMut<'_, World> {
        self.world.borrow_mut()
    }

    #[track_caller]
    fn ask(&mut self, input: Input) -> Output {
        self.connect();
        let method = input.method(&self.actions);
        self.world().runs(&method);
        let output = {
            let _watch = Watch::over(method);
            self.runtime.answer(input)
        };
        self.follow_orders();
        output
    }

    /// Draws again what is on the screen, as the client does all the time.
    #[track_caller]
    fn redraw(&mut self) {
        self.settle_panels();
        for (action, given) in self.open.clone() {
            self.view(action, given, None);
        }
    }

    /// Opens a window and draws it, unless it is already open.
    #[track_caller]
    fn show(&mut self, action: usize, given: Argument) {
        if let Entry::Vacant(place) = self.open.entry(action) {
            place.insert(given.clone());
            self.view(action, given, None);
        }
    }

    /// Opens and closes what the plugin asked for while it ran.
    #[track_caller]
    fn follow_orders(&mut self) {
        let (shown, asked, echoes) = {
            let mut world = self.world();
            (std::mem::take(&mut world.shown), std::mem::take(&mut world.asked), std::mem::take(&mut world.echoes))
        };
        for (window, is_shown) in shown {
            let Some(action) = self.actions.iter().position(|action| action.is_called(&window)) else { continue };
            if is_shown {
                self.show(action, Argument::Nothing);
            } else {
                self.open.remove(&action);
            }
        }
        for asked in asked {
            let (question, first) = match asked {
                Asked::Confirm(question) => (question, String::new()),
                Asked::Write { question, first } => (question, first),
            };
            if self.pending.len() < MOST_QUESTIONS {
                self.pending.push(Pending { purpose: Purpose::Tell(question.clone()), question, first });
            } else {
                let refused = format!("the question \"{question}\": {MOST_QUESTIONS} already wait for the player");
                self.world().refused.push(refused);
            }
        }
        for (call, echo) in echoes {
            self.deliver(&call, echo);
        }
    }

    /// What the plugin does goes through its own events, as what the user does.
    #[track_caller]
    fn deliver(&mut self, call: &Call, echo: Echo) {
        self.echoes += 1;
        if self.echoes > MOST_ECHOES {
            panic!(
                "the plugin answers itself without end, with `{}`: leave out what is yours, such as with `line.is_mine` or `message.from`",
                call.written()
            );
        }
        let is_cancelled = match echo {
            Echo::Say(speech) => self.speak(speech).is_cancelled(),
            Echo::Write { chat, text } => {
                let me = self.me();
                self.hears(Event::SendPrivateMessage(PrivateMessage::new(chat, me.id, me.name, text))).is_cancelled()
            }
            Echo::Walk(tile) => self.happens(Walk::new(tile)).is_cancelled(),
            Echo::Turn(tile) => self.happens(Turn::new(tile)).is_cancelled(),
            Echo::Wear(look) => {
                let wear = self.happens(Wear::new(look));
                let is_cancelled = wear.is_cancelled();
                if !is_cancelled {
                    self.world().me().look = wear.look;
                }
                is_cancelled
            }
            Echo::Use(id) => {
                let furni = self.world().room_furni.iter().find(|furni| furni.id == id).cloned();
                furni.is_some_and(|furni| self.happens(UseFurni::new(furni)).is_cancelled())
            }
            Echo::Go(id) => self.happens(EnterRoom::new(id)).is_cancelled(),
            Echo::Run(line) => self.run_line(&line),
            Echo::Open(page) => !self.open_page(page),
            Echo::Close(page) => {
                self.close_page(page);
                false
            }
            Echo::Box(furni) => {
                let answer = self.world().box_answer(furni);
                self.happens(answer);
                false
            }
            Echo::Draw(plan) => {
                self.change_floor(plan, FloorChange::ByPlugin);
                false
            }
        };
        if is_cancelled {
            self.world().take_back(call, "the plugin cancels it itself, in its events");
        }
        self.echoes -= 1;
    }

    /// Writes a line as the user would, and says whether the plugin itself cancels it.
    #[track_caller]
    fn run_line(&mut self, line: &str) -> bool {
        let Some(command) = line.strip_prefix(':') else {
            return self.speak(Speech::new(line.to_owned(), Voice::Say, String::new(), Bubble::Normal)).is_cancelled();
        };
        if self.has_command(command) {
            self.command(command);
        }
        false
    }

    /// Tells the plugin that something happens, and gives it back as the plugin leaves it.
    ///
    /// `walk`, `says`, `enters` and others are shorter for what is usual.
    #[track_caller]
    pub fn happens<E>(&mut self, what: E) -> E
    where
        E: Into<Event> + TryFrom<Event> + Clone,
    {
        self.hears(what.clone().into()).try_into().unwrap_or(what)
    }

    #[track_caller]
    fn hears(&mut self, event: Event) -> Event {
        let plugin = self.runtime.plugin();
        let is_named = match &event {
            Event::PacketIn(PacketIn { name, .. }) => plugin.packets().contains(&PacketName::In(*name)),
            Event::PacketOut(PacketOut { name, .. }) => plugin.packets().contains(&PacketName::Out(*name)),
            _ => true,
        };
        if !is_named || !plugin.heard().contains(&event.kind()) {
            return event;
        }
        let output = self.ask(Input::Hear(event.clone()));
        self.redraw();
        if let Output::Heard(event) = output { event } else { event }
    }

    /// Lets time pass: what waits with `#[every]`, `Clock.after` or a `Timer` runs when its moment comes, and what is on the screen
    /// is drawn again and again, as in the real client.
    ///
    /// What is under `#[every]` has already run once when the plugin started, as in the real client.
    #[track_caller]
    pub fn wait(&mut self, time: Duration) {
        let end = self.world().now + time;
        let often = REDRAW.max(time / MOST_DRAWINGS);
        let mut drawing = self.world().now + often;
        loop {
            let moment = self.next_moment().unwrap_or(Duration::MAX).min(drawing);
            if moment > end {
                break;
            }
            self.world().now = moment;
            self.run_due(moment);
            if moment >= drawing {
                self.redraw();
                drawing = moment + often;
            }
        }
        self.world().now = end;
        self.redraw();
        self.drawn();
    }

    fn next_moment(&self) -> Option<Duration> {
        let wakes = self.world().wakes.iter().map(|wake| wake.at).min();
        wakes.into_iter().chain(self.timers.values().copied()).min()
    }

    #[track_caller]
    fn run_due(&mut self, now: Duration) {
        let mut ready = Vec::new();
        self.world().wakes.retain_mut(|wake| {
            if wake.at > now {
                return true;
            }
            ready.push((wake.number, wake.rhythm));
            wake.again.is_some_and(|period| {
                wake.at = now + period;
                true
            })
        });
        for (number, rhythm) in ready {
            self.world().rhythm = Some(rhythm);
            self.ask(Input::Wake { number });
            self.world().rhythm = None;
            self.redraw();
        }
        let due: Vec<usize> = self.timers.iter().filter(|(_, at)| **at <= now).map(|(action, _)| *action).collect();
        for action in due {
            let period = self.actions[action].places.iter().find_map(|place| match place {
                Place::Every(period) => Some((*period).max(SHORTEST_PERIOD)),
                _ => None,
            });
            self.timers.insert(action, now + period.unwrap_or(SHORTEST_PERIOD));
            self.world().rhythm = Some(Rhythm::Repeated);
            self.run(action, Argument::Nothing, Replies::default());
            self.world().rhythm = None;
        }
    }

    /// Closes the client and opens it again: only what is saved remains.
    #[track_caller]
    pub fn restart(&mut self) {
        let Output::Saved(settings) = self.ask(Input::Save) else { return };
        self.runtime = Runtime::of(P::default());
        self.open.clear();
        self.panels.clear();
        self.pending.clear();
        {
            let mut world = self.world();
            world.wakes.clear();
            world.open_pages.clear();
            world.selected = None;
        }
        self.ask(Input::Start { settings: Some(settings) });
        self.starts(Started { is_first: false });
    }

    /// Says what a question of the plugin to the client answers from now on: `client.when(|| Purse.credits(), 50)`.
    ///
    /// Most have an answer already: the users, the friends, the inventory, the clock…
    #[track_caller]
    pub fn when<R: Serialize>(&mut self, question: impl FnOnce() -> R, answer: R) {
        self.connect();
        self.world().listen(Some(wire::encode(&answer)));
        question();
        let calls = self.world().heard();
        let [question] = calls.as_slice() else {
            panic!("ask the client one thing in `when`, such as `|| Purse.credits()`: it asked {}", calls.len());
        };
        self.world().tell(question.clone(), wire::encode(&answer));
    }

    /// Whether the plugin did this, written as the plugin writes it: `client.did(|| Me.walk((4, 7)))`.
    ///
    /// When the test fails there, it shows what the plugin did.
    #[track_caller]
    #[must_use = "put it inside `assert!(…)`"]
    pub fn did<R>(&self, order: impl FnOnce() -> R) -> bool {
        self.connect();
        self.world().listen(None);
        order();
        let wanted = self.world().heard();
        let world = self.world();
        let wanted: Vec<_> = wanted.into_iter().map(|call| world.translated(call)).collect();
        let is_done = !wanted.is_empty() && wanted.iter().all(|call| world.done.contains(call));
        let wanted: Vec<String> = wanted.iter().map(|call| call.written()).collect();
        drop(world);
        let did = if is_done { "did" } else { "did not do" };
        verdict::keep(Location::caller(), format!("the plugin {did} {}\n{}", wanted.join(", "), self.story()));
        is_done
    }

    fn story(&self) -> String {
        let done = self.done();
        let did = if done.is_empty() { "it has not done anything".to_owned() } else { format!("it did:\n  {}", done.join("\n  ")) };
        let refused = self.world().refused.join("\n  ");
        if refused.is_empty() { did } else { format!("{did}\nand this was not done:\n  {refused}") }
    }

    /// Everything the plugin did until now, in order.
    pub fn done(&self) -> Vec<String> {
        self.world().done.iter().map(|call| call.written()).collect()
    }

    /// What the plugin wrote with `log!`.
    pub fn logged(&self) -> Vec<String> {
        self.world().logged.clone()
    }

    /// Forgets what the plugin did until now, to look only at what comes next.
    #[track_caller]
    pub fn forget(&mut self) {
        let mut world = self.world();
        world.done.clear();
        world.refused.clear();
        world.logged.clear();
    }

    /// The question that waits for the user, if there is one.
    pub fn question(&self) -> Option<String> {
        self.pending.last().map(|pending| self.world().phrases.say(&pending.question))
    }

    #[track_caller]
    fn take_question(&mut self) -> Pending {
        let Some(pending) = self.pending.pop() else { panic!("nobody has asked anything\n{}", self.story()) };
        pending
    }

    /// The user says yes to the question that is open, with what was already written in it.
    #[track_caller]
    pub fn say_yes(&mut self) {
        let pending = self.take_question();
        let text = pending.first.clone();
        self.accept(pending, text);
    }

    /// The user writes this in the question that is open, and accepts.
    #[track_caller]
    pub fn reply(&mut self, text: &str) {
        let pending = self.take_question();
        self.accept(pending, text.to_owned());
    }

    /// The user says no to the question that is open.
    #[track_caller]
    pub fn say_no(&mut self) {
        if let Purpose::Tell(question) = self.take_question().purpose {
            self.happens(Answered { question, is_yes: false, text: String::new() });
        }
    }

    #[track_caller]
    fn accept(&mut self, pending: Pending, text: String) {
        match pending.purpose {
            Purpose::Tell(question) => _ = self.happens(Answered { question, is_yes: true, text }),
            Purpose::Write { action, given } => self.run(action, given, Replies { text: Some(text), is_sure: false }),
            Purpose::Agree { action, given, text } => self.run(action, given, Replies { text, is_sure: true }),
            Purpose::Touch { action, given, touch } => _ = self.view(action, given, Some(touch)),
        }
    }
}

impl<P: Program + Debug> Debug for Client<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Client").field("plugin", self.plugin()).field("done", &self.done()).finish_non_exhaustive()
    }
}
