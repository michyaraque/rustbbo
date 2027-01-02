use plugins::actions::{Argument, Replies};
use plugins::api::Call;
use plugins::events::{EventKind, Happening};
use plugins::limits::MOST_CALLS;
use plugins::message::{Input, Output};
use plugins::wire;
use serde::Serialize;
use wasmi::{TypedResumableCall, TypedResumableCallHostTrap, TypedResumableCallOutOfFuel, Val};

use super::{Asked, Fault, LONGEST_DRAWING, LONGEST_MESSAGE, MOST_COPIED, Machine, WORK, not_a_plugin};

const SLICE: u64 = WORK / 60;
const MOST_WORK: u64 = WORK * 40;

#[derive(Debug, Clone, PartialEq)]
pub enum Turn {
    Done(Box<Output>),
    NotYet,
}

enum Waiting {
    Reply(TypedResumableCallHostTrap<u64>, i32),
    Work(TypedResumableCallOutOfFuel<u64>),
}

#[derive(Serialize)]
struct Kind(EventKind);

impl Happening for Kind {
    fn kind(&self) -> EventKind {
        self.0
    }
}

fn without_its_words<E: Happening>(input: &Input<E>) -> Input<Kind> {
    match input {
        Input::Describe => Input::Describe,
        Input::Start { .. } => Input::Start { settings: None },
        Input::Hear(event) => Input::Hear(Kind(event.kind())),
        &Input::Wake { number } => Input::Wake { number },
        &Input::Act { action, .. } => Input::Act { action, given: Argument::Nothing, replies: Replies::default() },
        &Input::View { action, .. } => Input::View { action, given: Argument::Nothing, touch: None },
        &Input::Offer { action, place, .. } => Input::Offer { action, place, given: Argument::Nothing },
        &Input::Overlay { action } => Input::Overlay { action },
        Input::Save => Input::Save,
        Input::Tool { name, .. } => Input::Tool { name: name.clone(), given: String::new() },
        Input::StopTool => Input::StopTool,
    }
}

struct Done {
    asked: Input<Kind>,
    most: u64,
    calls: u32,
    copied: usize,
    work: u64,
}

impl Done {
    fn longest_answer(&self) -> usize {
        match self.asked {
            Input::Hear(_) | Input::Save => LONGEST_MESSAGE,
            _ => LONGEST_DRAWING,
        }
    }
}

pub(super) struct Paused {
    waiting: Waiting,
    done: Done,
}

type Client<'a> = &'a mut dyn FnMut(Call) -> Vec<u8>;
type IsOver<'a> = &'a mut dyn FnMut() -> bool;
type Called = Result<TypedResumableCall<u64>, wasmi::Error>;

impl Machine {
    pub fn is_paused(&self) -> bool {
        self.paused.is_some()
    }

    pub fn begin<E: Happening>(&mut self, input: &Input<E>, client: Client, is_over: IsOver) -> Result<Turn, Fault> {
        self.start(input, MOST_WORK, client, is_over)
    }

    pub(super) fn start<E: Happening>(&mut self, input: &Input<E>, most: u64, client: Client, is_over: IsOver) -> Result<Turn, Fault> {
        if self.is_paused() {
            return Err(not_a_plugin("it was asked for something while it had another thing half done"));
        }
        let done = Done { asked: without_its_words(input), most, calls: 0, copied: 0, work: 0 };
        self.hand_over(input)?;
        self.store.set_fuel(SLICE).map_err(not_a_plugin)?;
        let call = self.dispatch.call_resumable(&mut self.store, ());
        self.work(call, done, client, is_over)
    }

    pub fn go_on(&mut self, client: Client, is_over: IsOver) -> Result<Turn, Fault> {
        let Some(Paused { waiting, done }) = self.paused.take() else { return Err(not_a_plugin("nothing was left half done")) };
        let call = match waiting {
            Waiting::Reply(waiting, length) => {
                self.store.set_fuel(SLICE).map_err(not_a_plugin)?;
                waiting.resume(&mut self.store, &[Val::I32(length)])
            }
            Waiting::Work(waiting) => self.feed(waiting)?,
        };
        self.work(call, done, client, is_over)
    }

    fn feed(&mut self, waiting: TypedResumableCallOutOfFuel<u64>) -> Result<Called, Fault> {
        self.store.set_fuel(SLICE.max(waiting.required_fuel())).map_err(not_a_plugin)?;
        Ok(waiting.resume(&mut self.store))
    }

    fn too_slow(&self, done: &Done) -> Fault {
        Fault::TooSlow(done.asked.method(&self.description.actions))
    }

    fn work(&mut self, mut call: Called, mut done: Done, client: Client, is_over: IsOver) -> Result<Turn, Fault> {
        loop {
            match call.map_err(|error| self.explain(&error))? {
                TypedResumableCall::Finished(answer) => {
                    let (at, length) = ((answer >> 32) as usize, answer as u32 as usize);
                    let output = wire::decode(self.read(at, length, done.longest_answer())?);
                    return output.map(|output| Turn::Done(Box::new(output))).ok_or_else(|| not_a_plugin("its answer is not understood"));
                }
                TypedResumableCall::OutOfFuel(waiting) => {
                    done.work += SLICE;
                    if done.work >= done.most {
                        return Err(self.too_slow(&done));
                    }
                    if is_over() {
                        self.paused = Some(Paused { waiting: Waiting::Work(waiting), done });
                        return Ok(Turn::NotYet);
                    }
                    call = self.feed(waiting)?;
                }
                TypedResumableCall::HostTrap(waiting) => {
                    let Some(&asked) = waiting.host_error().downcast_ref::<Asked>() else {
                        return Err(self.explain(waiting.host_error()));
                    };
                    let question = self.question(asked)?;
                    done.calls += 1;
                    done.copied += asked.length as usize;
                    if done.calls > MOST_CALLS || done.copied > MOST_COPIED {
                        return Err(self.too_slow(&done));
                    }
                    let reply = client(question);
                    done.copied += reply.len();
                    let length = reply.len() as i32;
                    self.store.data_mut().reply = reply;
                    if is_over() {
                        self.paused = Some(Paused { waiting: Waiting::Reply(waiting, length), done });
                        return Ok(Turn::NotYet);
                    }
                    call = waiting.resume(&mut self.store, &[Val::I32(length)]);
                }
            }
        }
    }
}
