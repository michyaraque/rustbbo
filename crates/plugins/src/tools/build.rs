use std::cell::RefCell;

use self::orders::Order;
use self::work::{Task, Work, Wrong};
use super::Told;
use crate::api::Room;

pub(super) use self::orders::ids;

mod orders;
mod pad;
mod paint;
mod work;

const MOST_TASKS: usize = 3000;
const MOST_KEPT: usize = 10;

struct Building {
    orders: String,
    work: Work,
    goes_back: bool,
}

thread_local! {
    static NOW: RefCell<Option<Building>> = const { RefCell::new(None) };
    static DONE: RefCell<Vec<Vec<Task>>> = const { RefCell::new(Vec::new()) };
}

fn begun(orders: String) -> Result<Building, String> {
    if !Room.can_build() {
        return Err("the player is not in a room where they can move furni".to_owned());
    }
    let (mut tasks, mut wrong, mut goes_back) = (Vec::new(), Vec::new(), false);
    for line in &orders::each(&orders) {
        match orders::order(line) {
            Ok(Order::Undo) => {
                goes_back = true;
                tasks.extend(DONE.with_borrow_mut(Vec::pop).ok_or("there is nothing to undo")?);
            }
            Ok(order) => match work::tasks(order) {
                Ok(more) if more.is_empty() => wrong.push(Wrong { what: line.clone(), why: "nothing fits there".to_owned() }),
                Ok(more) => tasks.extend(more),
                Err(why) => wrong.push(Wrong { what: line.clone(), why }),
            },
            Err(why) => wrong.push(Wrong { what: line.clone(), why }),
        }
    }
    let furni: usize = tasks.iter().map(Task::furni).sum();
    if furni > MOST_TASKS {
        return Err(format!("these are {furni} furni: {MOST_TASKS} at most each time"));
    }
    Ok(Building { orders, work: Work::new(tasks, wrong), goes_back })
}

fn keep(building: &mut Building) {
    let back = building.work.take_back();
    if back.is_empty() || building.goes_back {
        return;
    }
    DONE.with_borrow_mut(|done| {
        if done.len() >= MOST_KEPT {
            done.remove(0);
        }
        done.push(back);
    });
}

pub(super) fn run(orders: String) -> Told {
    if NOW.with_borrow(|now| now.as_ref().is_some_and(|building| building.orders != orders)) {
        return Told::Wrong("something else is being built: wait until it is finished".to_owned());
    }
    let mut building = match NOW.take().map_or_else(|| begun(orders), Ok) {
        Ok(building) => building,
        Err(why) => return Told::Wrong(why),
    };
    if !building.work.is_ready() || !building.work.step() {
        let progress = building.work.progress();
        NOW.set(Some(building));
        return Told::Later(progress);
    }
    keep(&mut building);
    let report = building.work.report();
    if building.work.has_done_nothing() { Told::Wrong(report) } else { Told::Fine(report) }
}

pub(super) fn stop() {
    if let Some(mut building) = NOW.take() {
        building.work.abandon();
        keep(&mut building);
    }
}
