use serde::{Deserialize, Serialize};

/// The AI has finished its answer, or could not give one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiReply {
    /// The name of the talk.
    pub talk: String,
    /// What it says.
    pub text: String,
    /// Why there is no answer, in the language of the player.
    pub failure: Option<String>,
    /// The name of the model that answered.
    pub model: String,
    /// How many tokens it has read for the first time for this answer, with its tools. A token is some letters, and it is what the player
    /// pays for.
    pub tokens_read: u32,
    /// How many it has read again, which the services that remember them charge at a small part of their price.
    pub tokens_reused: u32,
    /// How many tokens it has written for this answer, with its tools.
    pub tokens_written: u32,
}

/// The AI has used a tool.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiTool {
    /// The name of the talk.
    pub talk: String,
    /// The name of the tool, such as `count_furni`.
    pub tool: String,
    /// What the AI said it was going to do, in the language of the player. It can be empty.
    pub note: String,
    /// What it gave to the tool, as JSON.
    pub given: String,
    /// What the tool answered.
    pub answer: String,
    /// Whether it worked. If not, `answer` says why, and the AI has been told.
    pub is_fine: bool,
}
