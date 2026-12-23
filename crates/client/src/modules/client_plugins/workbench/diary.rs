use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use plugins::actions::{Action, Argument};
use plugins::api::Call;
use plugins::events::Event;
use plugins::message::{Input, Output};
use plugins::ui::Change;

use crate::modules::client_demo::rehearsal::TERMINAL;

const MOST_ENTRIES: usize = 600;
const LONGEST: usize = 260;
const SECOND: f64 = 1.0;
const CANCELLED: &str = "cancelled";

/// What an entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Log,
    Event,
    Action,
    Call,
    Trouble,
}

impl Topic {
    pub const ALL: [Self; 5] = [Self::Log, Self::Event, Self::Action, Self::Call, Self::Trouble];

    pub fn name(self) -> &'static str {
        match self {
            Self::Log => "Log",
            Self::Event => "Events",
            Self::Action => "Actions",
            Self::Call => "Calls",
            Self::Trouble => "Errors",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub number: u64,
    pub at: f64,
    pub plugin: String,
    pub topic: Topic,
    pub text: String,
    pub answer: String,
    pub took: Duration,
    /// How many times it has happened one after another.
    pub times: u32,
}

/// How long a plugin takes, by seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Effort {
    since: f64,
    now: Duration,
    pub last_second: Duration,
    pub longest: Duration,
}

impl Effort {
    fn add(&mut self, now: f64, took: Duration) {
        if now - self.since >= SECOND {
            (self.since, self.last_second, self.now) = (now, self.now, Duration::ZERO);
        }
        self.now += took;
        self.longest = self.longest.max(took);
    }
}

#[derive(Debug, Default)]
struct Journal {
    is_kept: bool,
    is_read: bool,
    is_quiet: bool,
    entries: VecDeque<Entry>,
    last: u64,
    hearing: Option<(u64, Option<Event>)>,
    efforts: BTreeMap<String, Effort>,
}

