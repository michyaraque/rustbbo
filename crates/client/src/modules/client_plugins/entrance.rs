use plugins::events::EnterRoom;
use proto::wire::Reader;

pub const ENTER: &str = "OpenFlatConnection";

#[derive(Debug, Default)]
pub struct Entrance {
    decided: Option<(i32, EnterRoom)>,
}

impl Entrance {
    pub fn decide(&mut self, room: i32, decision: EnterRoom) {
        self.decided = Some((room, decision));
    }

    pub fn decision(&mut self, body: &[u8]) -> Option<EnterRoom> {
        let room = Reader::new(body).int().ok()?;
        self.decided.take().filter(|(decided, _)| *decided == room).map(|(_, decision)| decision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_is_used_once_and_only_for_its_room() {
        let mut entrance = Entrance::default();
        entrance.decide(4, EnterRoom::new(9));
        let four = 4i32.to_be_bytes();
        assert_eq!((entrance.decision(&four), entrance.decision(&four)), (Some(EnterRoom::new(9)), None));
        entrance.decide(4, EnterRoom::new(4));
        assert_eq!(entrance.decision(&5i32.to_be_bytes()), None);
    }
}
