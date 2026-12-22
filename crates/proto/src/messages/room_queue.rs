use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const NORMAL_QUEUE: &str = "d";
const CLUB_QUEUE: &str = "c";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueTarget {
    Spectator,
    Visitor,
    Other(i32),
}

impl QueueTarget {
    fn from_wire(v: i32) -> Self {
        match v {
            1 => Self::Spectator,
            2 => Self::Visitor,
            other => Self::Other(other),
        }
    }

    fn to_wire(self) -> i32 {
        match self {
            Self::Spectator => 1,
            Self::Visitor => 2,
            Self::Other(v) => v,
        }
    }
}

impl QueueTarget {
    pub fn other(self) -> Self {
        if self == Self::Visitor { Self::Spectator } else { Self::Visitor }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeQueue(pub QueueTarget);

impl Outgoing for ChangeQueue {
    const NAME: &'static str = "ChangeQueue";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.to_wire());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomQueue {
    pub kind: String,
    pub size: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    Club,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueuePlace {
    pub position: i32,
    pub club: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomQueueSet {
    pub name: String,
    pub target: QueueTarget,
    pub queues: Vec<RoomQueue>,
}

impl RoomQueueSet {
    fn waiting(&self, kind: &str) -> i32 {
        self.queues.iter().find(|queue| queue.kind == kind).map_or(0, |queue| queue.size)
    }

    pub fn place(&self, membership: Membership) -> QueuePlace {
        let several = self.queues.len() > 1;
        let club = several && membership == Membership::Club && self.queues.iter().any(|queue| queue.kind == CLUB_QUEUE);
        let waiting = match self.queues.first() {
            _ if club => self.waiting(CLUB_QUEUE),
            Some(only) if !several => only.size,
            _ => self.waiting(NORMAL_QUEUE),
        };
        QueuePlace { position: waiting.saturating_add(1), club }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomQueueStatus {
    pub flat_id: i32,
    pub sets: Vec<RoomQueueSet>,
}

impl RoomQueueStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let flat_id = r.int()?;
        let mut sets = Vec::new();
        for _ in 0..r.int()? {
            let (name, target) = (r.string()?, QueueTarget::from_wire(r.int()?));
            let queues = (0..r.int()?).map(|_| Ok(RoomQueue { kind: r.string()?, size: r.int()? })).collect::<WireResult<_>>()?;
            sets.push(RoomQueueSet { name, target, queues });
        }
        Ok(Self { flat_id, sets })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.flat_id).int(self.sets.len() as i32);
        for set in &self.sets {
            w.str(&set.name).int(set.target.to_wire()).int(set.queues.len() as i32);
            for queue in &set.queues {
                w.str(&queue.kind).int(queue.size);
            }
        }
    }

    pub fn active(&self) -> Option<&RoomQueueSet> {
        self.sets.first()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(kind: &str, size: i32) -> RoomQueue {
        RoomQueue { kind: kind.into(), size }
    }

    fn set(queues: Vec<RoomQueue>) -> RoomQueueSet {
        RoomQueueSet { name: "visitors".into(), target: QueueTarget::Visitor, queues }
    }

    #[test]
    fn the_first_set_is_the_active_one() {
        let watching = RoomQueueSet { name: "spectators".into(), target: QueueTarget::Spectator, queues: vec![queue("d", 1)] };
        let status = RoomQueueStatus { flat_id: 40, sets: vec![set(vec![queue("d", 4), queue("c", 2)]), watching] };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        status.write(&mut w);
        w.finish();
        let parsed = RoomQueueStatus::parse(&mut Reader::new(&out[6..])).unwrap();
        assert_eq!(parsed, status);
        assert_eq!(parsed.active().map(|active| active.target), Some(QueueTarget::Visitor));
    }

    #[test]
    fn club_members_wait_in_their_own_queue() {
        let both = set(vec![queue("d", 4), queue("c", 2)]);
        assert_eq!(both.place(Membership::Club), QueuePlace { position: 3, club: true });
        assert_eq!(both.place(Membership::None), QueuePlace { position: 5, club: false });
        assert_eq!(set(vec![queue("c", 7)]).place(Membership::None), QueuePlace { position: 8, club: false });
        assert_eq!(set(Vec::new()).place(Membership::Club), QueuePlace { position: 1, club: false });
    }
}