fn short(text: &str) -> String {
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// The fields of something as Rust writes it: `Walk(Walk { tile: (4, 5), cancelled: false })` is `tile: (4, 5)`.
fn fields(written: &str) -> &str {
    let inside = written.split_once('{').and_then(|(_, rest)| rest.rsplit_once('}')).map_or("", |(inside, _)| inside);
    inside.trim().trim_end_matches("cancelled: false").trim_end_matches("cancelled: true").trim_end().trim_end_matches(',')
}

/// Each field on its own. The commas inside of a value do not end it.
fn each(fields: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0u32;
    let parts = fields.split(move |letter| {
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        letter == ',' && depth == 0
    });
    parts.map(str::trim)
}

/// Leaves out the fields that say nothing, such as `is_away: false` or `group: None`.
fn telling(fields: &str) -> String {
    let is_empty = |field: &&str| [": false", ": None", ": 0", ": \"\"", ": []"].iter().any(|nothing| field.ends_with(nothing));
    each(fields).filter(|field| !is_empty(field)).collect::<Vec<_>>().join(", ")
}

fn differences(before: &Event, after: &Event) -> String {
    let (before, after) = (format!("{before:?}"), format!("{after:?}"));
    let known: Vec<&str> = each(fields(&before)).collect();
    let changed: Vec<&str> = each(fields(&after)).filter(|field| !known.contains(field)).collect();
    format!("changed {}", changed.join(", "))
}

fn given_of(given: &Argument) -> String {
    match given {
        Argument::Nothing => String::new(),
        Argument::Words(words) => format!(" {words}"),
        Argument::User(user) => format!(" on {}", user.name),
        Argument::Bot(bot) => format!(" on {}", bot.name),
        Argument::Pet(pet) => format!(" on {}", pet.name),
        Argument::Furni(furni) => format!(" on {}", furni.class.name),
        Argument::Friend(friend) => format!(" on {}", friend.name),
    }
}

fn touched(change: &Change) -> String {
    match change {
        Change::Clicked => "clicked".to_owned(),
        Change::Text(text) => format!("written \"{text}\""),
        Change::Number(number) => format!("moved to {number}"),
        Change::Picked(index) => format!("picked the number {}", index + 1),
        Change::Color(color) => format!("painted #{:06X}", color.number()),
    }
}

fn story(input: &Input, actions: &[Action]) -> Option<(Topic, String)> {
    let name = |action: u32| actions.get(action as usize).map_or("", |action| action.name.as_ref());
    match input {
        Input::Hear(event) => Some((Topic::Event, format!("{}  {}", event.kind().name(), telling(fields(&format!("{event:?}")))))),
        Input::Act { action, given, .. } => Some((Topic::Action, format!("{}{}", name(*action), given_of(given)))),
        Input::Wake { .. } => Some((Topic::Action, "a timer".to_owned())),
        Input::View { action, touch: Some(touch), .. } => Some((Topic::Action, format!("{}: {}", name(*action), touched(&touch.change)))),
        _ => None,
    }
}

impl Journal {
    fn add(&mut self, plugin: &str, topic: Topic, text: &str, now: f64) -> u64 {
        let text = short(text);
        let is_again = |last: &&mut Entry| (last.plugin.as_str(), last.topic, last.text.as_str()) == (plugin, topic, text.as_str());
        if let Some(last) = self.entries.back_mut().filter(is_again) {
            (last.at, last.times) = (now, last.times + 1);
            last.answer.clear();
            return last.number;
        }
        if self.entries.len() >= MOST_ENTRIES {
            self.entries.pop_front();
        }
        self.last += 1;
        self.entries.push_back(Entry {
            number: self.last,
            at: now,
            plugin: plugin.to_owned(),
            topic,
            text,
            answer: String::new(),
            took: Duration::ZERO,
            times: 1,
        });
        self.last
    }

    fn close(&mut self, number: u64, answer: &str, took: Duration) {
        if let Some(entry) = self.entries.iter_mut().rev().find(|entry| entry.number == number) {
            (entry.answer, entry.took) = (short(answer), took);
        }
    }
}

/// What the plugins do, for whoever writes them. Everybody who has something to tell keeps a copy of it, and while nobody reads it
/// only the lines of `log!` and the errors are written down.
#[derive(Debug, Clone, Default)]
pub struct Diary(Rc<RefCell<Journal>>);

impl Diary {
    /// From now on there is an author who may want to read it.
    pub fn keep(&self) {
        self.0.borrow_mut().is_kept = true;
    }

    /// Nobody is going to read it: what it had goes away.
    pub fn put_away(&self) {
        *self.0.borrow_mut() = Journal::default();
    }

    pub fn is_kept(&self) -> bool {
        self.0.borrow().is_kept
    }

    /// Somebody reads it now: everything is written down.
    pub fn open(&self) {
        self.0.borrow_mut().is_read = true;
    }

    pub fn is_open(&self) -> bool {
        self.0.borrow().is_read
    }

    pub fn close(&self) {
        self.0.borrow_mut().is_read = false;
    }

    pub fn clear(&self) {
        self.0.borrow_mut().entries.clear();
    }

    pub fn log(&self, plugin: &str, text: &str, now: f64) {
        let mut journal = self.0.borrow_mut();
        if !journal.is_kept {
            return log::debug!(target: TERMINAL, "{plugin}: {text}");
        }
        log::info!(target: TERMINAL, "{plugin}: {text}");
        journal.add(plugin, Topic::Log, text, now);
    }

    pub fn trouble(&self, plugin: &str, text: &str, now: f64) {
        log::warn!(target: TERMINAL, "{plugin}: {text}");
        let mut journal = self.0.borrow_mut();
        if journal.is_kept {
            journal.add(plugin, Topic::Trouble, text, now);
        }
    }

    /// A plugin is about to run.
    pub fn begin(&self, plugin: &str, input: &Input, actions: &[Action], now: f64) {
        let mut journal = self.0.borrow_mut();
        if !journal.is_read {
            return;
        }
        let told = story(input, actions);
        journal.is_quiet = told.is_none();
        journal.hearing = told.map(|(topic, text)| {
            let event = if let Input::Hear(event) = input { Some(event.clone()) } else { None };
            (journal.add(plugin, topic, &text, now), event)
        });
    }

    /// The plugin has just run.
    pub fn end(&self, plugin: &str, output: Option<&Output>, took: Duration, now: f64) {
        let mut journal = self.0.borrow_mut();
        if !journal.is_read {
            return;
        }
        journal.efforts.entry(plugin.to_owned()).or_default().add(now, took);
        let Some((number, before)) = journal.hearing.take() else { return };
        let answer = match (output, before) {
            (Some(Output::Heard(after)), _) if after.is_cancelled() => CANCELLED.to_owned(),
            (Some(Output::Heard(after)), Some(before)) if *after != before => differences(&before, after),
            (Some(Output::Missing(_)), _) => "it did not run".to_owned(),
            (Some(Output::Unanswered | Output::Unconfirmed), _) => "the player is asked first".to_owned(),
            _ => String::new(),
        };
        journal.close(number, &answer, took);
    }

    pub fn watches(&self, call: &Call) -> bool {
        let journal = self.0.borrow();
        journal.is_read && !(journal.is_quiet && call.is_read()) && !matches!(call, Call::Console(_))
    }

    pub fn called(&self, plugin: &str, call: &Call, answer: &str, (now, took): (f64, Duration)) {
        let mut journal = self.0.borrow_mut();
        let number = journal.add(plugin, Topic::Call, &call.written(), now);
        journal.close(number, if answer == "()" { "" } else { answer }, took);
    }

    pub fn effort(&self, plugin: &str) -> Effort {
        self.0.borrow().efforts.get(plugin).copied().unwrap_or_default()
    }

    /// The last ones that pass, the newest first.
    pub fn latest(&self, most: usize, passes: impl Fn(&Entry) -> bool) -> Vec<Entry> {
        self.0.borrow().entries.iter().rev().filter(|entry| passes(entry)).take(most).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use plugins::api::Sounds;
    use plugins::events::Walk;
    use plugins::guest::native;
    use plugins::ui::Change;

    use super::*;

    fn heard(diary: &Diary, after: Walk) -> Entry {
        diary.begin("statue", &Input::Hear(Walk::new((4, 5)).into()), &[], 1.0);
        diary.end("statue", Some(&Output::Heard(after.into())), Duration::from_micros(300), 1.0);
        diary.latest(1, |_| true).remove(0)
    }

    #[test]
    fn it_says_what_a_plugin_did_with_an_event() {
        let diary = Diary::default();
        diary.keep();
        diary.open();
        let mut stopped = Walk::new((4, 5));
        stopped.cancel();
        assert_eq!(heard(&diary, stopped).answer, CANCELLED);
        let entry = heard(&diary, Walk::new((4, 9)));
        assert_eq!((entry.text.as_str(), entry.answer.as_str()), ("walk  tile: (4, 5)", "changed tile: (4, 9)"));
        assert_eq!(heard(&diary, Walk::new((4, 5))).answer, "");
    }

    #[test]
    fn nothing_but_lines_and_errors_is_written_while_it_is_closed() {
        let diary = Diary::default();
        diary.keep();
        diary.begin("statue", &Input::Hear(Walk::new((4, 5)).into()), &[], 1.0);
        diary.log("statue", "hello", 1.0);
        diary.trouble("statue", "it stopped", 2.0);
        let topics: Vec<Topic> = diary.latest(9, |_| true).iter().map(|entry| entry.topic).collect();
        assert_eq!(topics, [Topic::Trouble, Topic::Log]);
    }

    #[test]
    fn for_a_player_nothing_is_written() {
        let diary = Diary::default();
        diary.keep();
        diary.open();
        diary.put_away();
        diary.log("statue", "hello", 1.0);
        diary.trouble("statue", "it stopped", 2.0);
        diary.begin("statue", &Input::Hear(Walk::new((4, 5)).into()), &[], 1.0);
        assert!(!diary.is_kept() && diary.latest(9, |_| true).is_empty());
    }

    #[test]
    fn what_a_view_asks_to_be_drawn_is_not_told() {
        let (diary, calls) = (Diary::default(), Rc::<RefCell<Vec<Call>>>::default());
        diary.open();
        let kept = Rc::clone(&calls);
        let answer = move |call: Call| {
            let is_song = call.written() == "Sounds.song()";
            kept.borrow_mut().push(call);
            if is_song { vec![0] } else { Vec::new() }
        };
        native::with_client(answer, || Sounds.song());
        let view = |touch| Input::View { action: 0, given: Argument::Nothing, touch };
        diary.begin("statue", &view(None), &[], 1.0);
        assert!(!diary.watches(&calls.borrow()[0]));
        diary.begin("statue", &view(Some(plugins::ui::Touch { id: 0, change: Change::Clicked })), &[], 1.0);
        assert!(diary.watches(&calls.borrow()[0]));
    }

    #[test]
    fn the_fields_that_say_nothing_are_left_out() {
        assert_eq!(telling("name: \"Pip\", is_away: false, group: None, id: 10, dance: Stop"), "name: \"Pip\", id: 10, dance: Stop");
    }

    #[test]
    fn what_happens_again_is_only_counted() {
        let diary = Diary::default();
        diary.keep();
        for at in 0..3 {
            diary.log("statue", "tick", f64::from(at));
        }
        diary.log("statue", "tock", 3.0);
        let told: Vec<(String, u32)> = diary.latest(9, |_| true).into_iter().map(|entry| (entry.text, entry.times)).collect();
        assert_eq!(told, [("tock".to_owned(), 1), ("tick".to_owned(), 3)]);
    }

    #[test]
    fn the_oldest_entries_are_forgotten() {
        let diary = Diary::default();
        diary.keep();
        for number in 0..MOST_ENTRIES + 5 {
            diary.log("statue", &format!("{number:03}{}", "é".repeat(LONGEST)), 0.0);
        }
        let all = diary.latest(usize::MAX, |_| true);
        assert_eq!((all.len(), all[0].text.chars().count()), (MOST_ENTRIES, LONGEST + 1));
    }
}
