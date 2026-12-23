use proto::messages::{FriendRequest, RespectNotification, UserNameChanged, VariableFxStatus, write_variable_fx_status};
use proto::wire::Writer;

use super::TERMINAL;
use crate::modules::client_demo::room::{DOOR, DemoRoom, Sink, UnitSpec, unit};
use crate::modules::client_demo::room_widgets::DemoRoomWidgets;

const FIRST_INDEX: i32 = 900;
const FIRST_ACCOUNT: i32 = 20_000;
const NAME: &str = "Pip";
const HELLO: &str = "hello";
const DRINK: i32 = 1;
const DANCE: i32 = 1;
const PERSON: i32 = 1;
const ALMA: (i32, i32) = (11, 4);
const RUTH: (i32, i32) = (12, 4);
const FACING: i32 = 2;
const WAVE: i32 = 1;
const HEART: i32 = 11;
const GLOW: i32 = 4;
const SEAT: &str = "/sit 0.5 1/";
const STANDING: &str = "/";
const STEPS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const POINTS: &str = "0|points";
const SOME_POINTS: i64 = 50;
const LOOKS: [&str; 2] = ["hr-893-45.hd-180-2.ch-210-66.lg-270-82.sh-290-80", "hr-831-45.hd-180-1.ch-215-66.lg-275-82.sh-295-62"];
const MOTTOS: [&str; 2] = ["Just passing by", "Another day"];

struct Person {
    index: i32,
    id: i32,
    name: String,
    at: (i32, i32),
    is_sitting: bool,
    is_dancing: bool,
    is_writing: bool,
    is_asleep: bool,
    is_holding: bool,
    looks: usize,
    respects: i32,
}

impl Person {
    fn new(index: i32, id: i32, name: &str, at: (i32, i32)) -> Self {
        Self {
            index,
            id,
            name: name.to_owned(),
            at,
            is_sitting: false,
            is_dancing: false,
            is_writing: false,
            is_asleep: false,
            is_holding: false,
            looks: 0,
            respects: 0,
        }
    }

    fn does(&self, out: &mut impl Sink, status: &str) -> Result<(), String> {
        let (x, y) = self.at;
        out.send("UserUpdate", |w| {
            w.int(1).int(self.index).int(x).int(y).str("0.0").int(FACING).int(FACING).int(0).str(status).int(0);
        })
    }
}

/// What a cue has after the name of somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    Nothing,
    /// Something more: one word alone is this and not a name.
    Something,
}

/// Those who come and go in the demo room when they are asked. Alma and Ruth are always there.
pub struct People {
    here: Vec<Person>,
    /// Those who have left, to be the same ones when they come back.
    gone: Vec<Person>,
    entered: i32,
}

impl Default for People {
    fn default() -> Self {
        Self { here: vec![Person::new(5, 3, "Ruth", RUTH), Person::new(2, 2, "Alma", ALMA)], gone: Vec::new(), entered: 0 }
    }
}

fn first_word(words: &str) -> (&str, &str) {
    words.split_once(' ').map_or((words, ""), |(first, rest)| (first, rest.trim()))
}

fn is_free(room: &DemoRoom, (x, y): (i32, i32)) -> bool {
    room.map.get(x, y) >= 0 && (x, y) != DOOR && !room.furni.iter().any(|furni| furni.covers(x, y))
}

fn free_tile(room: &DemoRoom, wanted: usize) -> (i32, i32) {
    let tiles = (0..room.map.height as i32).flat_map(|y| (0..room.map.width as i32).map(move |x| (x, y)));
    let free: Vec<_> = tiles.filter(|&at| is_free(room, at)).collect();
    free.get(wanted * free.len() / 7 % free.len().max(1)).copied().unwrap_or(DOOR)
}

impl People {
    fn find(&self, name: &str) -> Option<usize> {
        self.here.iter().position(|person| person.name.eq_ignore_ascii_case(name))
    }

