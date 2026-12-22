mod row;
mod tasks;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ClaimDailyTask, DailyTaskStatus, DailyTaskUpdate, GetDailyTasks, parse_daily_tasks};
use proto::wire::Reader;

use self::row::clicked_claim;
use self::tasks::{Tasks, Updated};
use self::window::{Membership, TasksWindow};
use super::CLUB_PAGE;
use crate::windows::panel::{self, Drag};
use crate::host::{Boot, Client, Ctx, Event, Frame};
use crate::imaging::product_icon::Catalogue;
use crate::session::activity_points::flag;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

const ENABLED: &str = "dailytasks.enabled";
const REQUEST_INTERVAL: f64 = 10.0;
const ICON: &str = "icon_daily_tasks_png";
const LINK: &str = "dailytasks/open";
const UNCLAIMED_BUTTON: &str = "unclaimed_btn";
const CLUB_BUTTON: &str = "get_hc_btn";
const MILLISECONDS: f64 = 1000.0;

#[derive(Default)]
pub struct DailyTasks {
    tasks: Tasks,
    view: Option<TasksWindow>,
    drags: [Drag; 2],
    requested_at: f64,
}

impl ModuleDef<Client> for DailyTasks {
    const MANIFEST: Manifest = Manifest::new("game_quests_daily_tasks")
        .views(views::VIEWS)
        .describe("Daily tasks: task list, unclaimed rewards, completed count and notices")
        .deps(&["game_quests"])
        .autoload(42)
        .layer(110)
        .packets(&["DailyTasksActiveList", "DailyTasksTasksAdded", "DailyTasksTaskUpdate"]);
}

fn notify(ctx: &mut Ctx, key: &str) {
    let text = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_owned());
    let notification = Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset(ICON.into())).link(LINK);
    ctx.emit(Event::Notify(notification));
}

fn catalogue(boot: &Boot) -> Catalogue<'_> {
    Catalogue { ui: &boot.content.ui, chat: &boot.content.chat, gamedata: &boot.gamedata }
}

impl DailyTasks {
    fn request(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        if now > self.requested_at + REQUEST_INTERVAL {
            self.requested_at = now;
            ctx.post(&GetDailyTasks);
        }
    }

    fn show(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref().filter(|b| flag(&b.gamedata.variables, ENABLED)) else { return };
        if self.view.is_none() {
            self.view = TasksWindow::new(&boot.content.ui);
            self.rebuild(ctx);
        }
        if let Some(view) = self.view.as_mut() {
            view.show(ctx.state.screen.size());
        }
    }

    fn rebuild(&mut self, ctx: &Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        view.clear();
        for task in self.tasks.iter() {
            view.add(task, &catalogue(boot));
        }
        let member = ctx.state.me.as_ref().is_some_and(|me| me.has_club());
        view.fit(&boot.gamedata, if member { Membership::Club } else { Membership::None });
    }

    fn updated(&mut self, ctx: &mut Ctx, update: DailyTaskUpdate) {
        let outcome = self.tasks.update(update);
        if let (Some(view), Some(task), Some(boot)) = (self.view.as_mut(), self.tasks.find(update.id), ctx.state.boot.as_ref()) {
            view.update(task, &boot.gamedata);
        }
        match outcome {
            Updated::Unknown => self.request(ctx),
            Updated::Became(DailyTaskStatus::Completed) => notify(ctx, "dailytasks.completed.caption"),
            Updated::Became(DailyTaskStatus::Claimed) => notify(ctx, "dailytasks.claimed.caption"),
            Updated::Became(DailyTaskStatus::Active) | Updated::Same => {}
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_mut() else { return };
        let clicked = view.windows_mut().into_iter().find_map(|window| {
            let path = panel::clicked(window, &ctx.state.ui, x, y)?;
            if panel::is_close(&path) {
                window.visible = false;
            }
            Some(path)
        });
        let Some(path) = clicked else { return };
        if panel::has(&path, UNCLAIMED_BUTTON) {
            view.show_unclaimed();
        } else if panel::has(&path, CLUB_BUTTON) {
            ctx.emit(Event::OpenCatalogPage(CLUB_PAGE.into()));
        } else if let Some(id) = clicked_claim(&path) {
            view.claim(id);
            ctx.post(&ClaimDailyTask { id });
        }
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref() else { return };
        for (drag, window) in self.drags.iter_mut().zip(view.windows()) {
            if drag.press(window, &ctx.state.ui, x, y) {
                return;
            }
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        let Some(view) = self.view.as_mut() else { return };
        for (drag, window) in self.drags.iter().zip(view.windows_mut()) {
            drag.hover(window, x, y);
        }
    }

    fn wheel(&mut self, steps: i32, x: i32, y: i32) {
        let Some(view) = self.view.as_mut() else { return };
        for window in view.windows_mut() {
            panel::wheel(window, steps, x, y);
        }
    }
}

impl Module<Client> for DailyTasks {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now = ctx.time();
        match name {
            "DailyTasksActiveList" => {
                let Ok(tasks) = parse_daily_tasks(r) else { return };
                self.tasks.replace(tasks, now);
                self.rebuild(ctx);
            }
            "DailyTasksTasksAdded" => {
                let Ok(tasks) = parse_daily_tasks(r) else { return };
                let bonus = tasks.first().is_some_and(|task| task.bonus);
                for task in tasks {
                    self.tasks.add(task, now);
                }
                self.rebuild(ctx);
                if bonus {
                    notify(ctx, "dailytasks.bonus_available");
                }
            }
            _ => {
                let Ok(update) = DailyTaskUpdate::parse(r) else { return };
                self.updated(ctx, update);
            }
        }
        ctx.state.pending.set_daily_tasks(self.tasks.completed());
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) if link.split('/').take(2).eq(LINK.split('/')) => self.show(ctx),
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            &Event::Hover { x, y } => self.hover(x as i32, y as i32),
            Event::Release { .. } => self.drags.iter_mut().for_each(Drag::release),
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Wheel { steps, x, y } => self.wheel(steps, x as i32, y as i32),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let now = ctx.time();
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        view.advance(&self.tasks, &boot.gamedata, now, f64::from(dt) * MILLISECONDS);
        if self.tasks.is_empty() {
            self.request(ctx);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.clone()) else { return };
        view.draw(&boot.content.ui, ctx.state, frame);
    }
}
