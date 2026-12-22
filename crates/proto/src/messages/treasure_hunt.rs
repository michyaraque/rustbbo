use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreasureHuntProgress {
    pub hunt: String,
    pub done: i32,
    pub total: i32,
    pub completed: bool,
}

impl TreasureHuntProgress {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { hunt: r.string()?, done: r.int()?, total: r.int()?, completed: r.bool()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreasureHuntRefusal {
    pub hunt: String,
    pub level: i32,
    pub paying_level: i32,
}

impl TreasureHuntRefusal {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { hunt: r.string()?, level: r.int()?, paying_level: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreasureHuntWinner {
    pub hunt: String,
    pub user_id: i32,
    pub name: String,
    pub figure: String,
    pub gender: String,
}

impl TreasureHuntWinner {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { hunt: r.string()?, user_id: r.int()?, name: r.string()?, figure: r.string()?, gender: r.string()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Writer;

    #[test]
    fn hunts_are_read_field_by_field() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.str("maze").int(2).int(5).bool(false).str("maze").int(3).int(1).str("maze").int(9).str("Tester").str("hd-1-2").str("F");
        w.finish();
        let mut r = Reader::new(&out[6..]);
        let progress = TreasureHuntProgress::parse(&mut r).unwrap();
        assert_eq!(progress, TreasureHuntProgress { hunt: "maze".into(), done: 2, total: 5, completed: false });
        let refusal = TreasureHuntRefusal::parse(&mut r).unwrap();
        assert_eq!((refusal.level, refusal.paying_level), (3, 1));
        let winner = TreasureHuntWinner::parse(&mut r).unwrap();
        assert_eq!((winner.user_id, &*winner.name, &*winner.figure, &*winner.gender), (9, "Tester", "hd-1-2", "F"));
    }
}
