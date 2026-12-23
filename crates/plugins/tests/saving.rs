//! What a plugin saves is what it reads later, in a field, as the key of a map and inside of anything else.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Debug;

use plugins::prelude::*;
use plugins::settings::{Saved, Setting};
use plugins::testing::Client;

fn again<T: Setting + Default>(value: &T) -> T {
    let mut saved = Saved::default();
    saved.put("field", value);
    let mut read = T::default();
    Saved::read(&saved.write()).take(&["field"], &mut read);
    read
}

fn is_kept<T: Setting + Default + PartialEq + Debug>(value: &T) {
    assert_eq!(again(value), *value);
}

/// Every place where a value can be, except the key of a map.
fn is_kept_everywhere<T: Setting + Clone + PartialEq + Debug>(values: impl IntoIterator<Item = T>) {
    let values: Vec<T> = values.into_iter().collect();
    for value in &values {
        is_kept(&Some(value.clone()));
        is_kept(&Some(Some(vec![Some(value.clone()), None])));
        is_kept(&BTreeMap::from([(7, value.clone())]));
        is_kept(&Some((value.clone(), 1)));
        is_kept(&Some(Ok::<_, String>(value.clone())));
    }
    is_kept(&values);
}

fn is_kept_as_key_too<T: Setting + Clone + Ord + Debug>(values: impl IntoIterator<Item = T>) {
    let values: Vec<T> = values.into_iter().collect();
    is_kept_everywhere(values.iter().cloned());
    is_kept(&values.iter().cloned().zip(0..).collect::<BTreeMap<T, u32>>());
    is_kept(&values.iter().map(|key| (Some(key.clone()), 1)).chain([(None, 2)]).collect::<BTreeMap<Option<T>, u32>>());
    is_kept(&values.iter().map(|key| ((key.clone(), 3), BTreeMap::from([(key.clone(), 1)]))).collect::<BTreeMap<(T, u8), _>>());
    is_kept(&values.into_iter().collect::<BTreeSet<T>>());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Choice)]
enum Mood {
    Calm,
    #[label("A great party")]
    Party,
}

#[saved]
#[derive(Eq, PartialOrd, Ord)]
struct Seat {
    row: Option<Option<u8>>,
    #[default((0, 0).into())]
    tile: Tile,
    day: Day,
}

#[saved]
#[derive(Eq, PartialOrd, Ord)]
struct Ticket(u32);

#[saved]
#[derive(Eq, PartialOrd, Ord)]
struct Pair(u32, String);

#[saved]
#[derive(Eq, PartialOrd, Ord)]
struct Mark;

const DAY: Day = Day { year: 2025, month: 3, day: 14 };

#[test]
fn numbers_and_texts_are_kept() {
    is_kept_as_key_too([true, false]);
    is_kept_as_key_too([0, 1, u8::MAX]);
    is_kept_as_key_too([i64::MIN, -1, i64::MAX]);
    is_kept_as_key_too([0, u64::MAX]);
    is_kept_as_key_too([i128::MIN, 0, i128::MAX]);
    is_kept_as_key_too([u128::MAX]);
    is_kept_as_key_too([usize::MIN, usize::MAX]);
    is_kept_as_key_too(['a', '"', '\u{1F600}']);
    is_kept_as_key_too(["", " ", "null", "7", "true", "{\"a\":1}", "[null]", "\"", "ñ, \\n"].map(str::to_owned));
    is_kept_as_key_too([Duration::ZERO, Duration::MAX]);
    is_kept_as_key_too([()]);
    is_kept_everywhere([0.1, -0.0, f32::MIN_POSITIVE, f32::MAX, f32::INFINITY, f32::NEG_INFINITY]);
    is_kept_everywhere([0.1, f64::MAX, f64::NEG_INFINITY]);
    assert!(again(&f32::NAN).is_nan() && again(&f64::NAN).is_nan());
}

#[test]
fn what_an_author_makes_is_kept() {
    is_kept_as_key_too([Mood::Calm, Mood::Party]);
    is_kept_as_key_too([
        Seat::default(),
        Seat { row: Some(None), tile: (4, 7).into(), day: DAY },
        Seat { row: Some(Some(2)), ..Seat::default() },
    ]);
    is_kept_as_key_too([Ticket(0), Ticket(9)]);
    is_kept_as_key_too([Pair::default(), Pair(4, "four".into())]);
    is_kept_as_key_too([Mark]);
    is_kept(&HashMap::from([((4, 7), Mood::Party), ((5, 7), Mood::Calm)]));
}

#[test]
fn the_things_of_the_client_are_kept() {
    let date = Date { year: 2025, month: 3, day: 14, weekday: Weekday::Friday, hour: 1, minute: 2, second: 3 };
    let look = Look::new("hd-180-1.ch-210-66", Gender::Female);
    let furni = FurniClass { code: "throne".into(), colors: vec![Color::RED], ..FurniClass::default() };
    is_kept_as_key_too([Day::default(), DAY]);
    is_kept_as_key_too([date]);
    is_kept_as_key_too([Tile { x: 4, y: 7 }, Tile { x: -1, y: 0 }]);
    is_kept_as_key_too([FurniId { number: 4, on_wall: true }, 4.into()]);
    is_kept_as_key_too([Color::RED, Color::BLACK]);
    is_kept_as_key_too([look.clone(), Look::default()]);
    is_kept_as_key_too([Shortcut::new(Key::F6), Shortcut::with(Modifier::Ctrl, Key::B)]);
    is_kept_everywhere([User { look, dance: Dance::Rollie, ..User::from("Pip") }]);
    is_kept_everywhere([furni]);
}

#[test]
fn the_choices_of_the_client_are_kept() {
    macro_rules! all {
        ($($choices:ident),*) => { $(is_kept_as_key_too($choices::ALL.iter().copied());)* };
    }
    all!(Again, Bubble, Dance, Direction, Gender, Incoming, Key, LookPart, Menu, Modifier, Outgoing, Page, Panel, Relationship);
    all!(RoomRights, Sound, Voice, Weekday);
}

#[plugin]
struct Counter {
    best: BTreeMap<Day, u32>,
    seats: HashMap<Tile, String>,
    #[skip]
    stored: BTreeMap<Day, u32>,
}

#[actions]
impl Counter {
    #[command("count")]
    fn count(&mut self) {
        *self.best.entry(Clock.today()).or_default() += 1;
        self.seats.insert((4, 7).into(), "Pip".into());
        assert!(Storage.save("best.json", &self.best));
    }

    #[command("load")]
    fn load(&mut self) {
        self.stored = Storage.load("best.json").unwrap_or_default();
    }
}

#[test]
fn a_table_by_days_is_still_there_when_the_client_opens_again() {
    let mut client = Client::with(Counter::default());
    client.command("count");
    client.restart();
    client.command("load");
    let Counter { best, seats, stored } = client.plugin();
    assert_eq!((best.values().sum::<u32>(), seats.len()), (1, 1));
    assert_eq!(best, stored);
}

struct Stubborn;

impl plugins::serde::Serialize for Stubborn {
    fn serialize<S: plugins::serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(plugins::serde::ser::Error::custom("it does not want to"))
    }
}

impl<'de> plugins::serde::Deserialize<'de> for Stubborn {
    fn deserialize<D: plugins::serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Ok(Self)
    }
}

#[test]
#[should_panic(expected = "`field` cannot be saved: it does not want to")]
fn what_cannot_be_written_is_never_lost_in_silence() {
    Saved::default().put("field", &Stubborn);
}
