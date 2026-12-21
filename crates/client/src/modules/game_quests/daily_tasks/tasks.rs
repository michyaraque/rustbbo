use proto::messages::{DailyTask, DailyTaskStatus, DailyTaskUpdate};

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub data: DailyTask,
    received: f64,
}

impl Task {
    pub fn seconds_left(&self, now: f64) -> i64 {
        if self.data.seconds_left <= 0 {
            return 0;
        }
        i64::from(self.data.seconds_left) - (now - self.received).floor() as i64
    }

    pub fn is_expired(&self) -> bool {
        self.data.seconds_left < 0 && self.data.status != DailyTaskStatus::Active
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Updated {
    Unknown,
    Same,
    Became(DailyTaskStatus),
}

#[derive(Debug, Default)]
pub struct Tasks {
    list: Vec<Task>,
}

impl Tasks {
    pub fn iter(&self) -> impl Iterator<Item = &Task> {
        self.list.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn find(&self, id: i64) -> Option<&Task> {
        self.list.iter().find(|task| task.data.id == id)
    }

    pub fn add(&mut self, data: DailyTask, now: f64) {
        if self.find(data.id).is_none() {
            self.list.push(Task { data, received: now });
        }
    }

    pub fn replace(&mut self, tasks: Vec<DailyTask>, now: f64) {
        self.list.clear();
        let (bonus, regular): (Vec<_>, Vec<_>) = tasks.into_iter().partition(|task| task.bonus);
        for task in regular.into_iter().chain(bonus) {
            self.add(task, now);
        }
    }

    pub fn update(&mut self, update: DailyTaskUpdate) -> Updated {
        let Some(Task { data, .. }) = self.list.iter_mut().find(|task| task.data.id == update.id) else { return Updated::Unknown };
        let before = data.status;
        (data.repeats, data.status) = (update.repeats, update.status);
        if before == data.status { Updated::Same } else { Updated::Became(data.status) }
    }

    pub fn completed(&self) -> i32 {
        self.list.iter().filter(|task| task.data.status == DailyTaskStatus::Completed).count() as i32
    }

    pub fn longest_wait(&self, now: f64) -> i64 {
        self.list.iter().map(|task| task.seconds_left(now)).fold(0, i64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: i64, status: DailyTaskStatus) -> DailyTask {
        DailyTask { id, status, ..DailyTask::default() }
    }

    #[test]
    fn completed_tasks_wait_until_they_are_claimed() {
        let mut tasks = Tasks::default();
        tasks
            .replace(vec![task(1, DailyTaskStatus::Active), task(2, DailyTaskStatus::Completed), task(2, DailyTaskStatus::Completed)], 0.0);
        assert_eq!((tasks.list.len(), tasks.completed()), (2, 1));
        let update = |id, status| DailyTaskUpdate { id, repeats: 1, status, seconds_left: 0 };
        assert_eq!(tasks.update(update(1, DailyTaskStatus::Completed)), Updated::Became(DailyTaskStatus::Completed));
        assert_eq!(tasks.update(update(1, DailyTaskStatus::Completed)), Updated::Same);
        assert_eq!(tasks.completed(), 2);
        assert_eq!(tasks.update(update(2, DailyTaskStatus::Claimed)), Updated::Became(DailyTaskStatus::Claimed));
        assert_eq!(tasks.completed(), 1);
        assert_eq!(tasks.update(update(9, DailyTaskStatus::Claimed)), Updated::Unknown);
    }

    #[test]
    fn bonus_tasks_come_last_and_time_runs_from_their_arrival() {
        let mut tasks = Tasks::default();
        let bonus = DailyTask { bonus: true, seconds_left: 60, ..task(1, DailyTaskStatus::Active) };
        let expired = DailyTask { seconds_left: -1, ..task(2, DailyTaskStatus::Completed) };
        tasks.replace(vec![bonus, expired], 100.0);
        let ids: Vec<i64> = tasks.iter().map(|task| task.data.id).collect();
        assert_eq!(ids, [2, 1]);
        assert!(tasks.find(2).is_some_and(Task::is_expired));
        assert_eq!((tasks.longest_wait(110.5), tasks.longest_wait(170.0)), (50, 0));
    }
}
