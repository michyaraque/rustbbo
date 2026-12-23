use std::fmt;

use plugins::actions::{Action, Place};
use plugins::api::Call;
use plugins::events::{EventKind, Happening};
use plugins::limits::MOST_CALLS;
use plugins::message::{Description, Input, Output};
use plugins::permission::{FREE, Permission, REPLY};
use plugins::wire;
use wasmi::{
    Caller, Config, Extern, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TrapCode, TypedFunc, TypedResumableCall, Val,
};

use crate::about::About;

const MEMORY: usize = 32 << 20;
const WORK: u64 = 60_000_000;
const LONGEST_MESSAGE: usize = 8 << 20;
const LONGEST_DRAWING: usize = 1 << 20;
const MOST_COPIED: usize = 32 << 20;
const MOST_ACTIONS: usize = 500;
const MOST_PLACES: usize = 2_000;
const MOST_PACKETS: usize = 3_000;
const LONGEST_WORDS: usize = 2_000;
const LONGEST_EXPLANATION: usize = 2_000;
const MOST_TABLES: usize = 8;
const LARGEST_TABLE: usize = 100_000;
const CLIENT: &str = "client";
const BROKEN: &str = "broken";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("it is not a plugin: {0}")]
    NotAPlugin(String),
    #[error("{}", explained(*.0))]
    OtherVersion(u32),
    #[error("this client is older than the plugin, which uses something it does not have yet: update the client")]
    NeedsNewerClient,
    /// It is damaged or it lies: the player would accept less than what it does.
    #[error("it uses {}, which its permissions do not say", listed(.0))]
    Undeclared(Vec<Permission>),
    #[error("it stopped: {0}")]
    Broken(String),
    /// It did not end, and this is the method that was running.
    #[error("it stopped: {0} took too long. Look for a loop without a way out, or for too much work in one go")]
    TooSlow(String),
}

#[derive(Debug, Clone, Copy)]
struct Asked {
    gate: Option<Permission>,
    at: u32,
    length: u32,
}

impl fmt::Display for Asked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("the plugin asks the client")
    }
}

impl wasmi::errors::HostError for Asked {}

struct Desk {
    limits: StoreLimits,
    reply: Vec<u8>,
    explanation: String,
}

/// Compiles plugins. One is enough for all of them.
pub struct Engine {
    engine: wasmi::Engine,
}

impl Default for Engine {
    fn default() -> Self {
        let mut config = Config::default();
        config.consume_fuel(true);
        Self { engine: wasmi::Engine::new(&config) }
    }
}

/// A plugin that is running. It only sees its own memory and what the client answers.
pub struct Machine {
    store: Store<Desk>,
    memory: Memory,
    reserve: TypedFunc<u32, u32>,
    dispatch: TypedFunc<(), u64>,
    permissions: Vec<Permission>,
    description: Description,
    additions: u32,
}

fn not_a_plugin(error: impl fmt::Display) -> Fault {
    Fault::NotAPlugin(error.to_string())
}

fn listed(permissions: &[Permission]) -> String {
    permissions.iter().map(|permission| permission.name()).collect::<Vec<_>>().join(", ")
}

/// Which of both is older, the plugin or this client, and what has to be updated.
fn explained(api: u32) -> String {
    let current = plugins::API;
    if api < current {
        let advice = "run `cargo update -p plugins` in its folder and build it again";
        format!("the plugin is older than this client (it has the version {api} of the plugins, and the client the {current}): {advice}")
    } else {
        format!(
            "this client is older than the plugin (it has the version {current} of the plugins, and the plugin the {api}): update the client"
        )
    }
}

/// The `API` and the `ADDITIONS` it was built with.
fn made_for(module: &Module) -> Option<[u32; 2]> {
    let mut sections = module.custom_sections();
    let section = sections.find(|section| section.name() == plugins::API_SECTION)?;
    let (numbers, []) = section.data().as_chunks::<4>() else { return None };
    <[_; 2]>::try_from(numbers).ok().map(|numbers| numbers.map(u32::from_le_bytes))
}

/// The longest answer to a message. What is drawn becomes much larger once it is read.
fn longest_answer<E>(input: &Input<E>) -> usize {
    match input {
        Input::Hear(_) | Input::Save => LONGEST_MESSAGE,
        _ => LONGEST_DRAWING,
    }
}

fn words_of(place: &Place) -> usize {
    match place {
        Place::Command(words) | Place::Toolbar { tip: words, .. } | Place::Window { title: words, .. } => words.len(),
        Place::Menu { label, .. } | Place::Tab { label, .. } | Place::Panel { label, .. } => label.len(),
        Place::Key(_) | Place::Every(_) | Place::Settings | Place::Overlay => 0,
    }
}

