//! What a test asked last. It is only told when the test fails on that very line, so a right `assert!(!client.did(…))` says nothing.

use std::cell::RefCell;
use std::panic::{Location, PanicHookInfo};
use std::sync::Once;

/// How many lines an `assert!` can take before the question inside of it.
const LONGEST_ASSERT: u32 = 12;

struct Verdict {
    at: &'static Location<'static>,
    story: String,
}

thread_local! {
    static LAST: RefCell<Option<Verdict>> = const { RefCell::new(None) };
}

fn explain(panic: &PanicHookInfo) {
    let Some(at) = panic.location() else { return };
    let Some(verdict) = LAST.try_with(|last| last.try_borrow_mut().ok()?.take()).ok().flatten() else { return };
    let is_there = at.file() == verdict.at.file() && (at.line()..=at.line() + LONGEST_ASSERT).contains(&verdict.at.line());
    if is_there {
        eprintln!("{}", verdict.story);
    }
}

/// Keeps what there is to say about a question of the test.
pub fn keep(at: &'static Location<'static>, story: String) {
    static LISTENS: Once = Once::new();
    LISTENS.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            usual(panic);
            explain(panic);
        }));
    });
    LAST.set(Some(Verdict { at, story }));
}
