use std::cell::RefCell;
use std::time::Duration;

use super::Told;
use super::area::Area;
use super::build::ids;
use super::numbers::{in_ranges, known};
use crate::api::{Clock, Wired, WiredBox, WiredChange, WiredField, WiredFieldValue, WiredKind};
use crate::objects::Tile;
use crate::room::FurniId;

const PATIENCE: Duration = Duration::from_secs(6);
const TOGETHER: usize = 12;
const PACE: Duration = Duration::from_millis(110);
const MOST_BOXES: usize = 300;
const MOST_NAMES: usize = 40;
const ENDS: char = '\n';
const PICKED: &str = "furni";
const PICKED_SECOND: &str = "furni2";
const NONE: &str = "none";
const SILENT: &str = "the hotel did not answer: it may not be a box of the wired";

#[derive(Debug, Clone, PartialEq)]
struct Order {
    furni: FurniId,
    changes: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Begins,
    Reads,
    Saves,
}

struct Work {
    given: String,
    left: Vec<Order>,
    stage: Stage,
    since: Duration,
    asked: Vec<FurniId>,
    last: Duration,
    before: Vec<u32>,
    told: Vec<String>,
    total: usize,
}

thread_local! {
    static NOW: RefCell<Option<Work>> = const { RefCell::new(None) };
}

fn kind(kind: WiredKind) -> &'static str {
    match kind {
        WiredKind::Trigger => "trigger",
        WiredKind::Effect => "effect",
        WiredKind::Condition => "condition",
        WiredKind::Addon => "addon",
        WiredKind::Selector => "selector",
        WiredKind::Variable => "variable",
    }
}

fn some(names: &[String]) -> String {
    let more = names.len().saturating_sub(MOST_NAMES);
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    format!("{}{more}", names[..names.len().min(MOST_NAMES)].join(", "))
}

fn field(WiredField { number, title, value }: &WiredField) -> String {
    let value = match value {
        WiredFieldValue::Choice { options, chosen } => {
            let options: Vec<String> = options.iter().enumerate().map(|(at, option)| format!("{} {option}", at + 1)).collect();
            format!("{} of: {}", chosen.map_or_else(|| NONE.to_owned(), |chosen| (chosen + 1).to_string()), some(&options))
        }
        WiredFieldValue::Marks { options } => {
            let marked: Vec<String> =
                options.iter().enumerate().filter(|(_, (_, is_on))| *is_on).map(|(at, _)| (at + 1).to_string()).collect();
            let options: Vec<String> = options.iter().enumerate().map(|(at, (option, _))| format!("{} {option}", at + 1)).collect();
            format!("{} marked of: {}", if marked.is_empty() { NONE.to_owned() } else { marked.join(",") }, some(&options))
        }
        WiredFieldValue::Number { text, least, most } => format!("{text} ({least} to {most})"),
        WiredFieldValue::Text { text, longest } => format!("\"{text}\" ({longest} letters)"),
        WiredFieldValue::Variable { name, options } => {
            format!("{} of the variables: {}", if name.is_empty() { NONE } else { name }, some(options))
        }
        WiredFieldValue::NumberOrVariable { text, options } => format!("{text} (a number or a variable: {})", some(options)),
        WiredFieldValue::Area { corners: None } => format!("{NONE} (an area, such as 2,2..5,4)"),
        WiredFieldValue::Area { corners: Some((one, other)) } => format!("{},{}..{},{} (an area)", one.x, one.y, other.x, other.y),
        WiredFieldValue::Tiles { tiles, reach } => {
            let drawn: Vec<String> = tiles.iter().map(|tile| format!("{},{}", tile.x, tile.y)).collect();
            format!("\"{}\" (tiles or areas counted from it, up to {reach} away, such as \"0,1 -1,-1..1,-1\")", drawn.join(" "))
        }
    };
    format!("[{number}] {title}: {value}")
}

fn told(found: &WiredBox) -> String {
    let picked = |ids: &[FurniId]| if ids.is_empty() { NONE.to_owned() } else { in_ranges(ids.iter().copied()) };
    let mut lines = vec![format!("{} {}, {}", known(found.furni), found.name, kind(found.kind))];
    if found.picks_furni {
        lines.push(format!("{PICKED}: {} ({} at most)", picked(&found.picked), found.most_furni));
    }
    if found.picks_twice {
        lines.push(format!("{PICKED_SECOND}: {}", picked(&found.picked_second)));
    }
    lines.extend(found.fields.iter().map(field));
    lines.join("\n")
}

fn parts(line: &str) -> Vec<String> {
    let (mut parts, mut part, mut is_quoted) = (Vec::new(), String::new(), false);
    for letter in line.chars() {
        match letter {
            '"' => is_quoted = !is_quoted,
            ' ' | '\t' if !is_quoted => parts.push(std::mem::take(&mut part)),
            _ => part.push(letter),
        }
    }
    parts.push(part);
    parts.retain(|part| !part.is_empty());
    parts
}