    /// Who the words are about, and what is left of them. Somebody who is not there comes in first, and it is the last one who
    /// came when nobody is named.
    fn named<'w>(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &'w str, rest: Rest) -> Result<(&mut Person, &'w str), String> {
        let (first, others) = first_word(words);
        if let Some(at) = self.find(first) {
            return Ok((&mut self.here[at], others));
        }
        let is_named = !words.is_empty() && (rest == Rest::Nothing || !others.is_empty());
        if is_named || self.here.is_empty() {
            log::info!(target: TERMINAL, "{} was not in the room, so they come in first", if is_named { first } else { NAME });
            self.enter(out, room, if is_named { first } else { "" })?;
        }
        let person = self.here.last_mut().ok_or("nobody is in the room")?;
        Ok((person, if is_named { others } else { words }))
    }

    /// The player goes to another room, where only Alma and Ruth are.
    pub fn move_on(&mut self) {
        let Self { here, gone, entered } = std::mem::take(self);
        *self = Self { gone: gone.into_iter().chain(here).collect(), entered, ..Self::default() };
    }

    pub fn enter(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let name = if words.is_empty() { NAME } else { first_word(words).0 };
        if self.here.iter().any(|person| person.name.eq_ignore_ascii_case(name)) {
            self.leave(out, name)?;
        }
        self.entered += 1;
        let at = free_tile(room, self.entered as usize);
        let index = FIRST_INDEX + self.entered;
        let known = self.gone.iter().position(|person| person.name.eq_ignore_ascii_case(name)).map(|at| self.gone.remove(at));
        let person = match known {
            Some(Person { id, name, looks, respects, .. }) => Person { looks, respects, ..Person::new(index, id, &name, at) },
            None => Person::new(index, FIRST_ACCOUNT + self.entered, name, at),
        };
        out.send("Users", |w| {
            w.int(1);
            let Person { id, name, index, looks, .. } = &person;
            unit(
                w,
                UnitSpec {
                    id: *id,
                    name,
                    motto: MOTTOS[0],
                    figure: LOOKS[looks % LOOKS.len()],
                    index: *index,
                    at,
                    dir: FACING,
                    kind: PERSON,
                },
            );
            membership(w);
        })?;
        self.here.push(person);
        Ok(())
    }

    pub fn leave(&mut self, out: &mut impl Sink, words: &str) -> Result<(), String> {
        let at = if words.is_empty() { self.here.len().checked_sub(1) } else { self.find(first_word(words).0) };
        let Some(person) = at.map(|at| self.here.remove(at)) else {
            let names: Vec<&str> = self.here.iter().map(|person| person.name.as_str()).collect();
            return Err(format!("{} is not in the room. Here are {}", first_word(words).0, names.join(", ")));
        };
        let index = person.index;
        self.gone.push(person);
        out.send("UserRemove", |w| {
            w.str(&index.to_string());
        })
    }

    pub fn speak(&mut self, out: &mut impl Sink, room: &DemoRoom, voice: &str, words: &str) -> Result<(), String> {
        let (person, text) = self.named(out, room, words, Rest::Something)?;
        let text = if text.is_empty() { HELLO } else { text };
        out.send(voice, |w| {
            w.int(person.index).str(text).int(0).int(0).int(0).int(0);
        })
    }

    pub fn dance(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        person.is_dancing = !person.is_dancing;
        out.send("Dance", |w| {
            w.int(person.index).int(if person.is_dancing { DANCE } else { 0 });
        })
    }

    pub fn walk(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        let near = STEPS.map(|(dx, dy)| (person.at.0 + dx, person.at.1 + dy));
        let Some((x, y)) = near.into_iter().find(|&(x, y)| is_free(room, (x, y))) else { return Ok(()) };
        person.is_sitting = false;
        person.does(out, &format!("/mv {x},{y},0.0/"))?;
        person.at = (x, y);
        person.does(out, STANDING)
    }

    pub fn sit(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        person.is_sitting = !person.is_sitting;
        person.does(out, if person.is_sitting { SEAT } else { STANDING })
    }

    pub fn wave(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        out.send("Expression", |w| {
            w.int(person.index).int(WAVE);
        })
    }

    pub fn sign(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, sign) = self.named(out, room, words, Rest::Something)?;
        person.does(out, &format!("/sign {}/", sign.parse().unwrap_or(HEART)))
    }

    pub fn glow(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, effect) = self.named(out, room, words, Rest::Something)?;
        out.send("AvatarEffect", |w| {
            w.int(person.index).int(effect.parse().unwrap_or(GLOW)).int(0);
        })
    }

    pub fn score(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, points) = self.named(out, room, words, Rest::Something)?;
        let status = VariableFxStatus {
            status_key: POINTS.to_owned(),
            is_user_entity: true,
            entity_id: person.index,
            value: points.parse().unwrap_or(SOME_POINTS),
            ..VariableFxStatus::default()
        };
        out.send("VariableFxStatus", |w| write_variable_fx_status(w, false, &[status]))
    }

    pub fn write(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        person.is_writing = !person.is_writing;
        out.send("UserTyping", |w| {
            w.int(person.index).int(i32::from(person.is_writing));
        })
    }

    pub fn sleep(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        person.is_asleep = !person.is_asleep;
        out.send("Sleep", |w| {
            w.int(person.index).bool(person.is_asleep);
        })
    }

    pub fn hold(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        person.is_holding = !person.is_holding;
        out.send("CarryObject", |w| {
            w.int(person.index).int(if person.is_holding { DRINK } else { 0 });
        })
    }

    pub fn dress(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        person.looks += 1;
        let at = person.looks % LOOKS.len();
        out.send("UserChange", |w| {
            w.int(person.index).str(LOOKS[at]).str("M").str(MOTTOS[at]).int(0);
        })
    }

    pub fn rename(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, name) = self.named(out, room, words, Rest::Something)?;
        let name = if name.is_empty() { "Leo" } else { first_word(name).0 };
        person.name = name.to_owned();
        let change = UserNameChanged { web_id: person.id, id: person.index, new_name: name.to_owned() };
        out.send("UserNameChanged", |w| change.write(w))
    }

    pub fn respect(&mut self, out: &mut impl Sink, room: &DemoRoom, words: &str) -> Result<(), String> {
        let (person, _) = self.named(out, room, words, Rest::Nothing)?;
        person.respects += 1;
        let respect = RespectNotification { user_id: person.id, respect_total: person.respects };
        out.send("RespectNotification", |w| {
            w.int(respect.user_id).int(respect.respect_total);
        })
    }

    pub fn vote(&mut self, out: &mut impl Sink, room: &DemoRoom, widgets: &mut DemoRoomWidgets, words: &str) -> Result<(), String> {
        let id = self.named(out, room, words, Rest::Nothing)?.0.id;
        widgets.command(out, &format!(":like {id}")).map(drop)
    }

    pub fn ask_as_friend(&mut self, out: &mut impl Sink, words: &str) -> Result<(), String> {
        let name = if words.is_empty() { NAME } else { first_word(words).0 };
        self.entered += 1;
        let request =
            FriendRequest { request_id: FIRST_ACCOUNT + self.entered, requester_name: name.to_owned(), figure: LOOKS[0].to_owned() };
        out.send("NewFriendRequest", |w| request.write(w))
    }
}

