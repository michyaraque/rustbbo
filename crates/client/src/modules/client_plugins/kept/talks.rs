use std::collections::BTreeMap;

use assistant::{Conversation, Next, Outcome, Question, Spent, Tool, ToolCall, Trouble, Turn};
use crossbeam_channel::{Receiver, Sender, unbounded};
use platform::clock::{Duration, Instant};
use plugins::api::Talk;
use plugins::rhythm::Rhythm;
use serde_json::Value;

use crate::assistant::{Chosen, Progress, Service};

const MOST_TALKS: usize = 64;
const AGAIN: f64 = 0.05;
const NEXT_TURN: f64 = 0.012;

struct Open {
    conversation: Conversation,
    wanted: Option<String>,
    model: String,
    service: Option<Service>,
    since: f64,
    rhythm: Rhythm,
    asked: u64,
    call: Option<ToolCall>,
    running: Option<Running>,
    shows_itself: bool,
}

struct Running {
    tool: String,
    progress: String,
    again: f64,
}

struct Arrived {
    talk: String,
    asked: u64,
    took: Duration,
    turn: Result<Turn, Trouble>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub talk: String,
    pub asked: u64,
    pub call: ToolCall,
    pub rhythm: Rhythm,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    pub model: String,
    pub step: u32,
    pub note: String,
    pub thought: String,
    pub spent: Spent,
    pub took: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    NobodyChosen,
    TooMany,
    Done(Outcome),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub talk: String,
    pub model: String,
    pub ended: Ended,
}

pub struct Talks {
    open: BTreeMap<String, Open>,
    ended: Vec<Finished>,
    may_act: Option<String>,
    asked: u64,
    spent: Spent,
    used: u32,
    left: Option<Rhythm>,
    sender: Sender<Arrived>,
    arrived: Receiver<Arrived>,
}

impl Default for Talks {
    fn default() -> Self {
        let (sender, arrived) = unbounded();
        Self {
            open: BTreeMap::new(),
            ended: Vec::new(),
            may_act: None,
            asked: 0,
            spent: Spent::default(),
            used: 0,
            left: None,
            sender,
            arrived,
        }
    }
}

fn tools(talk: &Talk) -> Vec<Tool> {
    let tool = |spec: &plugins::tools::ToolSpec| Tool {
        name: spec.name.clone(),
        help: spec.help.clone(),
        schema: serde_json::from_str(&spec.schema).unwrap_or(Value::Null),
    };
    talk.tools.iter().map(tool).collect()
}

fn instructions(talk: &Talk) -> String {
    let habits = Some(talk.habits.trim()).filter(|habits| !habits.is_empty() && !talk.tools.is_empty());
    habits.map_or_else(|| talk.instructions.clone(), |habits| format!("{}\n\n{habits}", talk.instructions))
}

fn progress_of(open: &Open) -> Progress {
    let told = |running: &Running| if running.progress.is_empty() { running.tool.clone() } else { running.progress.clone() };
    Progress {
        service: open.service,
        note: open.conversation.note().to_owned(),
        progress: open.running.as_ref().map(told).unwrap_or_default(),
        step: open.conversation.steps() + 1,
        spent: open.conversation.spent(),
    }
}

impl Talks {
    pub fn let_act(&mut self, talk: &str) {
        self.may_act = Some(talk.to_owned());
    }

    fn finish(&mut self, talk: &str, ended: Ended) {
        let model = self.open.get(talk).map(|open| open.model.clone()).unwrap_or_default();
        self.ended.push(Finished { talk: talk.to_owned(), model, ended });
    }

    pub fn say(&mut self, talk: &Talk, chosen: Option<Chosen>, now: f64) {
        let may_act = self.may_act.take().is_some_and(|name| name == talk.name);
        let Some(chosen) = chosen else { return self.finish(&talk.name, Ended::NobodyChosen) };
        if !self.open.contains_key(&talk.name) && self.open.len() >= MOST_TALKS {
            return self.finish(&talk.name, Ended::TooMany);
        }
        let open = self.open.entry(talk.name.clone()).or_insert_with(|| Open {
            conversation: Conversation::new(&instructions(talk), tools(talk)),
            wanted: None,
            model: String::new(),
            service: None,
            since: 0.0,
            rhythm: Rhythm::Asked,
            asked: 0,
            call: None,
            running: None,
            shows_itself: false,
        });
        if open.running.take().is_some() {
            self.left = Some(open.rhythm);
        }
        open.rhythm = if may_act { Rhythm::Automated } else { Rhythm::Asked };
        open.shows_itself = talk.shows_itself;
        open.wanted.clone_from(&talk.model);
        open.call = None;
        open.since = now;
        let question = open.conversation.say(talk.words.clone());
        self.send(&talk.name, question, chosen);
    }

