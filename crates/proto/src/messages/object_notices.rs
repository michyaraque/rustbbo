use crate::messages::{Outgoing, StuffData};
use crate::wire::{Reader, WireResult, Writer};

const WALL_CATEGORY: i32 = 1;
const FLOOR_CATEGORY: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceValue {
    pub id: i32,
    pub value: i32,
}

impl DiceValue {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, value: r.int()? })
    }

    pub fn data(&self) -> StuffData {
        StuffData { state: self.value.to_string(), ..StuffData::default() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRemoveMultiple {
    pub ids: Vec<i32>,
    pub picker_id: i32,
    pub by_invisible_furni_manager: bool,
}

impl ItemRemoveMultiple {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let ids = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { ids, picker_id: r.int()?, by_invisible_furni_manager: r.bool()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovedObject {
    Floor(i32),
    Wall(i32),
}

impl RemovedObject {
    fn to_wire(self) -> (i32, i32) {
        match self {
            Self::Floor(id) => (FLOOR_CATEGORY, id),
            Self::Wall(id) => (WALL_CATEGORY, id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectRemoveConfirm {
    pub object: RemovedObject,
    pub title: String,
    pub body: String,
}

impl ObjectRemoveConfirm {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let wall = r.int()? == WALL_CATEGORY;
        let id = r.int()?;
        let object = if wall { RemovedObject::Wall(id) } else { RemovedObject::Floor(id) };
        Ok(Self { object, title: r.string()?, body: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        let (category, id) = self.object.to_wire();
        w.int(category).int(id).str(&self.title).str(&self.body);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmedPickup(pub RemovedObject);

impl Outgoing for ConfirmedPickup {
    const NAME: &'static str = "PickupObject";
    fn write(&self, w: &mut Writer) {
        let (category, id) = self.0.to_wire();
        w.int(category).int(id).bool(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out.split_off(6)
    }

    #[test]
    fn a_dice_carries_its_value_as_state() {
        let bytes = written(|w| {
            w.int(9).int(6);
        });
        let dice = DiceValue::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!((dice.id, dice.data().state_number()), (9, 6));
    }

    #[test]
    fn several_wall_items_leave_at_once() {
        let bytes = written(|w| {
            w.int(2).int(4).int(5).int(1).bool(true);
        });
        let removed = ItemRemoveMultiple::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(removed, ItemRemoveMultiple { ids: vec![4, 5], picker_id: 1, by_invisible_furni_manager: true });
    }

    #[test]
    fn a_confirmed_pickup_names_the_same_object() {
        for object in [RemovedObject::Floor(7), RemovedObject::Wall(8)] {
            let asked = ObjectRemoveConfirm { object, title: "a.title".into(), body: "a.body".into() };
            let bytes = written(|w| asked.write(w));
            assert_eq!(ObjectRemoveConfirm::parse(&mut Reader::new(&bytes)).unwrap(), asked);
            let bytes = written(|w| ConfirmedPickup(object).write(w));
            let mut r = Reader::new(&bytes);
            let (category, id, confirmed) = (r.int().unwrap(), r.int().unwrap(), r.bool().unwrap());
            assert!(confirmed);
            assert_eq!((category == WALL_CATEGORY, id), (object == RemovedObject::Wall(8), id));
        }
    }
}
