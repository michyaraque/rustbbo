//! What only shows how things are, such as a window, runs several times each second: an order in the middle of it would be
//! given each time.

use std::cell::Cell;
use std::panic::Location;

/// What is being drawn, with nobody touching it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drawing {
    Window,
    Overlay,
    Condition,
}

thread_local! {
    static NOW: Cell<Option<Drawing>> = const { Cell::new(None) };
}

impl Drawing {
    pub(crate) fn run<R>(self, draw: impl FnOnce() -> R) -> R {
        struct Before(Option<Drawing>);
        impl Drop for Before {
            fn drop(&mut self) {
                NOW.set(self.0);
            }
        }
        let _before = Before(NOW.replace(Some(self)));
        draw()
    }

    fn explained(self, call: &str) -> String {
        match self {
            Self::Window => format!(
                "`{call}(…)` is in the middle of a window, which is drawn again several times each second. Write it where the player \
                 does something: `if ui.button(\"…\").clicked() {{ {call}(…); }}`"
            ),
            Self::Overlay => format!(
                "`{call}(…)` is in an `#[overlay]`, which is drawn again several times each second. Write it in an event, a key or a \
                 command"
            ),
            Self::Condition => {
                format!("`{call}(…)` is in the condition of a place, which is asked again and again. Write it in the method of the place")
            }
        }
    }
}

/// Whether an order is left out because nobody has done anything: something is only being drawn. The test fails, and the client
/// writes it in the console of the author.
#[track_caller]
pub(crate) fn leaves_out(call: &str) -> bool {
    let Some(drawing) = NOW.get() else { return false };
    complain(&drawing.explained(call), Location::caller());
    true
}

#[cfg(not(target_family = "wasm"))]
#[track_caller]
fn complain(text: &str, _: &Location) {
    panic!("{text}");
}

#[cfg(target_family = "wasm")]
fn complain(text: &str, at: &Location) {
    use std::cell::RefCell;

    thread_local! {
        static SAID: RefCell<Vec<(u32, u32)>> = const { RefCell::new(Vec::new()) };
    }
    let place = (at.line(), at.column());
    let is_new = SAID.with_borrow_mut(|said| {
        let is_new = !said.contains(&place);
        if is_new {
            said.push(place);
        }
        is_new
    });
    if is_new {
        crate::api::Console.log(format!("{}:{}: {text}. It was left out", at.file(), at.line()));
    }
}
