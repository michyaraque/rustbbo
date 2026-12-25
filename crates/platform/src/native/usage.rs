use std::collections::VecDeque;
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::exchange::{Load, Usage};

const WINDOW: Duration = Duration::from_secs(2);
const SHORTEST: Duration = Duration::from_millis(900);

#[derive(Debug, Default)]
pub struct Meter {
    system: Option<System>,
    pid: Option<Pid>,
    spent: Spent,
}

#[derive(Debug, Default)]
struct Spent(VecDeque<(Instant, Duration)>);

impl Spent {
    fn note(&mut self, now: Instant, total: Duration) -> Option<f32> {
        self.0.push_back((now, total));
        while self.0.get(1).is_some_and(|(at, _)| now.duration_since(*at) >= WINDOW) {
            self.0.pop_front();
        }
        let &(since, before) = self.0.front()?;
        let passed = now.duration_since(since);
        (passed >= SHORTEST).then(|| total.saturating_sub(before).as_secs_f32() / passed.as_secs_f32() * 100.0)
    }
}

impl Meter {
    pub fn sample(&mut self) -> Option<Usage> {
        let system = self.system.get_or_insert_with(System::new);
        if self.pid.is_none() {
            self.pid = sysinfo::get_current_pid().ok();
        }
        let pid = self.pid?;
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing().with_memory().with_cpu());
        let process = system.process(pid)?;
        let of_a_core = self.spent.note(Instant::now(), Duration::from_millis(process.accumulated_cpu_time()));
        let cores = std::thread::available_parallelism().map_or(1.0, |cores| cores.get() as f32);
        Some(Usage {
            memory: super::memory::private().unwrap_or_else(|| process.memory()),
            cpu: of_a_core.map(|of_a_core| Load { of_a_core, of_the_machine: of_a_core / cores }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_load_waits_for_enough_time_and_forgets_what_is_old() {
        let start = Instant::now();
        let mut spent = Spent::default();
        let mut at = |ms: u64, used: u64| spent.note(start + Duration::from_millis(ms), Duration::from_millis(used)).map(f32::round);
        assert_eq!([at(0, 5000), at(500, 5100)], [None, None]);
        assert_eq!(at(1000, 5200), Some(20.0));
        assert_eq!(at(2000, 5400), Some(20.0));
        assert_eq!([at(3000, 5400), at(4000, 5400)], [Some(10.0), Some(0.0)]);
    }

    #[test]
    fn the_memory_of_this_program_is_part_of_what_it_occupies() {
        let private = super::super::memory::private();
        assert_eq!(private.is_some(), cfg!(any(windows, target_os = "macos", target_os = "linux")));
        let used = Meter::default().sample().expect("this program is running").memory;
        assert!((1 << 20..1 << 34).contains(&used), "{used}");
    }
}
