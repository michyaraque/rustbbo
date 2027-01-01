#![forbid(unsafe_code)]

#[cfg(not(target_family = "wasm"))]
mod claude_code;
mod compatible;
mod conversation;
mod model;
#[cfg(not(target_family = "wasm"))]
mod native;
mod send;
mod session;
mod turn;

pub use self::conversation::{Conversation, Next, Outcome, Question};
pub use self::model::{AddressFault, Key, Model, Provider};
pub use self::send::{Ability, ask, models, try_out};
pub use self::turn::{End, Entry, Kept, Spent, Tool, ToolCall, ToolResult, Trouble, Turn};
