use std::collections::VecDeque;
use std::sync::Arc;

use crate::model::Provider;
use crate::session::Session;
use crate::turn::{End, Entry, Spent, Tool, ToolCall, ToolResult, Trouble, Turn};

const MOST_REPEATED: u32 = 5;
const MOST_NEW_TOKENS: u32 = 100_000;
const LONGEST_RESULT: usize = 12_000;
const LONGEST_PAST: usize = 6_000;
const STOPPED: &str = "the player stopped it";
const UNFINISHED: &str = "(I was stopped before I finished)";
const SPEAK: &str = "(The player has read nothing yet: answer them now)";
const CUT: &str = "\n(cut here: ask for less)";
#[derive(Debug, Clone)]
pub struct Question {
    pub instructions: Arc<str>,
    pub tools: Arc<[Tool]>,
    pub entries: Vec<Arc<Entry>>,
    pub session: Session,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub text: String,
    pub trouble: Option<Trouble>,
    pub spent: Spent,
}

#[derive(Debug)]
pub enum Next {
    Ask(Question),
    Use(ToolCall),
    End(Outcome),
}

#[derive(Debug, Default)]
struct Repeated {
    last: Option<(String, String, String)>,
    times: u32,
}

impl Repeated {
    fn is_stuck(&mut self, call: &ToolCall, answer: &str) -> bool {
        let now = (call.name.clone(), call.given.clone(), answer.to_owned());
        self.times = if self.last.as_ref() == Some(&now) { self.times + 1 } else { 1 };
        self.last = Some(now);
        self.times >= MOST_REPEATED
    }
}

#[derive(Debug)]
pub struct Conversation {
    instructions: Arc<str>,
    tools: Arc<[Tool]>,
    entries: Vec<Arc<Entry>>,
    waiting: VecDeque<ToolCall>,
    results: Vec<ToolResult>,
    spent: Spent,
    repeated: Repeated,
    steps: u32,
    note: String,
    session: Session,
    is_busy: bool,
}

fn cut(mut text: String, longest: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(longest) {
        text.truncate(end);
        text.push_str(CUT);
    }
    text
}

fn only_what_was_said(entries: &[Arc<Entry>]) -> Vec<Arc<Entry>> {
    let mut said: Vec<(&str, &str)> = Vec::new();
    for entry in entries {
        match entry.as_ref() {
            Entry::Player(words) if words != SPEAK => said.push((words, UNFINISHED)),
            Entry::Model { text, calls, .. } if calls.is_empty() && !text.is_empty() => {
                if let Some((_, answer)) = said.last_mut() {
                    *answer = text;
                }
            }
            Entry::Player(_) | Entry::Model { .. } | Entry::Results(_) => {}
        }
    }
    let mut left = LONGEST_PAST;
    let fits = |(words, answer): &&(&str, &str)| {
        let length = words.len() + answer.len();
        let has_room = length <= left;
        left = if has_room { left - length } else { 0 };
        has_room
    };
    let first = said.len() - said.iter().rev().take_while(fits).count();
    let pair = |&(words, answer): &(&str, &str)| {
        [Entry::Player(words.to_owned()), Entry::Model { text: answer.to_owned(), calls: Vec::new(), kept: None }].map(Arc::new)
    };
    said[first..].iter().flat_map(pair).collect()
}

impl Conversation {
    pub fn new(instructions: &str, tools: Vec<Tool>) -> Self {
        Self {
            instructions: instructions.into(),
            tools: tools.into(),
            entries: Vec::new(),
            waiting: VecDeque::new(),
            results: Vec::new(),
            spent: Spent::default(),
            repeated: Repeated::default(),
            steps: 0,
            note: String::new(),
            session: Session::default(),
            is_busy: false,
        }
    }

    pub fn note(&self) -> &str {
        &self.note
    }

    pub fn steps(&self) -> u32 {
        self.steps
    }

    pub fn spent(&self) -> Spent {
        self.spent
    }

    pub fn is_busy(&self) -> bool {
        self.is_busy
    }

    fn question(&self) -> Question {
        Question {
            instructions: Arc::clone(&self.instructions),
            tools: Arc::clone(&self.tools),
            entries: self.entries.clone(),
            session: self.session.clone(),
        }
    }

    fn add(&mut self, entry: Entry) {
        self.entries.push(Arc::new(entry));
    }

    pub fn say(&mut self, words: String) -> Question {
        self.settle();
        self.begin_session();
        self.entries = only_what_was_said(&self.entries);
        (self.spent, self.repeated, self.is_busy) = (Spent::default(), Repeated::default(), true);
        (self.steps, self.note) = (0, String::new());
        self.add(Entry::Player(words));
        self.question()
    }

