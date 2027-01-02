//! What the client and a plugin say to each other.

use serde::{Deserialize, Serialize};

use crate::actions::{Action, Argument, Missing, Offer, Replies};
use crate::events::{Event, EventKind, Happening};
use crate::overlay::Mark;
use crate::packets::PacketName;
use crate::tools::Told;
use crate::ui::{Touch, Widget};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Input<E = Event> {
    Describe,
    Start { settings: Option<String> },
    Hear(E),
    Wake { number: u32 },
    Act { action: u32, given: Argument, replies: Replies },
    View { action: u32, given: Argument, touch: Option<Touch> },
    Offer { action: u32, place: u32, given: Argument },
    Overlay { action: u32 },
    Save,
    Tool { name: String, given: String },
    StopTool,
}

impl<E: Happening> Input<E> {
    /// Runs an action that has not asked the user anything yet.
    pub fn act(action: u32, given: Argument) -> Self {
        Self::Act { action, given, replies: Replies::default() }
    }

    /// The method of the plugin it runs, to say where something went wrong.
    pub fn method(&self, actions: &[Action]) -> String {
        let action = |index: &u32| actions.get(*index as usize).map_or_else(String::new, |action| format!("`{}`", action.name));
        match self {
            Self::Hear(event) => format!("`{}`", event.kind().name()),
            Self::Act { action: index, .. }
            | Self::View { action: index, .. }
            | Self::Offer { action: index, .. }
            | Self::Overlay { action: index } => action(index),
            Self::Wake { .. } => "what `Clock` runs later".to_owned(),
            Self::Tool { name, .. } => format!("`{name}`"),
            Self::StopTool => "a tool that is stopped".to_owned(),
            Self::Describe | Self::Start { .. } | Self::Save => "its settings".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Output<E = Event> {
    Description(Description),
    Done,
    Heard(E),
    Missing(Missing),
    /// The action asks the user to write something before it runs.
    Unanswered,
    /// The action asks the user whether they are sure before it runs.
    Unconfirmed,
    View(Vec<Widget>),
    Offer(Offer),
    Overlay(Vec<Mark>),
    Saved(String),
    Told(Told),
    Tools(Description, Vec<crate::tools::ToolSpec>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Description {
    pub heard: Vec<EventKind>,
    pub packets: Vec<PacketName>,
    pub actions: Vec<Action>,
}
