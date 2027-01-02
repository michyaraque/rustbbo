use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::task::Poll;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::room::FurniId;
use crate::settings;

mod area;
mod boxes;
mod build;
mod floor;
mod groups;
mod input;
mod listing;
mod numbers;
mod people;
mod plugins;
mod ready;
mod wired;
mod words;

pub use self::input::ToolInput;
pub use self::ready::{CatalogueTools, FloorTools, FurniTools, InventoryTools, PluginTools, RoomTools, UserTools, WiredTools};

#[doc(hidden)]
pub type Schema = Value;

const DONE: &str = "Done";

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Told {
    Fine(String),
    Wrong(String),
    Later(String),
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub help: String,
    pub schema: String,
}

#[doc(hidden)]
#[derive(Debug, Clone, Default)]
pub struct ToolGiven(Map<String, Value>);

impl ToolGiven {
    pub fn of(value: &Value) -> Result<Self, String> {
        value.as_object().map(|fields| Self(fields.clone())).ok_or_else(|| "an object".to_owned())
    }

    pub fn read(text: &str) -> Result<Self, String> {
        let text = if text.trim().is_empty() { "{}" } else { text };
        serde_json::from_str(text).map(Self).map_err(|error| format!("the arguments are not an object of JSON: {error}"))
    }

    pub fn take<T: ToolInput>(&self, name: &str) -> Result<T, String> {
        T::read(self.0.get(name).unwrap_or(&Value::Null)).map_err(|why| format!("`{name}` has to be {why}"))
    }
}

#[doc(hidden)]
pub struct ToolField {
    pub name: &'static str,
    pub help: &'static str,
    pub schema: fn() -> Value,
    pub is_optional: bool,
}

#[doc(hidden)]
pub fn object(fields: &[ToolField]) -> Value {
    let described = |field: &ToolField| {
        let mut schema = (field.schema)();
        if let (Some(schema), false) = (schema.as_object_mut(), field.help.is_empty()) {
            schema.insert("description".to_owned(), field.help.into());
        }
        (field.name.to_owned(), schema)
    };
    let properties: Map<String, Value> = fields.iter().map(described).collect();
    let required: Vec<&str> = fields.iter().filter(|field| !field.is_optional).map(|field| field.name).collect();
    json!({ "type": "object", "properties": properties, "required": required })
}

#[doc(hidden)]
pub struct Tool<P: 'static> {
    pub name: &'static str,
    pub help: &'static str,
    pub fields: &'static [ToolField],
    pub run: fn(&mut P, &ToolGiven) -> Result<Told, String>,
}

impl<P> Tool<P> {
    pub fn spec(&self) -> ToolSpec {
        ToolSpec { name: self.name.to_owned(), help: self.help.to_owned(), schema: object(self.fields).to_string() }
    }

    pub fn run_one(tools: &[Self], plugin: &mut P, name: &str, given: &ToolGiven) -> Option<Told> {
        let tool = tools.iter().find(|tool| tool.name == name)?;
        Some((tool.run)(plugin, given).unwrap_or_else(Told::Wrong))
    }
}

#[doc(hidden)]
pub struct Outcome<T>(pub T);

#[doc(hidden)]
pub trait TellsResult {
    fn told(self) -> Told;
}

impl<T: Serialize, E: Display> TellsResult for Outcome<Result<T, E>> {
    fn told(self) -> Told {
        self.0.map_or_else(|error| Told::Wrong(error.to_string()), |value| written(&value))
    }
}

impl TellsResult for Outcome<Told> {
    fn told(self) -> Told {
        self.0
    }
}

#[doc(hidden)]
pub trait TellsPollOfResult {
    fn told(self) -> Told;
}

impl<T: Serialize, E: Display> TellsPollOfResult for Outcome<Poll<Result<T, E>>> {
    fn told(self) -> Told {
        match self.0 {
            Poll::Ready(result) => Outcome(result).told(),
            Poll::Pending => Told::Later(String::new()),
        }
    }
}

#[doc(hidden)]
pub trait TellsPoll {
    fn told(self) -> Told;
}

impl<T: Serialize> TellsPoll for &Outcome<Poll<T>> {
    fn told(self) -> Told {
        match &self.0 {
            Poll::Ready(value) => written(value),
            Poll::Pending => Told::Later(String::new()),
        }
    }
}

#[doc(hidden)]
pub trait TellsValue {
    fn told(self) -> Told;
}

impl<T: Serialize> TellsValue for &Outcome<T> {
    fn told(self) -> Told {
        written(&self.0)
    }
}

