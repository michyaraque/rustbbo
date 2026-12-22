use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::exchange::Usage;

#[derive(Debug, Default)]
pub struct Meter {
    system: Option<System>,
    pid: Option<Pid>,
}

impl Meter {
    pub fn sample(&mut self) -> Option<Usage> {
        let system = self.system.get_or_insert_with(System::new);
        if self.pid.is_none() {
            self.pid = sysinfo::get_current_pid().ok();
        }
        let pid = self.pid?;
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing().with_memory().with_cpu());
        system.process(pid).map(|p| Usage { memory: p.memory(), cpu: Some(p.cpu_usage()) })
    }
}