    pub fn answered(&mut self, turn: Result<Turn, Trouble>) -> Next {
        let turn = match turn {
            Ok(turn) => turn,
            Err(trouble) => return self.end(String::new(), Some(trouble)),
        };
        self.spent += turn.spent;
        self.steps += 1;
        match turn.end {
            End::CutOff => return self.end(turn.text, Some(Trouble::CutOff)),
            End::Declined => return self.end(turn.text, Some(Trouble::Declined)),
            End::Finished | End::UsesTools => {}
        }
        let Turn { text, calls, kept, .. } = turn;
        let is_silent = calls.is_empty() && text.trim().is_empty();
        if is_silent && !matches!(self.entries.last().map(AsRef::as_ref), Some(Entry::Player(words)) if words == SPEAK) {
            self.add(Entry::Player(SPEAK.to_owned()));
            return Next::Ask(self.question());
        }
        let is_free = kept.by == Provider::ThisComputer;
        self.waiting = calls.iter().cloned().collect();
        self.add(Entry::Model { text: text.clone(), calls, kept: Some(kept) });
        text.trim().clone_into(&mut self.note);
        match self.waiting.front() {
            Some(_) if !is_free && self.spent.new_ones() > MOST_NEW_TOKENS => self.end(text, Some(Trouble::TooMuch)),
            Some(call) => Next::Use(call.clone()),
            None => self.end(text, None),
        }
    }

    pub fn used(&mut self, text: String, is_fine: bool) -> Next {
        let Some(call) = self.waiting.pop_front() else { return self.end(String::new(), Some(Trouble::Stopped)) };
        let text = cut(text, LONGEST_RESULT);
        let is_stuck = self.repeated.is_stuck(&call, &text);
        self.results.push(ToolResult { id: call.id, text, is_fine });
        if is_stuck {
            return self.end(String::new(), Some(Trouble::Stuck));
        }
        if let Some(next) = self.waiting.front() {
            return Next::Use(next.clone());
        }
        let results = std::mem::take(&mut self.results);
        self.add(Entry::Results(results));
        Next::Ask(self.question())
    }

    pub fn stop(&mut self) -> Option<Outcome> {
        self.is_busy.then(|| self.finish(String::new(), Some(Trouble::Stopped)))
    }

    fn begin_session(&mut self) {
        std::mem::take(&mut self.session).close();
    }

    fn settle(&mut self) {
        let left = self.waiting.drain(..).map(|call| ToolResult { id: call.id, text: STOPPED.to_owned(), is_fine: false });
        self.results.extend(left);
        if !self.results.is_empty() {
            let results = std::mem::take(&mut self.results);
            self.add(Entry::Results(results));
        }
    }

    fn finish(&mut self, text: String, trouble: Option<Trouble>) -> Outcome {
        self.settle();
        self.begin_session();
        self.is_busy = false;
        if trouble.is_some() && matches!(self.entries.last().map(AsRef::as_ref), Some(Entry::Player(_))) {
            self.entries.pop();
        }
        Outcome { text, trouble, spent: self.spent }
    }

