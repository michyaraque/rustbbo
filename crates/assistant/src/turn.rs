use serde_json::Value;

use crate::model::{AddressFault, Provider};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub help: String,
    pub schema: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub given: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub id: String,
    pub text: String,
    pub is_fine: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spent {
    pub fresh: u32,
    pub reused: u32,
    pub written: u32,
}

impl Spent {
    pub fn new_ones(self) -> u32 {
        self.fresh.saturating_add(self.written)
    }
}

impl std::ops::AddAssign for Spent {
    fn add_assign(&mut self, other: Self) {
        self.fresh = self.fresh.saturating_add(other.fresh);
        self.reused = self.reused.saturating_add(other.reused);
        self.written = self.written.saturating_add(other.written);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Finished,
    UsesTools,
    CutOff,
    Declined,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub by: Provider,
    pub at: String,
    pub message: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub text: String,
    pub thought: String,
    pub calls: Vec<ToolCall>,
    pub end: End,
    pub spent: Spent,
    pub kept: Kept,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Player(String),
    Model { text: String, calls: Vec<ToolCall>, kept: Option<Kept> },
    Results(Vec<ToolResult>),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Trouble {
    #[error("the address is wrong: {0}")]
    Address(#[from] AddressFault),
    #[error("the key is refused")]
    Key,
    #[error("it is asked too often or has no credit left")]
    Busy,
    #[error("there is no such model or address")]
    Missing,
    #[error("it answered with the status {status}: {why}")]
    Refused { status: u16, why: String },
    #[error("the program is not installed")]
    NotInstalled,
    #[error("the program has no account signed in")]
    SignedOut,
    #[error("it cannot be reached: {0}")]
    Unreachable(String),
    #[error("its answer cannot be read: {0}")]
    Unreadable(String),
    #[error("it declined to answer")]
    Declined,
    #[error("its answer was too long and was cut")]
    CutOff,
    #[error("it asked for the same thing again and again")]
    Stuck,
    #[error("it used too many tokens for one question")]
    TooMuch,
    #[error("it was stopped")]
    Stopped,
}