fn written<T: Serialize + ?Sized>(value: &T) -> Told {
    match settings::to_value(value) {
        Ok(Value::Null) => Told::Fine(DONE.to_owned()),
        Ok(Value::String(text)) => Told::Fine(text),
        Ok(value) => Told::Fine(value.to_string()),
        Err(error) => Told::Wrong(error.to_string()),
    }
}

/// A group of tools that is ready to use: `Talk::new("…").with(RoomTools)`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a group of tools",
    label = "write one of the groups, such as `RoomTools`",
    note = "the tools of the plugin itself are its methods with `#[tool]`, and they are always in the talk"
)]
pub trait ToolGroup {
    #[doc(hidden)]
    const TOOLS: &'static [Tool<()>];

    #[doc(hidden)]
    const STOP: Option<fn()> = None;
}

type Run = fn(&mut (), &ToolGiven) -> Result<Told, String>;

thread_local! {
    static OWN: RefCell<Vec<ToolSpec>> = const { RefCell::new(Vec::new()) };
    static STOPS: RefCell<BTreeMap<&'static str, fn()>> = const { RefCell::new(BTreeMap::new()) };
    static READY: RefCell<BTreeMap<&'static str, Run>> = const { RefCell::new(BTreeMap::new()) };
}

pub(crate) fn know(own: Vec<ToolSpec>) {
    OWN.set(own);
}

pub(crate) fn own() -> Vec<ToolSpec> {
    OWN.with_borrow(Clone::clone)
}

pub(crate) fn get_ready<G: ToolGroup>() -> impl Iterator<Item = ToolSpec> {
    if let Some(stop) = G::STOP {
        STOPS.with_borrow_mut(|stops| stops.insert(G::TOOLS[0].name, stop));
    }
    READY.with_borrow_mut(|ready| ready.extend(G::TOOLS.iter().map(|tool| (tool.name, tool.run))));
    G::TOOLS.iter().map(Tool::spec)
}

pub(crate) fn run_ready(name: &str, given: &ToolGiven) -> Option<Told> {
    let run = READY.with_borrow(|ready| ready.get(name).copied())?;
    Some(run(&mut (), given).unwrap_or_else(Told::Wrong))
}

pub(crate) fn number(id: FurniId) -> String {
    numbers::follow_room();
    numbers::called(id)
}

pub(crate) fn stop_ready() {
    STOPS.with_borrow(Clone::clone).values().for_each(|stop| stop());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_method_gives_back_is_told_as_a_text() {
        assert_eq!(Outcome(4_usize).told(), Told::Fine("4".into()));
        assert_eq!(Outcome("four").told(), Told::Fine("four".into()));
        assert_eq!(Outcome(()).told(), Told::Fine("Done".into()));
        assert_eq!(Outcome(vec![1, 2]).told(), Told::Fine("[1,2]".into()));
        assert_eq!(Outcome(Ok::<_, String>(())).told(), Told::Fine("Done".into()));
        assert_eq!(Outcome(Poll::<i32>::Pending).told(), Told::Later(String::new()));
        assert_eq!(Outcome(Poll::Ready(4)).told(), Told::Fine("4".into()));
        assert_eq!(Outcome(Poll::Ready(Err::<i32, _>("no"))).told(), Told::Wrong("no".into()));
        assert_eq!(Outcome(Err::<i32, _>("there is no room")).told(), Told::Wrong("there is no room".into()));
    }

    #[test]
    fn what_is_missing_or_is_something_else_says_what_it_has_to_be() {
        let given = ToolGiven::read(r#"{"count":"many","name":"Chair"}"#).expect("an object");
        assert_eq!(given.take::<String>("name").as_deref(), Ok("Chair"));
        assert_eq!(given.take::<u8>("count"), Err("`count` has to be a whole number from 0 to 255".into()));
        assert_eq!(given.take::<u8>("other"), Err("`other` has to be a whole number from 0 to 255".into()));
        assert_eq!(given.take::<Option<u8>>("other"), Ok(None));
        assert!(ToolGiven::read("[1]").is_err() && ToolGiven::read("").is_ok());
    }

    #[test]
    fn a_schema_says_what_is_needed() {
        let fields = [
            ToolField { name: "name", help: "", schema: String::schema, is_optional: false },
            ToolField { name: "count", help: "How many", schema: <Option<u8>>::schema, is_optional: true },
        ];
        let schema = object(&fields);
        assert_eq!(schema["required"], json!(["name"]));
        assert_eq!(schema["properties"]["count"]["description"], "How many");
        assert_eq!(schema["properties"]["name"]["type"], "string");
    }
}
