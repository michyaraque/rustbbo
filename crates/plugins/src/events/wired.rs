use serde::{Deserialize, Serialize};

use crate::api::{WiredOwner, WiredValue, WiredVariable};

/// A value of the wired changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredValueChange {
    /// Whose it is.
    pub owner: WiredOwner,
    /// What it is worth now. It is none when it was taken away.
    pub now: Option<WiredValue>,
    /// What it was worth. It is none when it was not there.
    pub before: Option<WiredValue>,
}

impl WiredValueChange {
    /// The name of the variable.
    pub fn name(&self) -> &str {
        self.now.as_ref().or(self.before.as_ref()).map_or("", |value| &value.name)
    }
}

/// All the values of the room, a user or a furni, as an answer to `ask_values`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredValues {
    /// Whose they are.
    pub owner: WiredOwner,
    /// Each one of them.
    pub values: Vec<WiredValue>,
}

impl WiredValues {
    /// What a variable is worth, by its name.
    pub fn named(&self, name: &str) -> Option<i64> {
        self.values.iter().find(|value| value.name == name).map(|value| value.value)
    }
}

/// The variables of the room, as an answer to `Wired.ask_variables()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredVariables {
    /// Each one of them.
    pub variables: Vec<WiredVariable>,
}
