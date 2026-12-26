//! What a plugin gave to `Clock.after` or to a `Timer`, until its time comes.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use crate::api::{Again, Clock};
use crate::program::Part;

const SECOND: Duration = Duration::from_secs(1);

const TICK: u32 = 0;

enum Then<P> {
    Once(Box<dyn FnOnce(&mut P)>),
    Always(Rc<dyn Fn(&mut P)>),
}

/// What a plugin or one of its parts is waiting for.
#[doc(hidden)]
pub struct Waiting<P>(BTreeMap<u32, Then<P>>);

impl<P> Default for Waiting<P> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

#[derive(Debug, Clone, Copy)]
enum End {
    At(Duration),
    /// It is paused with this much left.
    In(Duration),
}

#[derive(Debug, Clone, Copy)]
struct Wait {
    whole: Duration,
    end: End,
    again: Again,
    /// How it is asked for. Only what begins with `automate` names that call, which needs a permission.
    begin: fn(u32, Duration),
    /// Whether the client only wakes it once, for what was left when it went on, and its period has to begin after that.
    is_resumed: bool,
}

thread_local! {
    static LAST: Cell<u32> = const { Cell::new(TICK) };
    static WAITS: RefCell<BTreeMap<u32, Wait>> = const { RefCell::new(BTreeMap::new()) };
    static NEXT_TICK: Cell<Option<Duration>> = const { Cell::new(None) };
}

fn wait_of(number: u32) -> Option<Wait> {
    WAITS.with_borrow(|waits| waits.get(&number).copied())
}

fn change(number: u32, wait: Wait) {
    WAITS.with_borrow_mut(|waits| waits.insert(number, wait));
}

fn stopped<P: Part>() -> Vec<Then<P>> {
    P::waiting().with_borrow_mut(|Waiting(waiting)| {
        let is_over = |number: &u32| !is_waiting(*number);
        let over: Vec<u32> = waiting.keys().copied().filter(is_over).collect();
        over.iter().filter_map(|number| waiting.remove(number)).collect()
    })
}

/// Runs what was waiting for its time in this plugin or part. It says whether it was here.
#[doc(hidden)]
pub fn wake<P: Part>(plugin: &mut P, number: u32) -> bool {
    drop(stopped::<P>());
    let then = P::waiting().with_borrow_mut(|Waiting(waiting)| match waiting.get(&number) {
        Some(Then::Always(then)) => Some(Then::Always(Rc::clone(then))),
        Some(Then::Once(_)) => waiting.remove(&number),
        None => None,
    });
    match then {
        Some(Then::Once(then)) => {
            WAITS.with_borrow_mut(|waits| waits.remove(&number));
            then(plugin);
        }
        Some(Then::Always(then)) => {
            begin_again(number);
            then(plugin);
        }
        None => return false,
    }
    true
}

fn begin_again(number: u32) {
    let Some(wait) = wait_of(number) else { return };
    if wait.is_resumed {
        (wait.begin)(number, wait.whole);
    }
    change(number, Wait { end: End::At(Clock.open_for() + wait.whole), is_resumed: false, ..wait });
}

pub(crate) fn tick(number: u32) {
    if number == TICK {
        NEXT_TICK.set(None);
    }
}

fn keep<P: Part>(whole: Duration, again: Again, begin: fn(u32, Duration), then: Then<P>) -> u32 {
    let number = LAST.get().checked_add(1).unwrap_or(TICK + 1);
    LAST.set(number);
    P::waiting().with_borrow_mut(|Waiting(waiting)| waiting.insert(number, then));
    change(number, Wait { whole, end: End::At(Clock.open_for() + whole), again, begin, is_resumed: false });
    begin(number, whole);
    number
}

pub(crate) fn after<P: Part>(wait: Duration, then: impl FnOnce(&mut P) + 'static) -> u32 {
    keep(wait, Again::Once, |number, wait| Clock.wake(number, wait, Again::Once), Then::Once(Box::new(then)))
}

pub(crate) fn every<P: Part>(period: Duration, then: impl Fn(&mut P) + 'static) -> u32 {
    keep(period, Again::Always, |number, period| Clock.wake(number, period, Again::Always), Then::Always(Rc::new(then)))
}

pub(crate) fn automate<P: Part>(period: Duration, then: impl Fn(&mut P) + 'static) -> u32 {
    keep(period, Again::Always, |number, period| Clock.automate(number, period), Then::Always(Rc::new(then)))
}

pub(crate) fn forget(number: u32) {
    if WAITS.with_borrow_mut(|waits| waits.remove(&number)).is_some() {
        Clock.forget(number);
    }
}

pub(crate) fn pause(number: u32) {
    let Some(wait @ Wait { end: End::At(end), .. }) = wait_of(number) else { return };
    change(number, Wait { end: End::In(end.saturating_sub(Clock.open_for())), ..wait });
    Clock.forget(number);
}

pub(crate) fn go_on(number: u32) {
    let Some(wait @ Wait { end: End::In(left), .. }) = wait_of(number) else { return };
    let is_resumed = matches!(wait.again, Again::Always);
    change(number, Wait { end: End::At(Clock.open_for() + left), is_resumed, ..wait });
    Clock.wake(number, left, Again::Once);
}

pub(crate) fn is_waiting(number: u32) -> bool {
    wait_of(number).is_some()
}

pub(crate) fn is_running(number: u32) -> bool {
    matches!(wait_of(number), Some(Wait { end: End::At(_), .. }))
}

pub(crate) fn left(number: u32) -> Duration {
    match wait_of(number).map(|wait| wait.end) {
        Some(End::At(end)) => {
            let now = Clock.open_for();
            let left = end.saturating_sub(now);
            tick_with(left, now);
            left
        }
        Some(End::In(left)) => left,
        None => Duration::ZERO,
    }
}

pub(crate) fn progress(number: u32) -> f32 {
    let left = left(number);
    let whole = wait_of(number).map(|wait| wait.whole).filter(|whole| !whole.is_zero());
    whole.map_or(0.0, |whole| 1.0 - left.div_duration_f32(whole))
}

fn tick_with(left: Duration, now: Duration) {
    let fraction = Duration::from_nanos(u64::from(left.subsec_nanos()));
    let wait = if fraction.is_zero() { SECOND } else { fraction };
    let is_soon = NEXT_TICK.get().is_some_and(|next| next > now && next <= now + wait);
    if !is_soon && !left.is_zero() {
        NEXT_TICK.set(Some(now + wait));
        Clock.wake(TICK, wait, Again::Once);
    }
}
