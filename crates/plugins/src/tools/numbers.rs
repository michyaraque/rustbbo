use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::api::Room;
use crate::room::FurniId;

const MOST: usize = 20_000;
const ON_WALL: &str = "w";
const FURNI: &str = "f";

#[derive(Default)]
struct Numbers {
    room: Option<i32>,
    known: Vec<FurniId>,
    of: BTreeMap<FurniId, usize>,
}

thread_local! {
    static NUMBERS: RefCell<Numbers> = RefCell::default();
}

pub(super) fn follow_room() {
    let room = Room.info().map(|room| room.id);
    NUMBERS.with_borrow_mut(|numbers| {
        if numbers.room != room || numbers.known.len() >= MOST {
            *numbers = Numbers { room, ..Numbers::default() };
        }
    });
}

fn numbered(id: FurniId) -> usize {
    NUMBERS.with_borrow_mut(|numbers| {
        let Numbers { known, of, .. } = numbers;
        *of.entry(id).or_insert_with(|| {
            known.push(id);
            known.len()
        })
    })
}

pub(super) fn called(id: FurniId) -> String {
    format!("{FURNI}{}", numbered(id))
}

pub(super) fn in_ranges(ids: impl Iterator<Item = FurniId>) -> String {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for id in ids {
        let number = numbered(id);
        match ranges.last_mut() {
            Some((_, last)) if *last + 1 == number => *last = number,
            _ => ranges.push((number, number)),
        }
    }
    let range = |&(first, last): &(usize, usize)| match last - first {
        0 => format!("{FURNI}{first}"),
        1 => format!("{FURNI}{first},{FURNI}{last}"),
        _ => format!("{FURNI}{first}..{FURNI}{last}"),
    };
    ranges.iter().map(range).collect::<Vec<_>>().join(",")
}

pub(super) fn known(id: FurniId) -> String {
    NUMBERS.with_borrow(|numbers| numbers.of.get(&id).map_or_else(|| id.to_string(), |number| format!("{FURNI}{number}")))
}

pub(super) fn id_of(text: &str) -> Option<FurniId> {
    let text = text.strip_prefix(FURNI).unwrap_or(text);
    let (digits, on_wall) = text.strip_prefix(ON_WALL).map_or((text, false), |digits| (digits, true));
    let number: i32 = digits.parse().ok()?;
    let short = usize::try_from(number).ok().and_then(|number| number.checked_sub(1));
    let known = NUMBERS.with_borrow(|numbers| short.and_then(|at| numbers.known.get(at).copied()));
    Some(known.unwrap_or(FurniId { number, on_wall }))
}

pub(super) fn is_bare(text: &str) -> bool {
    let number = text.parse::<usize>().ok();
    number.is_some_and(|number| NUMBERS.with_borrow(|numbers| (1..=numbers.known.len()).contains(&number)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_furni_keeps_a_short_number_and_its_id_is_understood_too() {
        let (chair, lamp) = (FurniId::from(2_147_418_167), FurniId { number: 2_147_418_167, on_wall: true });
        assert_eq!((called(chair), called(lamp), called(chair)), ("f1".into(), "f2".into(), "f1".into()));
        assert_eq!((id_of("f1"), id_of("2"), id_of("fw2")), (Some(chair), Some(lamp), Some(lamp)));
        assert_eq!((id_of("2147418167"), id_of("w300")), (Some(chair), Some(FurniId { number: 300, on_wall: true })));
        assert_eq!((id_of("chair"), id_of("")), (None, None));
        assert_eq!((known(lamp), known(300.into())), ("f2".into(), "300".into()), "one that is not seen gets no number");
    }

    #[test]
    fn what_is_lent_and_what_is_owned_are_numbered_together() {
        let all = [2_147_418_112, 482_913_077, 2_147_418_119, 15, 2_147_418_140, 1_203_554_918].map(FurniId::from);
        let numbers: Vec<String> = all.iter().map(|id| called(*id)).collect();
        assert_eq!(numbers, ["f1", "f2", "f3", "f4", "f5", "f6"]);
        assert!(all.iter().zip(&numbers).all(|(id, number)| id_of(number) == Some(*id)));
    }
}
