use super::super::area::Area;
use super::super::listing::direction;
use super::super::numbers::{id_of, is_bare};
use crate::color::Color;
use crate::room::{Direction, FurniId};

const HIGHEST: f32 = 80.0;
const UNDO: &str = "undo";
const NO_CHANGE: &str = "it does not say what changes";
const ALL: &str = "all ";
const PLACEHOLDER: &str = "CODE";
const OPTIONS: [char; 3] = ['^', '#', '='];
const NO_CODE: &str = "the code of the furni is missing: write it in the place of CODE";
const SEEN_AT: char = '@';
const PAINTED: char = '=';
const ON_WALL: char = 'w';
const LETTER: &str = "f";
const TO: &str = "..";
const MOST_TOGETHER: u32 = 1000;
const SIGNS: [char; 2] = ['+', '-'];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Wish {
    pub area: Option<Area>,
    pub direction: Option<Direction>,
    pub height: Option<f32>,
    pub state: Option<i32>,
    pub color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Which {
    pub name: String,
    pub color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Order {
    Change(Vec<FurniId>, Wish),
    Place(String, Wish),
    PickUp(Vec<FurniId>),
    ChangeAll(Which, Wish),
    PickUpAll(Which, Option<Area>),
    Undo,
}

fn apart(line: &str) -> String {
    let mut spaced = String::with_capacity(line.len());
    for (at, word) in line.split(' ').enumerate() {
        if at > 0 {
            spaced.push(' ');
        }
        let is_glued = word.trim_start_matches(LETTER).starts_with(|letter: char| letter.is_ascii_digit() || letter == ON_WALL);
        let (mut before, mut is_tile) = (' ', false);
        for letter in word.chars() {
            let begins = OPTIONS.contains(&letter) || (is_tile && letter.is_ascii_alphabetic() && before.is_ascii_digit());
            if is_glued && letter == SEEN_AT {
                spaced.push(' ');
                is_tile = true;
            } else {
                if is_glued && begins && before != ' ' && !OPTIONS.contains(&before) {
                    spaced.push(' ');
                }
                spaced.push(letter);
            }
            before = letter;
        }
    }
    spaced
}

pub(super) fn each(text: &str) -> Vec<String> {
    let text = text.replace("\\n", "\n").replace('\\', "");
    let mut orders = Vec::new();
    for line in text.split(['\n', ';']) {
        let mut order = String::new();
        for word in apart(line).split_whitespace() {
            let has_changes = order.rsplit(' ').next().is_some_and(is_option);
            let is_id = has_changes
                && word.trim_start_matches(LETTER).starts_with(|first: char| first.is_ascii_digit())
                && word.bytes().all(|letter| letter.is_ascii_digit() || matches!(letter, b'.' | b'f'));
            let is_in_a_name = order.matches('"').count() % 2 == 1;
            if (is_id || word.starts_with(SIGNS)) && !is_in_a_name && !order.is_empty() && !order.ends_with([',', '-', '+']) {
                orders.push(std::mem::take(&mut order));
            }
            if !order.is_empty() {
                order.push(' ');
            }
            match word.split_once(',').filter(|_| word.starts_with(OPTIONS) && !is_in_a_name) {
                Some((option, next)) => {
                    order.push_str(option);
                    orders.push(std::mem::replace(&mut order, next.to_owned()));
                }
                None => match word.strip_suffix(',').filter(|word| !is_in_a_name && is_option(word)) {
                    Some(last) => {
                        order.push_str(last);
                        orders.push(std::mem::take(&mut order));
                    }
                    None => order.push_str(word),
                },
            }
        }
        orders.push(order);
    }
    orders.retain(|order| !order.is_empty());
    orders
}

pub(in crate::tools) fn ids(text: &str) -> Result<Vec<FurniId>, String> {
    let mut all = Vec::new();
    if text.contains(',') && text.split(',').any(|part| is_bare(part.trim())) {
        return Err(format!("`{text}` can be a tile: write the letter of each furni, such as `f12,f15`"));
    }
    for part in text.split(',').map(str::trim).filter(|part| !part.is_empty()) {
        let id = |text: &str| id_of(text.trim()).ok_or_else(|| format!("`{part}` is not the id of a furni"));
        let letter = if part.starts_with(LETTER) { LETTER } else { "" };
        let number = |text: &str| text.trim().trim_start_matches(LETTER).parse::<u32>().ok();
        match part.split_once(TO).and_then(|(first, last)| Some((number(first)?, number(last)?))) {
            Some((first, last)) if last >= first && last - first < MOST_TOGETHER => {
                for number in first..=last {
                    all.push(id(&format!("{letter}{number}"))?);
                }
            }
            _ => all.push(id(part)?),
        }
    }
    Ok(all)
}

fn color_of(text: &str) -> Result<Color, String> {
    Color::named(text).ok_or_else(|| format!("`={text}` is not a colour, such as =red or =#ff8000"))
}

fn which(code: &str, words: &mut Vec<&str>) -> Result<Which, String> {
    if let Some((name, color)) = code.rsplit_once(PAINTED) {
        return Ok(Which { name: name.to_owned(), color: Some(color_of(color)?) });
    }
    let is_color = |word: &&str| word.starts_with(PAINTED);
    let color = match words.iter().position(is_color) {
        Some(first) if words.iter().filter(|word| is_color(word)).count() > 1 => Some(color_of(&words.remove(first)[1..])?),
        _ => None,
    };
    Ok(Which { name: code.to_owned(), color })
}

fn wish<'w>(words: impl Iterator<Item = &'w str>) -> Result<Wish, String> {
    let mut wish = Wish::default();
    for word in words {
        let wrong = |what: &str| format!("`{word}` is not {what}");
        if let Some(height) = word.strip_prefix('^') {
            let height = height.parse().ok().filter(|height| (0.0..=HIGHEST).contains(height));
            wish.height = Some(height.ok_or_else(|| wrong("a height from 0 to 80"))?);
        } else if let Some(state) = word.strip_prefix('#') {
            wish.state = Some(state.parse().map_err(|_| wrong("a state: it is a number, and a colour has = before"))?);
        } else if let Some(color) = word.strip_prefix('=') {
            wish.color = Some(color_of(color)?);
        } else if let Some(looks) = direction(word) {
            wish.direction = Some(looks);
        } else {
            wish.area = Some(Area::written(word).ok_or_else(|| wrong("a tile, a direction, a ^height, a #state or a =colour"))?);
        }
    }
    Ok(wish)
}

fn named(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let text = text.strip_prefix(PLACEHOLDER).filter(|rest| rest.starts_with(' ')).map_or(text, str::trim_start);
    if let Some((name, rest)) = text.strip_prefix('"').and_then(|name| name.split_once('"')) {
        return Some((name.to_owned(), rest));
    }
    let mut end = 0;
    for word in text.split_whitespace() {
        let at = word.as_ptr() as usize - text.as_ptr() as usize;
        if is_option(word) {
            break;
        }
        end = at + word.len();
    }
    (end > 0).then(|| (text[..end].split_whitespace().collect::<Vec<_>>().join(" "), &text[end..]))
}

fn is_option(word: &str) -> bool {
    word.starts_with(OPTIONS) || direction(word).is_some() || Area::written(word).is_some()
}

pub(super) fn order(line: &str) -> Result<Order, String> {
    let line = line.trim();
    if line.eq_ignore_ascii_case(UNDO) {
        return Ok(Order::Undo);
    }
    if let Some(rest) = line.strip_prefix(ALL) {
        let (code, rest) = named(rest).ok_or(NO_CODE)?;
        if ids(&code).is_ok() {
            return order(&format!("{code}{rest}"));
        }
        let mut words: Vec<&str> = rest.split_whitespace().collect();
        let which = which(&code, &mut words)?;
        let wish = wish(words.into_iter())?;
        let changes = Wish { area: None, ..wish };
        return if changes == Wish::default() { Err(NO_CHANGE.to_owned()) } else { Ok(Order::ChangeAll(which, wish)) };
    }
    if let Some((code, rest)) = line.strip_prefix('-').and_then(|line| line.trim_start().strip_prefix(ALL)).and_then(named) {
        let which = which(&code, &mut Vec::new())?;
        let wish = wish(rest.split_whitespace())?;
        return Ok(Order::PickUpAll(Which { color: which.color.or(wish.color), ..which }, wish.area));
    }
    if let Some(picked) = line.strip_prefix('-') {
        return ids(&picked.split_whitespace().collect::<String>().replace(",-", ",")).map(Order::PickUp);
    }
    if let Some(placed) = line.strip_prefix('+') {
        let (code, rest) = named(placed).ok_or(NO_CODE)?;
        let wish = wish(rest.split_whitespace())?;
        if let (Ok(ids), Some(_)) = (ids(&code), wish.area) {
            return Ok(Order::Change(ids, wish));
        }
        return if wish.area.is_some() { Ok(Order::Place(code, wish)) } else { Err("the tile is missing".to_owned()) };
    }
    let mut words = line.split_whitespace();
    let ids = ids(words.next().unwrap_or_default())?;
    let wish = wish(words)?;
    match wish.area {
        _ if wish == Wish::default() => Err(NO_CHANGE.to_owned()),
        Some(area) if area.from != area.to || ids.len() > 1 => Err("each furni goes to a tile of its own".to_owned()),
        _ => Ok(Order::Change(ids, wish)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::Tile;

    fn named_only(name: &str) -> Which {
        Which { name: name.to_owned(), color: None }
    }

    #[test]
    fn the_first_of_two_colours_chooses_and_the_second_paints() {
        let (blue, red) = (Color::named("blue"), Color::named("red"));
        let which = |name: &str| Which { name: name.to_owned(), color: blue };
        let painted = |area: Option<&str>| Wish { area: area.and_then(Area::written), color: red, ..Wish::default() };
        assert_eq!(order("all *=blue 2,2..5,4 =red"), Ok(Order::ChangeAll(which("*"), painted(Some("2,2..5,4")))));
        assert_eq!(order("all \"A block\" =blue =red"), Ok(Order::ChangeAll(which("A block"), painted(None))));
        assert_eq!(order("all * =red"), Ok(Order::ChangeAll(named_only("*"), painted(None))));
        for line in ["-all *=blue", "-all * =blue"] {
            assert_eq!(order(line), Ok(Order::PickUpAll(which("*"), None)), "{line}");
        }
        assert!(order("all *=blue").is_err() && order("all *=nothing =red").is_err());
        assert_eq!(each("all *=blue 2,2 =red, f3 =blue"), ["all *=blue 2,2 =red", "f3 =blue"]);
    }

    #[test]
    fn an_order_says_only_what_changes() {
        let Ok(Order::Change(ids, wish)) = order("1000 6,4 E ^1.5 #2 =#ff0000") else { panic!("an order") };
        assert_eq!((ids, wish.area.map(|area| area.from)), (vec![1000.into()], Some(Tile { x: 6, y: 4 })));
        assert_eq!((wish.direction, wish.height, wish.state), (Some(Direction::East), Some(1.5), Some(2)));
        assert_eq!(wish.color, Color::named("red").map(|_| Color::named("#ff0000").expect("a code")));
        assert_eq!(
            order("1000,w12 #1"),
            Ok(Order::Change(vec![1000.into(), FurniId { number: 12, on_wall: true }], Wish { state: Some(1), ..Wish::default() }))
        );
    }

    #[test]
    fn placing_and_picking_up_have_their_signs() {
        let area = Area::written("1,1..3,1");
        assert_eq!(order("+chair*2 1,1..3,1"), Ok(Order::Place("chair*2".into(), Wish { area, ..Wish::default() })));
        let Ok(Order::Place(name, _)) = order("+ \"Silla de playa\" 1,1 E") else { panic!("an order") };
        assert_eq!(name, "Silla de playa");
        for line in ["-1000,1001", "- 1000, 1001", "-1000,-1001"] {
            assert_eq!(order(line), Ok(Order::PickUp(vec![1000.into(), 1001.into()])), "{line}");
        }
        assert_eq!(order(" Undo "), Ok(Order::Undo));
        assert_eq!(order("-all chair 1,1..3,1"), Ok(Order::PickUpAll(named_only("chair"), area)));
        let painted = Wish { area, state: Some(1), ..Wish::default() };
        assert_eq!(order("all \"A chair\" 1,1..3,1 #1"), Ok(Order::ChangeAll(named_only("A chair"), painted)));
        assert!(order("all chair 1,1..3,1").is_err());
    }

    #[test]
    fn orders_are_told_apart_as_models_write_them() {
        assert_eq!(each("1000 6,4\\n+rug 1,1; -1001"), ["1000 6,4", "+rug 1,1", "-1001"]);
        assert_eq!(each("-1000, -1001 +\\\"A chair\\\" 0,1 S +rug 2,2"), ["-1000, -1001", "+\"A chair\" 0,1 S", "+rug 2,2"]);
        assert_eq!(each("1000 ^2,1001 E, 1002 #1"), ["1000 ^2", "1001 E", "1002 #1"]);
        assert_eq!(each("+rug 0,0 S, +\"A rug\" 11,0, 1000 2,2"), ["+rug 0,0 S", "+\"A rug\" 11,0", "1000 2,2"]);
        assert_eq!(each("1000=red, 1001#1,1002^2"), ["1000 =red", "1001 #1", "1002 ^2"]);
        assert_eq!(each("1000@6,4SE^2#1=#ff0000\nw12#1"), ["1000 6,4 SE ^2 #1 =#ff0000", "w12 #1"]);
        assert_eq!(each("f1@6,4SE^2 f2#1,f3=red"), ["f1 6,4 SE ^2", "f2 #1", "f3 =red"]);
        assert_eq!(order("-f1000..f1002"), order("-1000,1001,1002"));
        assert_eq!(order("all 1000 #1"), order("1000 #1"));
        assert_eq!(order("-1000..1002,1005"), Ok(Order::PickUp([1000, 1001, 1002, 1005].map(FurniId::from).to_vec())));
        assert_eq!(each("1000 #1 1001..1003 #2"), ["1000 #1", "1001..1003 #2"]);
        assert_eq!(each("+CODE 1011 0,0 S 1012 1,1"), ["+CODE 1011 0,0 S", "1012 1,1"]);
        assert!(matches!(order("+CODE 1011 0,0 S"), Ok(Order::Change(ids, _)) if ids == [1011.into()]));
        assert!(order("all CODE =red").is_err_and(|why| why.contains("in the place of CODE")));
        assert_eq!(each("1000 ^2 1000 E +\"Chair 2\" 1,1"), ["1000 ^2", "1000 E", "+\"Chair 2\" 1,1"]);
        let name = |line: &str| if let Ok(Order::Place(name, _)) = order(line) { name } else { panic!("{line}") };
        assert_eq!(
            (name("+CODE rug 2,2"), name("+Chair of a beach 2,2 S"), name("+rug 2,2")),
            ("rug".into(), "Chair of a beach".into(), "rug".into())
        );
        assert!(matches!(order("+1000 6,4"), Ok(Order::Change(ids, _)) if ids == [1000.into()]), "it is already in the room");
    }

    #[test]
    fn what_is_wrong_is_told() {
        for (line, why) in [
            ("1000", "what changes"),
            ("1000,1001 4,4", "a tile of its own"),
            ("1000 up", "`up` is not"),
            ("1000 ^99", "from 0 to 80"),
            ("1000 #ff0000", "has = before"),
            ("+chair", "the tile is missing"),
            ("sofa 4,4", "`sofa` is not the id"),
        ] {
            let told = order(line).expect_err(line);
            assert!(told.contains(why), "{line}: {told}");
        }
    }
}
