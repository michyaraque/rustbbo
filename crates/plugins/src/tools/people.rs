use std::cell::RefCell;
use std::time::Duration;

use serde_json::Value;

use super::area::tile;
use super::listing::{direction, height, letters};
use super::words::with_names;
use super::{Told, ToolInput};
use crate::api::{Avatar, Clock, Expression, Me, Posture, Users};
use crate::objects::{Dance, Tile, User};

const PACE: Duration = Duration::from_millis(300);
const STILL: Duration = Duration::from_millis(1800);
const MOST_FOUND: usize = 30;
const ENDS: [char; 2] = ['\n', ';'];
const HOW: &str = "`walk 4,5`, `look E`, `dance Normal`, `effect 4`, `express Wave`, `rest Sit`, `drop` or `stop`";

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Walk(Tile),
    Look(Tile),
    Dance(Dance),
    Effect(Option<u32>),
    Express(Expression),
    Rest(Posture),
    Drop,
    Stop,
}

struct Work {
    given: String,
    steps: Vec<Step>,
    wrong: Vec<String>,
    done: usize,
    at: Option<(Tile, Duration)>,
    since: Option<Duration>,
}

thread_local! {
    static NOW: RefCell<Option<Work>> = const { RefCell::new(None) };
}

pub(super) fn look() -> String {
    let one = |user: User| {
        let spot = Avatar.spot(user.index);
        let place = spot.map(|spot| format!(" {},{}{}^{}", spot.tile.x, spot.tile.y, letters(spot.direction), height(spot.height)));
        let extra = [
            user.is_me.then(|| " the player".to_owned()),
            user.hand_item.map(|item| format!(" holds {}", item.number)),
            user.effect.map(|effect| format!(" effect {}", effect.number)),
            (user.dance != Dance::Stop).then(|| " dances".to_owned()),
        ];
        format!("{}{}{}", user.name, place.unwrap_or_default(), extra.into_iter().flatten().collect::<String>())
    };
    let users = Users.all();
    format!("users {}\n{}", users.len(), users.into_iter().map(one).collect::<Vec<_>>().join("\n"))
}

pub(super) fn find(words: String) -> String {
    let effects = Avatar.effects().into_iter().map(|effect| ("effect", effect.number, effect.name));
    let items = Avatar.hand_items().into_iter().map(|item| ("hand item", item.number, item.name));
    let found = with_names(effects.chain(items).collect(), |(_, _, name)| name, &words);
    if found.is_empty() {
        return format!("no effect or hand item is called `{words}`");
    }
    found.iter().take(MOST_FOUND).map(|(kind, number, name)| format!("{kind} {number} {name}")).collect::<Vec<_>>().join("\n")
}

fn step(line: &str) -> Result<Step, String> {
    let wrong = || format!("`{line}` is not {HOW}");
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let (rest, named) = (rest.trim(), Value::from(rest.trim()));
    let told = |why: String| format!("`{line}`: it has to be {why}");
    match verb.to_ascii_lowercase().as_str() {
        "walk" => tile(rest).map(Step::Walk).ok_or_else(wrong),
        "look" => {
            let beside = || direction(rest).zip(Me.tile()).map(|(looks, at)| looks.from(at));
            tile(rest).or_else(beside).map(Step::Look).ok_or_else(wrong)
        }
        "dance" => Dance::read(&named).map(Step::Dance).map_err(told),
        "express" => Expression::read(&named).map(Step::Express).map_err(told),
        "rest" => Posture::read(&named).map(Step::Rest).map_err(told),
        "effect" => rest.parse().map(|number| Step::Effect(Some(number))).map_err(|_| wrong()),
        "drop" => Ok(Step::Drop),
        "stop" => Ok(Step::Stop),
        _ => Err(wrong()),
    }
}

fn begin(step: &Step) {
    match *step {
        Step::Walk(tile) => Me.walk(tile),
        Step::Look(tile) => Me.look_at(tile),
        Step::Dance(dance) => Me.dance(dance),
        Step::Effect(number) => Me.use_effect(number),
        Step::Express(expression) => Me.express(expression),
        Step::Rest(posture) => Me.rest(posture),
        Step::Drop => Me.drop_hand_item(),
        Step::Stop => {
            Me.dance(Dance::Stop);
            Me.use_effect(None);
        }
    }
}

impl Work {
    fn begun(given: &str) -> Self {
        let (mut steps, mut wrong) = (Vec::new(), Vec::new());
        for line in given.split(ENDS).map(str::trim).filter(|line| !line.is_empty()) {
            match step(line) {
                Ok(step) => steps.push(step),
                Err(why) => wrong.push(why),
            }
        }
        steps.reverse();
        Self { given: given.to_owned(), steps, wrong, done: 0, at: None, since: None }
    }

    fn is_over(&mut self) -> bool {
        let now = Clock.open_for();
        let Some(step) = self.steps.last().cloned() else { return true };
        let Some(since) = self.since else {
            begin(&step);
            (self.since, self.at) = (Some(now), None);
            return false;
        };
        let is_done = match step {
            Step::Walk(to) => {
                let here = Me.tile();
                let (at, still_since) = self.at.filter(|(at, _)| Some(*at) == here).unwrap_or((here.unwrap_or(to), now));
                self.at = Some((at, still_since));
                if here != Some(to) && now.saturating_sub(still_since) >= STILL {
                    self.wrong.push(format!("the player stopped at {},{}: the way to {},{} is closed", at.x, at.y, to.x, to.y));
                    self.steps.pop();
                    self.since = None;
                    return self.steps.is_empty();
                }
                here == Some(to)
            }
            _ => now.saturating_sub(since) >= PACE,
        };
        if is_done {
            self.steps.pop();
            (self.since, self.done) = (None, self.done + 1);
        }
        self.steps.is_empty()
    }
}

pub(super) fn act(orders: String) -> Told {
    let mut work = NOW.take().filter(|work| work.given == orders).unwrap_or_else(|| Work::begun(&orders));
    if !work.is_over() {
        NOW.set(Some(work));
        return Told::Later(String::new());
    }
    let mut lines = vec![if work.done == 0 { "nothing was done:".to_owned() } else { format!("{} done", work.done) }];
    lines.append(&mut work.wrong);
    if work.done == 0 { Told::Wrong(lines.join("\n")) } else { Told::Fine(lines.join("\n")) }
}

pub(super) fn stop() {
    if let Some(work) = NOW.take()
        && matches!(work.steps.last(), Some(Step::Walk(_)))
        && let Some(here) = Me.tile()
    {
        Me.walk(here);
    }
}