    fn end(&mut self, text: String, trouble: Option<Trouble>) -> Next {
        Next::End(self.finish(text, trouble))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::turn::Kept;

    fn turn(text: &str, calls: &[(&str, &str)]) -> Turn {
        let call =
            |(at, (name, given)): (usize, &(&str, &str))| ToolCall { id: at.to_string(), name: (*name).into(), given: (*given).into() };
        Turn {
            text: text.into(),
            thought: String::new(),
            calls: calls.iter().enumerate().map(call).collect(),
            end: if calls.is_empty() { End::Finished } else { End::UsesTools },
            spent: Spent { fresh: 10, reused: 5, written: 2 },
            kept: Kept { by: Provider::Compatible, at: String::new(), message: Value::Null },
        }
    }

    fn talk() -> Conversation {
        Conversation::new("You count.", Vec::new())
    }

    #[test]
    fn the_tools_run_one_by_one_and_their_results_go_together() {
        let mut talk = talk();
        assert_eq!(talk.say("How many?".into()).entries.len(), 1);
        let Next::Use(first) = talk.answered(Ok(turn("", &[("count", "{}"), ("list", "{}")]))) else { panic!("it uses a tool") };
        assert_eq!(first.name, "count");
        let Next::Use(second) = talk.used("4".into(), true) else { panic!("there is another one") };
        assert_eq!(second.name, "list");
        let Next::Ask(question) = talk.used("no".into(), false) else { panic!("the model goes on") };
        let Entry::Results(results) = question.entries[2].as_ref() else { panic!("the results") };
        assert_eq!(results.iter().map(|result| (result.id.as_str(), result.is_fine)).collect::<Vec<_>>(), [("0", true), ("1", false)]);
        let Next::End(outcome) = talk.answered(Ok(turn("There are 4", &[]))) else { panic!("it ends") };
        assert_eq!(outcome, Outcome { text: "There are 4".into(), trouble: None, spent: Spent { fresh: 20, reused: 10, written: 4 } });
        assert!(!talk.is_busy());
        let question = talk.say("And now?".into());
        let Entry::Model { text, calls, kept } = question.entries[1].as_ref() else { panic!("what it answered") };
        assert_eq!((text.as_str(), calls.len(), kept), ("There are 4", 0, &None));
        assert_eq!(question.entries.len(), 3, "only what was said is told again, and not what the tools answered");
    }

    #[test]
    fn what_failed_is_not_left_in_the_talk() {
        let mut talk = talk();
        talk.say("Hello".into());
        let Next::End(outcome) = talk.answered(Err(Trouble::Busy)) else { panic!("it ends") };
        assert_eq!(outcome.trouble, Some(Trouble::Busy));
        assert_eq!(talk.say("Hello".into()).entries.len(), 1);
    }

    #[test]
    fn every_tool_has_a_result_after_it_is_stopped() {
        let mut talk = talk();
        talk.say("Hello".into());
        talk.answered(Ok(turn("", &[("count", "{}"), ("list", "{}")])));
        talk.used("4".into(), true);
        assert_eq!(talk.stop().and_then(|outcome| outcome.trouble), Some(Trouble::Stopped));
        assert_eq!(talk.stop(), None);
        let Entry::Results(results) = talk.entries[2].as_ref() else { panic!("the results") };
        assert_eq!((results.len(), results[1].text.as_str()), (2, STOPPED));
        let question = talk.say("Go on".into());
        assert!(matches!(question.entries[1].as_ref(), Entry::Model { text, .. } if text == UNFINISHED));
    }

    #[test]
    fn the_same_request_with_the_same_answer_does_not_go_on_for_ever() {
        let mut talk = talk();
        talk.say("Hello".into());
        for time in 1..=MOST_REPEATED {
            talk.answered(Ok(turn("", &[("count", "{}")])));
            let next = talk.used("4".into(), true);
            let is_over = matches!(&next, Next::End(outcome) if outcome.trouble == Some(Trouble::Stuck));
            assert_eq!(is_over, time == MOST_REPEATED, "{next:?}");
        }
        talk.say("Hello".into());
        for number in 0..50 {
            talk.answered(Ok(turn("", &[("count", "{}")])));
            assert!(matches!(talk.used(number.to_string(), true), Next::Ask(_)), "a long work is not a loop");
        }
    }

    #[test]
    fn a_question_that_costs_too_much_is_stopped() {
        let mut talk = talk();
        talk.say("Hello".into());
        let costly = Turn { spent: Spent { fresh: MOST_NEW_TOKENS, reused: 0, written: 1 }, ..turn("I look", &[("count", "{}")]) };
        let Next::End(outcome) = talk.answered(Ok(costly)) else { panic!("it ends") };
        assert_eq!(outcome.trouble, Some(Trouble::TooMuch));
        talk.say("Hello".into());
        let reused = Turn { spent: Spent { fresh: 1, reused: u32::MAX, written: 1 }, ..turn("I look", &[("count", "{}")]) };
        assert!(matches!(talk.answered(Ok(reused)), Next::Use(_)), "what is reused costs almost nothing");
        assert_eq!((talk.note(), talk.steps()), ("I look", 1));
    }

    #[test]
    fn a_long_talk_forgets_its_beginning_and_a_long_answer_is_cut() {
        let mut talk = talk();
        for number in 0..20 {
            talk.say(format!("{number} {}", "a".repeat(LONGEST_PAST / 4)));
            talk.answered(Ok(turn("Fine", &[])));
        }
        let question = talk.say("Hello".into());
        assert!(question.entries.len() < 10, "{}", question.entries.len());
        assert!(matches!(question.entries[question.entries.len() - 3].as_ref(), Entry::Player(words) if words.starts_with("19 ")));
        talk.answered(Ok(turn("", &[("count", "{}")])));
        let Next::Ask(question) = talk.used("é".repeat(LONGEST_RESULT * 2), true) else { panic!("it goes on") };
        let Some(Entry::Results(results)) = question.entries.last().map(AsRef::as_ref) else { panic!("the results") };
        assert!(results[0].text.ends_with(CUT) && results[0].text.chars().count() == LONGEST_RESULT + CUT.len());
    }

    #[test]
    fn a_model_that_says_nothing_is_asked_once_more() {
        let mut talk = talk();
        talk.say("How many?".into());
        talk.answered(Ok(turn("", &[("count", "{}")])));
        talk.used("4".into(), true);
        let Next::Ask(question) = talk.answered(Ok(turn(" ", &[]))) else { panic!("it is asked again") };
        assert!(matches!(question.entries.last().map(AsRef::as_ref), Some(Entry::Player(words)) if words == SPEAK));
        let Next::End(outcome) = talk.answered(Ok(turn("", &[]))) else { panic!("only once") };
        assert_eq!(outcome.trouble, None);
        assert_eq!(talk.say("And now?".into()).entries.len(), 3, "what was asked by the client is not part of the talk");
    }
}