pub(super) fn ring(out: &mut impl Sink, words: &str) -> Result<(), String> {
    out.send("Doorbell", |w| {
        w.str(if words.is_empty() { NAME } else { first_word(words).0 });
    })
}

fn membership(w: &mut Writer) {
    w.str("M").int(0).int(0).str("").str("").int(0).bool(false).str("").str("").int(0).int(-1).int(0);
}

impl super::Rehearsal {
    pub(super) fn free_tile(room: &DemoRoom) -> (i32, i32) {
        free_tile(room, room.furni.len())
    }
}

#[cfg(test)]
mod tests {
    use assets::gamedata::Furnidata;

    use super::*;

    #[derive(Default)]
    struct Names(Vec<String>);

    impl Sink for Names {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
            let mut bytes = Vec::new();
            body(&mut Writer::begin(&mut bytes, 0));
            self.0.push(name.to_owned());
            Ok(())
        }
    }

    #[test]
    fn somebody_who_is_not_there_comes_in_before_they_speak() {
        let (mut people, mut out, room) = (People::default(), Names::default(), DemoRoom::new(&Furnidata::default()));
        people.speak(&mut out, &room, "Chat", "Alma hi").expect("she is there");
        people.speak(&mut out, &room, "Whisper", "Nico hi").expect("they come");
        people.speak(&mut out, &room, "Chat", "hello").expect("the last one says it");
        people.dance(&mut out, &room, "Ona").expect("they come");
        assert_eq!(out.0, ["Chat", "Users", "Whisper", "Chat", "Users", "Dance"]);
        let gone = people.leave(&mut out, "Pip").expect_err("nobody is called like that");
        assert_eq!(gone, "Pip is not in the room. Here are Ruth, Alma, Nico, Ona");
    }

    #[test]
    fn whoever_comes_back_is_the_same_person() {
        let (mut people, mut out, room) = (People::default(), Names::default(), DemoRoom::new(&Furnidata::default()));
        let mut enter = |people: &mut People, name: &str| {
            people.enter(&mut out, &room, name).expect("they come");
            people.here.last().map(|person| (person.id, person.index)).expect("they are there")
        };
        let (pip, first) = enter(&mut people, "Pip");
        assert_ne!(enter(&mut people, "Leo").0, pip);
        people.leave(&mut Names::default(), "Pip").expect("they go");
        let (again, second) = enter(&mut people, "pip");
        assert!(again == pip && second != first);
        people.move_on();
        assert_eq!((enter(&mut people, "Pip").0, enter(&mut people, "Alma").0), (pip, 2));
    }
}
