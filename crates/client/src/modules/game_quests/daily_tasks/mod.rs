use framework::{Manifest, Module, ModuleDef};
use proto::messages::{DailyTask, DailyTaskStatus, DailyTaskUpdate, parse_daily_tasks};
use proto::wire::Reader;

use crate::host::{Client, Ctx, Event};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

const REQUEST_INTERVAL: f64 = 10.0;
const ICON: &str = "icon_daily_tasks_png";
const LINK: &str = "dailytasks/open";

#[derive(Default)]
struct Tasks {
    list: Vec<DailyTask>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Updated {
    Unknown,
    Same,
    Became(DailyTaskStatus),
}

impl Tasks {
    fn add(&mut self, task: DailyTask) {
        if !self.list.iter().any(|t| t.id == task.id) {
            self.list.push(task);
        }
    }

    fn replace(&mut self, tasks: Vec<DailyTask>) {
        self.list.clear();
        let (bonus, regular): (Vec<_>, Vec<_>) = tasks.into_iter().partition(|t| t.bonus);
        for task in regular.into_iter().chain(bonus) {
            self.add(task);
        }
    }

    fn update(&mut self, update: DailyTaskUpdate) -> Updated {
        let Some(task) = self.list.iter_mut().find(|t| t.id == update.id) else { return Updated::Unknown };
        let before = task.status;
        (task.repeats, task.status) = (update.repeats, update.status);
        if before == task.status { Updated::Same } else { Updated::Became(task.status) }
    }

    fn completed(&self) -> i32 {
        self.list.iter().filter(|t| t.status == DailyTaskStatus::Completed).count() as i32
    }
}

#[derive(Default)]
pub struct DailyTasks {
    tasks: Tasks,
    requested_at: f64,
}

impl ModuleDef<Client> for DailyTasks {
    const MANIFEST: Manifest = Manifest::new("game_quests_daily_tasks")
        .describe("Daily tasks: completed count and completion notices")
        .deps(&["game_quests"])
        .autoload(42)
        .packets(&["DailyTasksActiveList", "DailyTasksTasksAdded", "DailyTasksTaskUpdate"]);
}

fn notify(ctx: &mut Ctx, key: &str) {
    let text = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string());
    let notification = Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset(ICON.into())).link(LINK);
    ctx.emit(Event::Notify(notification));
}

impl DailyTasks {
    fn request(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        if now > self.requested_at + REQUEST_INTERVAL {
            self.requested_at = now;
            ctx.send("GetDailyTasks", |_| {});
        }
    }
}

impl Module<Client> for DailyTasks {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "DailyTasksActiveList" => {
                let Ok(tasks) = parse_daily_tasks(r) else { return };
                self.tasks.replace(tasks);
            }
            "DailyTasksTasksAdded" => {
                let Ok(tasks) = parse_daily_tasks(r) else { return };
                let bonus = tasks.first().is_some_and(|t| t.bonus);
                for task in tasks {
                    self.tasks.add(task);
                }
                if bonus {
                    notify(ctx, "dailytasks.bonus_available");
                }
            }
            _ => {
                let Ok(update) = DailyTaskUpdate::parse(r) else { return };
                match self.tasks.update(update) {
                    Updated::Unknown => self.request(ctx),
                    Updated::Became(DailyTaskStatus::Completed) => notify(ctx, "dailytasks.completed.caption"),
                    Updated::Became(DailyTaskStatus::Claimed) => notify(ctx, "dailytasks.claimed.caption"),
                    Updated::Became(DailyTaskStatus::Active) | Updated::Same => {}
                }
            }
        }
        ctx.state.pending.set_daily_tasks(self.tasks.completed());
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
        tasks.replace(vec![task(1, DailyTaskStatus::Active), task(2, DailyTaskStatus::Completed), task(2, DailyTaskStatus::Completed)]);
        assert_eq!((tasks.list.len(), tasks.completed()), (2, 1));
        let update = |id, status| DailyTaskUpdate { id, repeats: 1, status, seconds_left: 0 };
        assert_eq!(tasks.update(update(1, DailyTaskStatus::Completed)), Updated::Became(DailyTaskStatus::Completed));
        assert_eq!(tasks.update(update(1, DailyTaskStatus::Completed)), Updated::Same);
        assert_eq!(tasks.completed(), 2);
        assert_eq!(tasks.update(update(2, DailyTaskStatus::Claimed)), Updated::Became(DailyTaskStatus::Claimed));
        assert_eq!(tasks.completed(), 1);
        assert_eq!(tasks.update(update(9, DailyTaskStatus::Claimed)), Updated::Unknown);
    }
}