    fn send(&mut self, talk: &str, question: Question, chosen: Chosen) {
        self.asked += 1;
        let (asked, talk) = (self.asked, talk.to_owned());
        if let Some(open) = self.open.get_mut(&talk) {
            open.asked = asked;
            chosen.name().clone_into(&mut open.model);
            open.service = chosen.service();
        }
        let sender = self.sender.clone();
        platform::task::spawn("assistant", async move || {
            let start = Instant::now();
            let turn = chosen.ask(&question).await;
            let _ = sender.send(Arrived { talk, asked, took: start.elapsed(), turn });
        });
    }

    fn follow(&mut self, talk: String, next: Next, chosen: impl FnOnce(Option<&str>) -> Option<Chosen>) {
        match next {
            Next::Use(call) => {
                if let Some(open) = self.open.get_mut(&talk) {
                    open.call = Some(call);
                }
            }
            Next::End(outcome) => self.end(&talk, outcome),
            Next::Ask(question) => match chosen(self.open.get(&talk).and_then(|open| open.wanted.as_deref())) {
                Some(chosen) => self.send(&talk, question, chosen),
                None => {
                    self.open.get_mut(&talk).and_then(|open| open.conversation.stop());
                    self.finish(&talk, Ended::NobodyChosen);
                }
            },
        }
    }

    fn end(&mut self, talk: &str, outcome: Outcome) {
        self.spent += outcome.spent;
        self.finish(talk, Ended::Done(outcome));
    }

    pub fn receive(&mut self) -> Vec<Round> {
        let arrived: Vec<Arrived> = self.arrived.try_iter().collect();
        let mut rounds = Vec::new();
        for Arrived { talk, asked, took, turn } in arrived {
            let Some(open) = self.open.get_mut(&talk).filter(|open| open.asked == asked && open.conversation.is_busy()) else { continue };
            if let Err(trouble) = &turn {
                log::warn!("the AI did not answer: {trouble}");
            }
            if let Ok(Turn { text, thought, spent, .. }) = &turn {
                let (note, thought, step) = (text.clone(), thought.clone(), open.conversation.steps() + 1);
                rounds.push(Round { model: open.model.clone(), step, note, thought, spent: *spent, took });
            }
            let next = open.conversation.answered(turn);
            self.follow(talk, next, |_| None);
        }
        rounds
    }

    pub fn calls(&mut self, now: f64) -> Vec<Wanted> {
        let wanted = |(talk, open): (&String, &mut Open)| {
            if open.running.as_ref().is_some_and(|running| running.again > now) {
                return None;
            }
            Some(Wanted {
                talk: talk.clone(),
                asked: open.asked,
                call: open.call.take()?,
                rhythm: open.rhythm,
                note: open.conversation.note().to_owned(),
            })
        };
        self.open.iter_mut().filter_map(wanted).collect()
    }

    pub fn goes_on(&mut self, wanted: Wanted, progress: String, now: f64) {
        self.wait(wanted, progress, now + AGAIN);
    }

    pub fn works_on(&mut self, wanted: Wanted, now: f64) {
        self.wait(wanted, String::new(), now + NEXT_TURN);
    }

    fn wait(&mut self, wanted: Wanted, progress: String, again: f64) {
        let is_awaited = |open: &&mut Open| open.asked == wanted.asked && open.conversation.is_busy();
        match self.open.get_mut(&wanted.talk).filter(is_awaited) {
            Some(open) => {
                open.running = Some(Running { tool: wanted.call.name.clone(), progress, again });
                open.call = Some(wanted.call);
            }
            None => self.left = Some(wanted.rhythm),
        }
    }

