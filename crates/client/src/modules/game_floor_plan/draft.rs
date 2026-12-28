use super::plan::FloorPlan;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drawing {
    pub rows: Vec<Vec<Option<u8>>>,
    pub entry: Option<(i32, i32)>,
    pub entry_dir: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Room,
    Player,
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub drawing: Drawing,
    pub origin: Origin,
    pub turn: u64,
    pub occupied: Vec<(i32, i32)>,
    pub large_allowed: bool,
    pub may_save: bool,
    pub revision: u64,
}

#[derive(Debug, Default)]
pub(super) struct Publisher {
    seen: Option<(u64, i32)>,
    origin: Option<Origin>,
    turn: u64,
}

impl Publisher {
    pub fn comes_from(&mut self, origin: Origin) {
        self.origin = Some(origin);
    }

    pub fn close(&mut self) {
        (self.seen, self.origin) = (None, Some(Origin::Room));
    }

    pub fn publish(&mut self, plan: &FloorPlan, draft: &mut Option<Draft>) {
        let seen = Some((plan.revision(), plan.entry_dir()));
        if self.seen == seen {
            return;
        }
        self.seen = seen;
        let origin = self.origin.take().unwrap_or(Origin::Player);
        let drawing = plan.drawing();
        let (occupied, large_allowed, revision) = (plan.reserved_tiles(), plan.large_allowed, plan.revision());
        if let Some(known) = draft.as_mut().filter(|known| known.drawing == drawing) {
            (known.occupied, known.large_allowed, known.revision) = (occupied, large_allowed, revision);
            return;
        }
        self.turn += 1;
        *draft = Some(Draft { drawing, origin, turn: self.turn, occupied, large_allowed, may_save: false, revision });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroke_that_changes_nothing_is_not_told() {
        let (mut plan, mut publisher, mut draft) = (FloorPlan::default(), Publisher::default(), None);
        plan.load("xxx\rx00\r");
        publisher.close();
        publisher.publish(&plan, &mut draft);
        let told = |draft: &Option<Draft>| draft.as_ref().map(|draft| (draft.origin, draft.turn));
        assert_eq!(told(&draft), Some((Origin::Room, 1)));
        assert_eq!(plan.set_height_at(1, 1, 0), Ok(true));
        publisher.publish(&plan, &mut draft);
        assert_eq!(told(&draft), Some((Origin::Room, 1)));
        assert_eq!(plan.set_height_at(1, 1, 4), Ok(true));
        publisher.publish(&plan, &mut draft);
        assert_eq!(told(&draft), Some((Origin::Player, 2)));
        plan.occupied(&[(2, 1)]);
        publisher.publish(&plan, &mut draft);
        assert_eq!(told(&draft), Some((Origin::Player, 2)));
        assert_eq!(draft.as_ref().map(|draft| draft.occupied.clone()), Some(vec![(2, 1)]));
        plan.set_entry_dir(3);
        publisher.comes_from(Origin::Plugin);
        publisher.publish(&plan, &mut draft);
        assert_eq!(told(&draft), Some((Origin::Plugin, 3)));
    }
}
