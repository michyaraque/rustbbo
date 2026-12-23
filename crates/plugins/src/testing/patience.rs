use std::io::Write;
use std::sync::{Mutex, MutexGuard, Once};
use std::thread;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(100);
/// It counts its own ticks, and not the clock, so that a debugger that stops the tests does not end its patience.
const MOST_TICKS: u32 = 50;
const FAILED: i32 = 101;

struct Run {
    number: u64,
    method: String,
    test: Option<String>,
    ticks: u32,
}

struct Runs {
    last: u64,
    going: Vec<Run>,
}

static RUNS: Mutex<Runs> = Mutex::new(Runs { last: 0, going: Vec::new() });
static GUARD: Once = Once::new();

fn runs() -> MutexGuard<'static, Runs> {
    RUNS.lock().expect("lock poisoned")
}

fn look_after() {
    loop {
        thread::sleep(TICK);
        let mut runs = runs();
        runs.going.iter_mut().for_each(|run| run.ticks += 1);
        let Some(Run { method, test, .. }) = runs.going.iter().find(|run| run.ticks > MOST_TICKS) else { continue };
        let test = test.as_ref().map(|test| format!("test {test} fails: ")).unwrap_or_default();
        let seconds = (TICK * MOST_TICKS).as_secs();
        let why = "look for a loop without a way out, or for too much work in one go. The client would pause the plugin";
        let _ = writeln!(std::io::stderr(), "\n{test}{method} has not ended in {seconds} seconds: {why}");
        std::process::exit(FAILED);
    }
}

/// Ends the tests, with an explanation, when a method of the plugin does not end: nothing else can stop it from outside.
pub struct Watch(u64);

impl Watch {
    pub fn over(method: String) -> Self {
        GUARD.call_once(|| _ = thread::spawn(look_after));
        let mut runs = runs();
        runs.last += 1;
        let number = runs.last;
        runs.going.push(Run { number, method, test: thread::current().name().map(str::to_owned), ticks: 0 });
        Self(number)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        runs().going.retain(|run| run.number != self.0);
    }
}
