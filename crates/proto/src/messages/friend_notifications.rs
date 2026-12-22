use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendActivity {
    RoomEvent,
    Achievement,
    Quest,
    PlayingGame,
    FinishedGame,
}

impl FriendActivity {
    fn from_wire(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::RoomEvent,
            1 => Self::Achievement,
            2 => Self::Quest,
            3 => Self::PlayingGame,
            4 => Self::FinishedGame,
            _ => return None,
        })
    }

    fn to_wire(self) -> i32 {
        match self {
            Self::RoomEvent => 0,
            Self::Achievement => 1,
            Self::Quest => 2,
            Self::PlayingGame => 3,
            Self::FinishedGame => 4,
        }
    }

    pub fn event_name(self) -> &'static str {
        match self {
            Self::RoomEvent => "room_event",
            Self::Achievement => "achievement",
            Self::Quest => "quest",
            Self::PlayingGame => "playing_game",
            Self::FinishedGame => "finished_game",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendNotification {
    pub friend_id: i32,
    pub activity: FriendActivity,
    pub message: String,
}

impl FriendNotification {
    pub fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        let friend_id = r.str()?.trim().parse().unwrap_or_default();
        let activity = FriendActivity::from_wire(r.int()?);
        let message = r.string()?;
        Ok(activity.map(|activity| Self { friend_id, activity, message }))
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.friend_id.to_string()).int(self.activity.to_wire()).str(&self.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_names_the_friend_and_the_activity() {
        let sent = FriendNotification { friend_id: 12, activity: FriendActivity::Achievement, message: "ACH_Login1".into() };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        sent.write(&mut w);
        w.str("5").int(9).str("");
        w.finish();
        let mut r = Reader::new(&out[6..]);
        assert_eq!(FriendNotification::parse(&mut r).unwrap(), Some(sent));
        assert_eq!(FriendNotification::parse(&mut r).unwrap(), None);
    }
}
