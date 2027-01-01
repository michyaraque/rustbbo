use std::cell::RefCell;
use std::time::Duration;

use super::Told;
use super::numbers::{called, id_of};
use crate::api::{Clock, Furniture, Holder, Users, Wired, WiredOwner};

const PATIENCE: Duration = Duration::from_millis(2500);
const SETTLING: Duration = Duration::from_millis(800);
const ROOM: &str = "room";
const OF: &str = " of ";
const ENDS: [char; 2] = ['\n', ';'];

#[derive(Debug, Clone, PartialEq)]
struct Change {
    variable: String,
    owner: WiredOwner,
    value: i32,
}

struct Work {
    given: String,
    since: Duration,
    changes: Vec<Change>,
    wrong: Vec<String>,
}

thread_local! {
    static NOW: RefCell<Option<Work>> = const { RefCell::new(None) };
}

fn owner(text: &str) -> Result<WiredOwner, String> {
    let text = text.trim();
    if text.is_empty() || text.eq_ignore_ascii_case(ROOM) {
        return Ok(WiredOwner::Room);
    }
    let furni = || id_of(text).filter(|id| Furniture.with_id(*id).is_some()).map(WiredOwner::Furni);
    let user = || Users.named(text).map(|user| WiredOwner::User(user.index));
    furni().or_else(user).ok_or_else(|| format!("`{text}` is not `room`, the id of a furni or the name of a user of the room"))
}

fn named(owner: WiredOwner) -> String {
    match owner {
        WiredOwner::Room => ROOM.to_owned(),
        WiredOwner::Furni(id) => called(id),
        WiredOwner::User(index) => Users.all().into_iter().find(|user| user.index == index).map_or_else(String::new, |user| user.name),
    }
}

fn work(given: &str, begin: impl FnOnce() -> Result<Work, String>) -> Result<Work, String> {
    NOW.take().filter(|work| work.given == given).map_or_else(begin, Ok)
}

fn wait(work: Work) -> Told {
    NOW.set(Some(work));
    Told::Later(String::new())
}

fn of_holder(holder: Holder) -> String {
    let named = |variable: &crate::api::WiredVariable| {
        if variable.has_value { variable.name.clone() } else { format!("{} (no number)", variable.name) }
    };
    Wired.variables().iter().filter(|variable| variable.holder == holder).map(named).collect::<Vec<_>>().join(", ")
}

pub(super) fn look(of: Option<String>) -> Told {
    let given = of.unwrap_or_default();
    let whose = match owner(&given) {
        Ok(whose) => whose,
        Err(why) => return Told::Wrong(why),
    };
    let begun = || {
        Wired.ask_variables();
        Wired.ask_values(whose);
        Ok(Work { given: given.clone(), since: Clock.open_for(), changes: Vec::new(), wrong: Vec::new() })
    };
    let work = match work(&given, begun) {
        Ok(work) => work,
        Err(why) => return Told::Wrong(why),
    };
    let waited = Clock.open_for().saturating_sub(work.since);
    let values = Wired.values(whose);
    let is_missing = (Wired.variables().is_empty() && waited < PATIENCE) || (values.is_empty() && waited < SETTLING);
    if is_missing {
        return wait(work);
    }
    let mut lines = Vec::new();
    for (holder, name) in [(Holder::Room, "of the room"), (Holder::Furni, "of each furni"), (Holder::User, "of each user")] {
        let variables = of_holder(holder);
        if !variables.is_empty() {
            lines.push(format!("{name}: {variables}"));
        }
    }
    if lines.is_empty() {
        return Told::Fine("the room has no variables of wired, or the player may not see them".to_owned());
    }
    let value = |value: &crate::api::WiredValue| match &value.text {
        Some(text) => format!("{}={} ({text})", value.name, value.value),
        None => format!("{}={}", value.name, value.value),
    };
    let values: Vec<String> = values.iter().map(value).collect();
    lines.push(format!("values of {}: {}", named(whose), if values.is_empty() { "none".to_owned() } else { values.join(", ") }));
    Told::Fine(lines.join("\n"))
}

fn change(line: &str) -> Result<Change, String> {
    let wrong = || format!("`{line}` is not `NAME = 5`, `NAME of f12 = 5` or `NAME of Pip = 5`");
    let (left, value) = line.rsplit_once('=').ok_or_else(wrong)?;
    let value = value.trim().parse().map_err(|_| wrong())?;
    let (variable, whose) = left.rsplit_once(OF).unwrap_or((left, ""));
    let variable = variable.trim().to_owned();
    if variable.is_empty() { Err(wrong()) } else { Ok(Change { variable, owner: owner(whose)?, value }) }
}

fn holder_of(owner: WiredOwner) -> Holder {
    match owner {
        WiredOwner::Room => Holder::Room,
        WiredOwner::User(_) => Holder::User,
        WiredOwner::Furni(_) => Holder::Furni,
    }
}

fn is_as_asked(change: &Change) -> bool {
    Wired.values(change.owner).iter().any(|known| known.name == change.variable && known.value == i64::from(change.value))
}

pub(super) fn set(changes: String) -> Told {
    let begun = || {
        if !Wired.can_edit() {
            return Err("the player may not change the wired of this room".to_owned());
        }
        Wired.ask_variables();
        Ok(Work { given: changes.clone(), since: Clock.open_for(), changes: Vec::new(), wrong: Vec::new() })
    };
    let mut work = match work(&changes, begun) {
        Ok(work) => work,
        Err(why) => return Told::Wrong(why),
    };
    let waited = Clock.open_for().saturating_sub(work.since);
    let known = Wired.variables();
    if known.is_empty() && waited < PATIENCE {
        return wait(work);
    }
    if work.changes.is_empty() {
        for line in changes.split(ENDS).map(str::trim).filter(|line| !line.is_empty()) {
            match change(line) {
                Ok(change) if known.iter().any(|one| one.name == change.variable && one.holder == holder_of(change.owner)) => {
                    Wired.set_value(change.owner, &change.variable, change.value);
                    work.changes.push(change);
                }
                Ok(change) => {
                    let names = of_holder(holder_of(change.owner));
                    work.wrong
                        .push(format!("`{line}`: there is no such variable. There is: {}", if names.is_empty() { "none" } else { &names }));
                }
                Err(why) => work.wrong.push(why),
            }
        }
        if work.changes.is_empty() {
            return Told::Wrong(work.wrong.join("\n"));
        }
        let mut owners: Vec<WiredOwner> = work.changes.iter().map(|change| change.owner).collect();
        owners.sort_unstable();
        owners.dedup();
        owners.into_iter().for_each(|owner| Wired.ask_values(owner));
        work.since = Clock.open_for();
        return wait(work);
    }
    let left: Vec<&Change> = work.changes.iter().filter(|change| !is_as_asked(change)).collect();
    if !left.is_empty() && waited < PATIENCE {
        return wait(work);
    }
    let mut lines = vec![format!("{} of {} done", work.changes.len() - left.len(), work.changes.len() + work.wrong.len())];
    lines.extend(left.iter().map(|change| format!("{} of {}: the hotel did not change it", change.variable, named(change.owner))));
    lines.extend(work.wrong.iter().cloned());
    Told::Fine(lines.join("\n"))
}

pub(super) fn stop_all() {
    NOW.set(None);
    super::boxes::stop();
}
