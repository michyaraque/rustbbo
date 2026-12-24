use assets::gamedata::FurniType;
use proto::messages::NotificationDialog;

use super::Rehearsal;
use crate::modules::client_demo::room::{DemoRoom, Furni, Sink};

pub const DUCKETS: i32 = 250;
const DUCKET: i32 = 0;
const FIRST_FURNI: i32 = 1000;
const USUAL: &str = "throne";
const USUAL_AMOUNT: i32 = 50;
const EAST: i32 = 2;

pub fn number(place: usize) -> i32 {
    FIRST_FURNI + place as i32
}

pub fn amount(words: &str) -> i32 {
    words.parse().unwrap_or(USUAL_AMOUNT)
}

fn placed(words: &str) -> (&str, Option<(i32, i32)>) {
    let mut parts = words.rsplitn(3, ' ');
    let (y, x, class) = (parts.next(), parts.next(), parts.next());
    let tile = x.and_then(|x| x.parse().ok()).zip(y.and_then(|y| y.parse().ok()));
    class.zip(tile).map_or((words, None), |(class, tile)| (class, Some(tile)))
}

pub fn lose(out: &mut impl Sink, room: &mut DemoRoom) -> Result<(), String> {
    let Some(lost) = room.stock.pop() else { return Ok(()) };
    out.send("FurniListRemove", |w| {
        w.int(lost.id);
    })
}

pub fn notice(out: &mut impl Sink) -> Result<(), String> {
    let dialog = NotificationDialog {
        kind: "demo.notice".into(),
        parameters: vec![("display".into(), "BUBBLE".into()), ("message".into(), "Something has happened in the demo hotel".into())],
    };
    out.send("NotificationDialog", |w| dialog.write(w))
}

impl Rehearsal {
    fn kind(&self, class: &str) -> Result<&FurniType, String> {
        let furnidata = &self.gamedata.furnidata;
        let class = if class.is_empty() { USUAL } else { class };
        furnidata.find_floor(class).ok_or_else(|| format!("no furni of the floor is called {class}"))
    }

    pub(super) fn appear(&self, out: &mut impl Sink, room: &mut DemoRoom, words: &str) -> Result<(), String> {
        let (class, tile) = placed(words);
        let (kind, (x, y)) = (self.kind(class)?, tile.unwrap_or_else(|| Self::free_tile(room)));
        room.furni.push(Furni::of(kind, x, y, room.top(x, y), EAST, "0"));
        let last = room.furni.len() - 1;
        out.send("ObjectAdd", |w| {
            DemoRoom::object(w, last, &room.furni[last]);
            w.str("Demo");
        })
    }

    pub(super) fn give(&self, out: &mut impl Sink, room: &mut DemoRoom, class: &str) -> Result<(), String> {
        room.receive(out, self.kind(class)?, false, 1)
    }

    pub(super) fn earn_duckets(&mut self, out: &mut impl Sink, words: &str) -> Result<(), String> {
        let change = amount(words);
        self.duckets = (self.duckets + change).max(0);
        out.send("ActivityPointNotification", |w| {
            w.int(self.duckets).int(change).int(DUCKET);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_furni_can_say_its_tile() {
        assert_eq!((placed("throne"), placed("")), (("throne", None), ("", None)));
        assert_eq!((placed("throne 4 7"), placed("throne 7")), (("throne", Some((4, 7))), ("throne 7", None)));
    }
}