/// Refuses a plugin with more methods, places or words than the client can show.
fn check_description(description: &Description) -> Result<(), Fault> {
    let Description { heard, packets, actions } = description;
    let places: usize = actions.iter().map(|action| action.places.len().max(action.asked.len())).sum();
    if actions.len() > MOST_ACTIONS || places > MOST_PLACES || heard.len() > EventKind::ALL.len() || packets.len() > MOST_PACKETS {
        return Err(not_a_plugin("it has too many methods or places"));
    }
    let is_long = |action: &Action| {
        let words = [&action.owner, &action.name, &action.help, &action.confirm, &action.ask];
        words.into_iter().any(|words| words.len() > LONGEST_WORDS) || action.places.iter().any(|place| words_of(place) > LONGEST_WORDS)
    };
    if actions.iter().any(is_long) { Err(not_a_plugin("the words of one of its methods are too long")) } else { Ok(()) }
}

fn memory_of(caller: &Caller<Desk>) -> Option<Memory> {
    caller.get_export("memory").and_then(Extern::into_memory)
}

fn deliver_reply(mut caller: Caller<Desk>, into: u32) -> Result<(), wasmi::Error> {
    let reply = std::mem::take(&mut caller.data_mut().reply);
    let memory = memory_of(&caller).ok_or_else(|| wasmi::Error::new("no memory"))?;
    memory.write(&mut caller, into as usize, &reply).map_err(|e| wasmi::Error::new(e.to_string()))
}

fn listen_to_explanation(mut caller: Caller<Desk>, at: u32, length: u32) {
    let Some(memory) = memory_of(&caller) else { return };
    let at = at as usize;
    let text = memory.data(&caller).get(at..at.saturating_add((length as usize).min(LONGEST_EXPLANATION)));
    let text = text.map(|text| String::from_utf8_lossy(text).into_owned()).unwrap_or_default();
    caller.data_mut().explanation = text;
}