    pub fn left(&mut self) -> Option<Rhythm> {
        self.left.take()
    }

    pub fn progress(&self) -> Option<(f64, Progress)> {
        let is_shown = |open: &&Open| open.conversation.is_busy() && !open.shows_itself;
        let busy = self.open.values().filter(is_shown).max_by_key(|open| open.asked)?;
        Some((busy.since, progress_of(busy)))
    }

    pub fn progress_of(&self, talk: &str) -> Option<Progress> {
        self.open.get(talk).filter(|open| open.conversation.is_busy()).map(progress_of)
    }

    pub fn used(&mut self, wanted: &Wanted, (answer, is_fine): (String, bool), chosen: impl FnOnce(Option<&str>) -> Option<Chosen>) {
        self.used += 1;
        let is_awaited = |open: &&mut Open| open.asked == wanted.asked && open.conversation.is_busy();
        let Some(open) = self.open.get_mut(&wanted.talk).filter(is_awaited) else { return };
        open.running = None;
        let next = open.conversation.used(answer, is_fine);
        self.follow(wanted.talk.clone(), next, chosen);
    }

    pub fn ended(&mut self) -> Vec<Finished> {
        std::mem::take(&mut self.ended)
    }

    pub fn stop(&mut self, talk: &str) {
        let Some(open) = self.open.get_mut(talk) else { return };
        open.call = None;
        if open.running.take().is_some() {
            self.left = Some(open.rhythm);
        }
        if let Some(outcome) = open.conversation.stop() {
            self.end(talk, outcome);
        }
    }

    pub fn stop_all(&mut self) {
        let names: Vec<String> = self.open.keys().cloned().collect();
        names.iter().for_each(|talk| self.stop(talk));
    }

    pub fn forget(&mut self, talk: &str) {
        if let Some(mut open) = self.open.remove(talk) {
            open.conversation.stop();
            if open.running.is_some() {
                self.left = Some(open.rhythm);
            }
        }
    }

    pub fn forget_all(&mut self) {
        self.open.retain(|_, open| open.conversation.is_busy());
    }

    pub fn has_memories(&self) -> bool {
        self.open.values().any(|open| !open.conversation.is_busy())
    }

    pub fn is_thinking(&self, talk: &str) -> bool {
        self.open.get(talk).is_some_and(|open| open.conversation.is_busy())
    }

    pub fn is_busy(&self) -> bool {
        self.open.values().any(|open| open.conversation.is_busy())
    }

    pub fn last_model(&self) -> Option<&str> {
        self.open.values().max_by_key(|open| open.asked).map(|open| open.model.as_str()).filter(|name| !name.is_empty())
    }

    pub fn tools_used(&self) -> u32 {
        self.used
    }