fn order(line: &str) -> Result<Vec<Order>, String> {
    let wrong = |part: &str| format!("`{part}` is not `furni=f30,f31`, `[5]=2` or `[6]=\"a text\"`");
    let parts = parts(line);
    let (first, rest) = parts.split_first().ok_or("there is no box")?;
    let change = |part: &String| {
        let (name, value) = part.split_once('=').ok_or_else(|| wrong(part))?;
        Ok((name.trim_matches(['[', ']']).to_lowercase(), value.to_owned()))
    };
    let changes: Vec<(String, String)> = rest.iter().map(change).collect::<Result<_, String>>()?;
    Ok(ids(first)?.into_iter().map(|furni| Order { furni, changes: changes.clone() }).collect())
}

fn option(options: &[String], wanted: &str) -> Result<u32, String> {
    let wanted = wanted.trim();
    let at = wanted.parse::<usize>().ok().and_then(|number| number.checked_sub(1)).filter(|at| *at < options.len());
    let named = || options.iter().position(|option| option.to_lowercase() == wanted.to_lowercase());
    at.or_else(named).map(|at| at as u32).ok_or_else(|| format!("`{wanted}` is not one of its {} options", options.len()))
}

fn change(found: &WiredBox, changes: &[(String, String)]) -> Result<WiredChange, String> {
    let list = |value: &str| if value.is_empty() || value.eq_ignore_ascii_case(NONE) { Ok(Vec::new()) } else { ids(value) };
    let mut all = WiredChange::new();
    for (name, value) in changes {
        if name == PICKED {
            all = all.pick(&list(value)?);
            continue;
        }
        if name == PICKED_SECOND {
            all = all.pick_second(&list(value)?);
            continue;
        }
        let number = name.parse::<u32>().ok();
        let field = found.fields.iter().find(|field| Some(field.number) == number || field.title.to_lowercase() == *name);
        let Some(WiredField { number, value: now, .. }) = field else {
            all = all.write(number.ok_or_else(|| format!("it has no field `{name}`"))?, value);
            continue;
        };
        all = match now {
            WiredFieldValue::Choice { options, .. } => {
                all.choose(*number, option(options, value).map_err(|why| format!("[{number}]: {why}"))?)
            }
            WiredFieldValue::Marks { options } => {
                let names: Vec<String> = options.iter().map(|(name, _)| name.clone()).collect();
                let wanted = value.split(',').filter(|part| !part.trim().is_empty() && !part.trim().eq_ignore_ascii_case(NONE));
                let marked: Vec<u32> = wanted.map(|part| option(&names, part)).collect::<Result<_, _>>()?;
                let changed = options.iter().enumerate().map(|(at, (_, is_on))| (at as u32, *is_on, marked.contains(&(at as u32))));
                changed.filter(|(_, before, after)| before != after).fold(all, |all, (at, _, after)| all.mark(*number, at, after))
            }
            WiredFieldValue::Area { .. } if value.eq_ignore_ascii_case(NONE) => all.area(*number, None),
            WiredFieldValue::Area { .. } => {
                let area = Area::written(value).ok_or_else(|| format!("[{number}]: `{value}` is not an area"))?;
                all.area(*number, Some((area.from, area.to)))
            }
            WiredFieldValue::Tiles { reach, .. } => {
                let reach = *reach as i32;
                let all_around = Area::between(Tile { x: -reach, y: -reach }, Tile { x: reach, y: reach });
                let parts = value.split_whitespace().filter(|part| !part.eq_ignore_ascii_case(NONE));
                let areas = parts.map(|part| {
                    let area = Area::written(part).filter(|area| all_around.covers(*area));
                    area.ok_or_else(|| format!("[{number}]: `{part}` is not a tile at {reach} or less"))
                });
                let areas: Vec<Area> = areas.collect::<Result<_, _>>()?;
                all.tiles(*number, &areas.into_iter().flat_map(Area::tiles).collect::<Vec<Tile>>())
            }
            WiredFieldValue::Variable { .. } if value.eq_ignore_ascii_case(NONE) => all.write(*number, ""),
            _ => all.write(*number, value),
        };
    }
    Ok(all)
}

impl Work {
    fn begun(given: &str, looks: bool) -> Result<Self, String> {
        if !Wired.can_edit() {
            return Err("the player may not change the wired of this room".to_owned());
        }
        let (mut left, mut told) = (Vec::new(), Vec::new());
        for line in given.split(ENDS).map(str::trim).filter(|line| !line.is_empty()) {
            let found = if looks {
                ids(line).map(|ids| ids.into_iter().map(|furni| Order { furni, changes: Vec::new() }).collect())
            } else {
                order(line)
            };
            match found {
                Ok(orders) => left.extend::<Vec<Order>>(orders),
                Err(why) => told.push(why),
            }
        }
        if left.len() > MOST_BOXES {
            return Err(format!("these are {} boxes: {MOST_BOXES} at most each time", left.len()));
        }
        left.reverse();
        let total = left.len();
        Ok(Self {
            given: given.to_owned(),
            left,
            stage: Stage::Begins,
            since: Duration::ZERO,
            asked: Vec::new(),
            last: Duration::ZERO,
            before: Vec::new(),
            told,
            total,
        })
    }