impl Machine {
    /// Starts a plugin and asks it what it does, without giving it access to anything.
    ///
    /// # Errors
    /// When the program is not a plugin, is for another version or breaks while it describes itself.
    pub fn open(engine: &Engine, program: &[u8]) -> Result<Self, Fault> {
        let module = Module::new(&engine.engine, program).map_err(not_a_plugin)?;
        let additions = match made_for(&module) {
            None => return Err(not_a_plugin("it does not say for which client it was made")),
            Some([api, _]) if api != plugins::API => return Err(Fault::OtherVersion(api)),
            Some([_, additions]) if additions > plugins::ADDITIONS => return Err(Fault::NeedsNewerClient),
            Some([_, additions]) => additions,
        };
        let mut linker = Linker::<Desk>::new(&engine.engine);
        let mut permissions = Vec::new();
        for import in module.imports().filter(|import| import.module() == CLIENT) {
            let gate = match import.name() {
                REPLY | BROKEN => continue,
                FREE => None,
                name => Some(
                    Permission::of(name)
                        .ok_or_else(|| Fault::NotAPlugin(format!("it asks for {name}, which this client does not have")))?,
                ),
            };
            permissions.extend(gate);
            let ask = move |at: u32, length: u32| -> Result<u32, wasmi::Error> { Err(wasmi::Error::host(Asked { gate, at, length })) };
            linker.func_wrap(CLIENT, import.name(), ask).map_err(not_a_plugin)?;
        }
        linker.func_wrap(CLIENT, REPLY, deliver_reply).map_err(not_a_plugin)?;
        linker.func_wrap(CLIENT, BROKEN, listen_to_explanation).map_err(not_a_plugin)?;
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).memories(1).tables(MOST_TABLES).table_elements(LARGEST_TABLE).build();
        let mut store = Store::new(&engine.engine, Desk { limits, reply: Vec::new(), explanation: String::new() });
        store.limiter(|desk| &mut desk.limits);
        store.set_fuel(WORK).map_err(not_a_plugin)?;
        let instance = linker.instantiate_and_start(&mut store, &module).map_err(not_a_plugin)?;
        let memory = instance.get_memory(&store, "memory").ok_or_else(|| not_a_plugin("it has no memory"))?;
        let reserve = instance.get_typed_func(&store, "reserve").map_err(not_a_plugin)?;
        let dispatch = instance.get_typed_func(&store, "dispatch").map_err(not_a_plugin)?;
        let description = Description { heard: Vec::new(), packets: Vec::new(), actions: Vec::new() };
        let mut machine = Self { store, memory, reserve, dispatch, permissions, description, additions };
        match machine.ask(&Input::Describe, &mut |_| Vec::new())? {
            Output::Description(found) => {
                check_description(&found)?;
                for permission in found.heard.iter().filter_map(|kind| kind.permission()) {
                    if !machine.permissions.contains(&permission) {
                        machine.permissions.push(permission);
                    }
                }
                machine.description = found;
                Ok(machine)
            }
            _ => Err(not_a_plugin("it does not say what it does")),
        }
    }

    pub fn description(&self) -> &Description {
        &self.description
    }

    /// What it can do, taken from the functions its program imports and the events it hears: it has no way to do anything else.
    pub fn permissions(&self) -> &[Permission] {
        &self.permissions
    }

    /// Refuses a plugin that uses something it does not declare.
    ///
    /// # Errors
    /// When what it says of itself lacks a permission its program uses.
    pub fn agrees_with(&self, about: &About) -> Result<(), Fault> {
        let undeclared = about.undeclared(&self.permissions);
        if undeclared.is_empty() { Ok(()) } else { Err(Fault::Undeclared(undeclared)) }
    }

    /// The `ADDITIONS` of the API it was built with: an older client cannot run it.
    pub fn additions(&self) -> u32 {
        self.additions
    }

    /// How many bytes it is using.
    pub fn memory_size(&self) -> usize {
        self.memory.data_size(&self.store)
    }

    /// Gives a message to the plugin and waits for its answer. `client` answers what the plugin asks meanwhile.
    ///
    /// # Errors
    /// When the plugin breaks or takes too long. It cannot be used after that.
    pub fn ask(&mut self, input: &Input, client: &mut dyn FnMut(Call) -> Vec<u8>) -> Result<Output, Fault> {
        self.ask_while(input, &mut |call| Some(client(call)))
    }

    /// The same, for a message whose event may be packed already and for a client that can stop answering: a call it gives nothing for
    /// ends the message as one that takes too long.
    ///
    /// # Errors
    /// The same.
    pub fn ask_while<E: Happening>(&mut self, input: &Input<E>, client: &mut dyn FnMut(Call) -> Option<Vec<u8>>) -> Result<Output, Fault> {
        let message = wire::encode(input);
        let too_slow = |machine: &Self| Fault::TooSlow(input.method(&machine.description.actions));
        let explain = |machine: &Self, error: &wasmi::Error| {
            if error.as_trap_code() == Some(TrapCode::OutOfFuel) { too_slow(machine) } else { machine.explain(error) }
        };
        self.store.set_fuel(WORK).map_err(not_a_plugin)?;
        let at = self.reserve.call(&mut self.store, message.len() as u32).map_err(|e| explain(self, &e))?;
        self.memory.write(&mut self.store, at as usize, &message).map_err(not_a_plugin)?;
        let mut call = self.dispatch.call_resumable(&mut self.store, ());
        let (mut calls, mut copied) = (0, 0);
        let answer = loop {
            match call.map_err(|e| explain(self, &e))? {
                TypedResumableCall::Finished(answer) => break answer,
                TypedResumableCall::OutOfFuel(_) => return Err(too_slow(self)),
                TypedResumableCall::HostTrap(waiting) => {
                    let Some(&asked) = waiting.host_error().downcast_ref::<Asked>() else {
                        return Err(explain(self, waiting.host_error()));
                    };
                    calls += 1;
                    let question = self.question(asked)?;
                    copied += asked.length as usize;
                    if calls > MOST_CALLS || copied > MOST_COPIED {
                        return Err(too_slow(self));
                    }
                    let reply = client(question).ok_or_else(|| too_slow(self))?;
                    copied += reply.len();
                    let length = reply.len() as i32;
                    self.store.data_mut().reply = reply;
                    call = waiting.resume(&mut self.store, &[Val::I32(length)]);
                }
            }
        };
        let (at, length) = ((answer >> 32) as usize, answer as u32 as usize);
        wire::decode(self.read(at, length, longest_answer(input))?).ok_or_else(|| not_a_plugin("its answer is not understood"))
    }

    fn question(&self, asked: Asked) -> Result<Call, Fault> {
        let call: Call = wire::decode(self.read(asked.at as usize, asked.length as usize, LONGEST_MESSAGE)?)
            .ok_or_else(|| not_a_plugin("it asks for something unknown"))?;
        if call.permission() == asked.gate { Ok(call) } else { Err(not_a_plugin("it asks for something without saying so")) }
    }

    fn read(&self, at: usize, length: usize, longest: usize) -> Result<&[u8], Fault> {
        let end = at.checked_add(length).filter(|_| length <= longest);
        end.and_then(|end| self.memory.data(&self.store).get(at..end)).ok_or_else(|| not_a_plugin("its message is out of its memory"))
    }

    fn explain(&self, error: &wasmi::Error) -> Fault {
        let explanation = &self.store.data().explanation;
        Fault::Broken(if explanation.is_empty() { error.to_string() } else { explanation.clone() })
    }
}