    pub fn spent(&self) -> Spent {
        self.spent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(talks: &mut Talks) {
        let arrived = talks.arrived.recv_timeout(std::time::Duration::from_secs(10)).expect("the pretend AI answers");
        talks.sender.send(arrived).expect("somebody listens");
        talks.receive();
    }

    #[test]
    fn without_an_ai_the_plugin_is_told_at_once() {
        let mut talks = Talks::default();
        talks.say(&Talk::new("").say("hello"), None, 0.0);
        assert!(matches!(&talks.ended()[..], [Finished { ended: Ended::NobodyChosen, .. }]));
        assert!(!talks.is_busy());
    }

    #[test]
    fn only_the_talk_that_was_automated_may_act() {
        let mut talks = Talks::default();
        talks.let_act("build");
        talks.say(&Talk::new("").say("hello"), Some(Chosen::Rehearsal), 0.0);
        talks.let_act("build");
        talks.say(&Talk::new("").named("build").say("hello"), Some(Chosen::Rehearsal), 0.0);
        let rhythms: Vec<Rhythm> = talks.open.values().map(|open| open.rhythm).collect();
        assert_eq!(rhythms, [Rhythm::Asked, Rhythm::Automated]);
        talks.say(&Talk::new("").named("build").say("hello"), Some(Chosen::Rehearsal), 0.0);
        assert_eq!(talks.open["build"].rhythm, Rhythm::Asked, "it is asked for each time");
    }

    #[test]
    fn a_tool_that_begins_the_talk_again_does_not_end_the_new_one() {
        let mut talks = Talks::default();
        let mut talk = Talk::new("").say("go");
        talk.tools.push(plugins::tools::ToolSpec { name: "go".into(), help: String::new(), schema: "{}".into() });
        talks.say(&talk, Some(Chosen::Rehearsal), 0.0);
        wait(&mut talks);
        let wanted = talks.calls(0.0).pop().expect("it uses the tool");
        talks.say(&talk, Some(Chosen::Rehearsal), 0.0);
        talks.used(&wanted, ("done".into(), true), |_| Some(Chosen::Rehearsal));
        assert!(talks.is_busy() && talks.ended().is_empty());
        wait(&mut talks);
        assert_eq!(talks.calls(0.0).len(), 1);
    }

    #[test]
    fn what_arrives_after_it_was_stopped_is_left_out() {
        let mut talks = Talks::default();
        talks.say(&Talk::new("").say("hello"), Some(Chosen::Rehearsal), 0.0);
        assert!(talks.is_thinking(""));
        talks.stop("");
        let stopped = talks.ended();
        assert!(
            matches!(&stopped[..], [Finished { ended: Ended::Done(outcome), .. }] if outcome.trouble == Some(Trouble::Stopped)),
            "{stopped:?}"
        );
        wait(&mut talks);
        assert!(talks.ended().is_empty() && !talks.is_busy());
        talks.say(&Talk::new("").say("hello"), Some(Chosen::Rehearsal), 0.0);
        wait(&mut talks);
        assert!(matches!(&talks.ended()[..], [Finished { ended: Ended::Done(outcome), .. }] if outcome.trouble.is_none()));
    }

    #[test]
    fn a_plugin_shows_its_own_progress_and_changes_the_habits() {
        let mut talks = Talks::default();
        let mut talk = Talk::new("You count.").shows_itself().say("go");
        assert_eq!(instructions(&talk), "You count.", "without tools there are no habits");
        talk.tools.push(plugins::tools::ToolSpec { name: "go".into(), help: String::new(), schema: "{}".into() });
        assert_eq!(instructions(&talk), format!("You count.\n\n{}", Talk::HABITS));
        assert_eq!(instructions(&talk.clone().habits("")), "You count.");
        talks.say(&talk, Some(Chosen::Rehearsal), 0.0);
        assert!(talks.progress().is_none(), "the client shows nothing");
        assert_eq!(talks.progress_of("").map(|progress| progress.step), Some(1));
        assert!(talks.progress_of("other").is_none());
    }

    #[test]
    fn the_player_empties_the_talks_that_wait_for_nothing() {
        let mut talks = Talks::default();
        talks.say(&Talk::new("").say("hello"), Some(Chosen::Rehearsal), 0.0);
        assert!(!talks.has_memories());
        talks.forget_all();
        assert!(talks.is_busy(), "the plugin still waits for its answer");
        wait(&mut talks);
        assert!(talks.has_memories());
        talks.forget_all();
        assert!(!talks.has_memories() && talks.open.is_empty());
    }

    #[test]
    fn a_tool_that_has_not_finished_is_asked_again_and_is_told_when_it_is_left() {
        let mut talks = Talks::default();
        let mut talk = Talk::new("").say("go");
        talk.tools.push(plugins::tools::ToolSpec { name: "go".into(), help: String::new(), schema: "{}".into() });
        talks.let_act("");
        talks.say(&talk, Some(Chosen::Rehearsal), 0.0);
        wait(&mut talks);
        let wanted = talks.calls(1.0).pop().expect("it uses the tool");
        talks.goes_on(wanted.clone(), "1/2".into(), 1.0);
        assert!(talks.calls(1.0).is_empty(), "not so soon");
        assert_eq!(talks.progress().map(|(_, now)| (now.note, now.progress, now.step)), Some(("I use go".into(), "1/2".into(), 2)));
        assert_eq!(talks.calls(2.0).first(), Some(&wanted));
        talks.goes_on(wanted, String::new(), 2.0);
        assert_eq!(talks.left(), None);
        talks.stop("");
        assert_eq!((talks.left(), talks.progress()), (Some(Rhythm::Automated), None));
        assert!(talks.calls(9.0).is_empty());
    }
}