    fn next(&mut self, line: String) {
        self.told.push(line);
        if let Some(done) = self.left.pop().filter(|done| !done.changes.is_empty()) {
            self.asked.retain(|furni| *furni != done.furni);
        }
        self.stage = Stage::Begins;
    }

    fn ask_ahead(&mut self, now: Duration) {
        let is_first = self.asked.is_empty();
        let waiting = self.left.iter().filter(|order| self.asked.contains(&order.furni)).count();
        let many = if is_first { TOGETHER } else { usize::from(waiting < TOGETHER && now.saturating_sub(self.last) >= PACE) };
        let next: Vec<FurniId> =
            self.left.iter().rev().map(|order| order.furni).filter(|furni| !self.asked.contains(furni)).take(many).collect();
        for furni in next {
            Wired.ask_box(furni);
            self.asked.push(furni);
            self.last = now;
        }
    }

    fn step(&mut self) -> bool {
        let Some(Order { furni, changes }) = self.left.last().cloned() else { return true };
        let (now, name) = (Clock.open_for(), known(furni));
        if changes.is_empty() {
            self.ask_ahead(now);
        }
        if self.stage == Stage::Begins {
            if !self.asked.contains(&furni) {
                Wired.ask_box(furni);
                self.asked.push(furni);
            }
            (self.stage, self.since) = (Stage::Reads, now);
            return false;
        }
        let Some(answer) = Wired.box_of(furni) else {
            if now.saturating_sub(self.since) >= PATIENCE {
                self.next(format!("{name}: {SILENT}"));
            }
            return self.left.is_empty();
        };
        let was_reading = changes.is_empty();
        match (answer.problem, answer.found) {
            (Some(why), _) => self.next(format!("{name} not saved: {why}")),
            (None, None) => self.next(format!("{name}: {SILENT}")),
            (None, Some(found)) if changes.is_empty() => self.next(told(&found)),
            (None, Some(found)) if self.stage == Stage::Saves => {
                let numbers: Vec<u32> = found.fields.iter().map(|field| field.number).collect();
                let is_same = numbers == self.before;
                let warned = answer.warning.map(|warning| format!(". The hotel warns: {warning}")).unwrap_or_default();
                self.next(if is_same {
                    format!("{name} saved{warned}")
                } else {
                    format!("saved{warned}, and now it has other fields:\n{}", told(&found))
                });
            }
            (None, Some(found)) => match change(&found, &changes) {
                Ok(change) => {
                    self.before = found.fields.iter().map(|field| field.number).collect();
                    Wired.set_up(furni, &change);
                    (self.stage, self.since) = (Stage::Saves, now);
                }
                Err(why) => self.next(format!("{name} not saved: {why}")),
            },
        }
        if was_reading && !self.left.is_empty() { self.step() } else { self.left.is_empty() }
    }
}

fn run(given: &str, looks: bool) -> Told {
    let known = NOW.take().filter(|work| work.given == given);
    let mut work = match known.map_or_else(|| Work::begun(given, looks), Ok) {
        Ok(work) => work,
        Err(why) => return Told::Wrong(why),
    };
    if !work.step() {
        let progress = format!("{}/{}", work.total - work.left.len(), work.total);
        NOW.set(Some(work));
        return Told::Later(progress);
    }
    if work.told.is_empty() { Told::Wrong("there is no box".to_owned()) } else { Told::Fine(work.told.join("\n")) }
}

pub(super) fn look(boxes: String) -> Told {
    run(&boxes, true)
}

pub(super) fn set(changes: String) -> Told {
    run(&changes, false)
}

pub(super) fn stop() {
    NOW.set(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_has_its_box_its_furni_and_its_fields() {
        let found = order(r#"1000 furni=1001,1002 [5]=2 6="hello you""#).expect("an order");
        let changes = [("furni", "1001,1002"), ("5", "2"), ("6", "hello you")].map(|(name, value)| (name.to_owned(), value.to_owned()));
        assert_eq!(found, [Order { furni: 1000.into(), changes: changes.to_vec() }]);
        assert!(order("1000 lever").is_err() && order("lever [5]=1").is_err());
    }

    #[test]
    fn options_are_chosen_by_their_number_or_their_name() {
        let options = ["On".to_owned(), "Off".to_owned()];
        assert_eq!((option(&options, "2"), option(&options, "on")), (Ok(1), Ok(0)));
        assert!(option(&options, "3").is_err() && option(&options, "0").is_err());
    }
}
