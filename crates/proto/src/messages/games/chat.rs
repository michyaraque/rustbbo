use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameChatFromPlayer {
    pub user_id: i32,
    pub message: String,
}

impl GameChatFromPlayer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, message: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameChat(pub String);

impl Outgoing for GameChat {
    const NAME: &'static str = "Game2GameChat";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}
