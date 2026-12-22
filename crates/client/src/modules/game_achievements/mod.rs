mod categories;
mod controller;
mod progress;
pub mod resolution;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{Achievement, parse_achievement_level_up, parse_achievements};
use proto::wire::Reader;

use self::controller::{Controller, Outcome};
use self::view::{AchievementsView, Click, Texts, classify, hovered_category};
use crate::host::{Client, Ctx, Event, Frame, ProgressionItem};
use crate::session::badges::split_level;
use crate::windows::WindowPainter;

const NEW_ACHIEVEMENTS: &str = "achievements.new";
const LOG_CATEGORY: &str = "Achievements";
const LEVELED: &str = "Leveled";
const WHEEL_STEP: i32 = 21;
const LINK: &str = "questengine/achievements";

fn linked_category(link: &str) -> Option<Option<&str>> {
    match link.strip_prefix(LINK)? {
        "" => Some(None),
        rest => rest.strip_prefix('/').map(Some),
    }
}

#[derive(Default)]
pub struct Achievements {
    model: Controller,
    view: Option<AchievementsView>,
    score: Option<i32>,
    dirty: bool,
    drag: Option<(i32, i32)>,
}

impl ModuleDef<Client> for Achievements {
    const MANIFEST: Manifest = Manifest::new("game_achievements").views(views::VIEWS)
        .describe("Achievements window with categories, progress and level details")
        .autoload(41)
        .layer(110)
        .packets(&["Achievements", "Achievement", "AchievementsScore", "AchievementNotification"]);
}

fn log(ctx: &mut Ctx, kind: &str, action: &str, level: i32) {
    ctx.send("EventLog", |w| {
        w.str(LOG_CATEGORY).str(kind).str(action).str("").int(level);
    });
}

impl Achievements {
    fn apply(&mut self, ctx: &mut Ctx, outcome: Option<Outcome>) {
        match outcome {
            Some(Outcome::Request) => ctx.send("GetAchievements", |_| {}),
            Some(Outcome::Log { kind, action }) => log(ctx, &kind, action, 0),
            None => {}
        }
        self.dirty = true;
    }

    fn show(&mut self, ctx: &mut Ctx, category: Option<&str>) {
        let outcome = self.model.show();
        self.apply(ctx, outcome);
        if let Some(code) = category {
            let outcome = self.model.select_category_link(code);
            self.apply(ctx, outcome);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|_| self.model.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let outcome = match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Close) => {
                self.model.close();
                None
            }
            Some(Click::Back) => {
                self.model.back();
                None
            }
            Some(Click::Category(i)) => self.model.pick_visible_category(i),
            Some(Click::Achievement(i)) => self.model.select_achievement(i),
            None => return,
        };
        self.apply(ctx, outcome);
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|_| self.model.visible) else { return };
        if view.window.accepts(&ctx.state.ui, x, y) && view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        let Some(view) = self.view.as_mut().filter(|_| self.model.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            view.window.origin = (x - dx, y - dy);
        }
        view.window.hover(x, y, false);
        let index = view.window.hit(x, y).and_then(|p| hovered_category(&p));
        view.hover(index);
    }

    fn on_level_up(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let Ok(up) = parse_achievement_level_up(r) else { return };
        let (base, _) = split_level(&up.badge.code);
        log(ctx, base, LEVELED, up.level);
    }
}

impl Module<Client> for Achievements {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "Achievements" => {
                let Ok(list) = parse_achievements(r) else { return };
                let new_codes = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(NEW_ACHIEVEMENTS)).unwrap_or_default();
                let codes: Vec<&str> = if new_codes.is_empty() { Vec::new() } else { new_codes.split(',').collect() };
                let outcome = self.model.on_achievements(list, &codes);
                self.apply(ctx, outcome);
            }
            "Achievement" => {
                let Ok(achievement) = Achievement::parse(r) else { return };
                self.model.on_achievement(achievement, ctx.time());
                self.dirty = true;
            }
            "AchievementsScore" => {
                if let Ok(score) = r.int() {
                    self.score = Some(score);
                    self.dirty = true;
                }
            }
            "AchievementNotification" => self.on_level_up(ctx, r),
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) => {
                if let Some(category) = linked_category(link) {
                    self.show(ctx, category);
                }
            }
            Event::ShowAchievements { category } => self.show(ctx, category.as_deref()),
            Event::Progression(ProgressionItem::Achievements) => self.show(ctx, None),
            Event::RoomLeft => self.model.close(),
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Release { .. } => self.drag = None,
            &Event::Hover { x, y } => self.hover(x as i32, y as i32),
            &Event::Wheel { steps, x, y } => {
                if let Some(view) = self.view.as_mut().filter(|_| self.model.visible) {
                    view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if self.model.tick(ctx.time()) {
            self.dirty = true;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = Texts { texts: &boot.gamedata.texts, vars: &boot.gamedata.variables, limits: &ctx.state.badge_limits, score: self.score };
        if let Some(view) = self.view.as_mut() {
            view.animate(&texts, dt * 1000.0);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.model.visible {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.view.is_none() {
            let screen = ctx.state.screen.size();
            self.view = Some(AchievementsView::new(&ui.achievements, screen));
            self.dirty = true;
        }
        let Some(view) = self.view.as_mut() else { return };
        if std::mem::take(&mut self.dirty) {
            let texts = Texts { texts: &boot.gamedata.texts, vars: &boot.gamedata.variables, limits: &ctx.state.badge_limits, score: self.score };
            view.refresh(&self.model, &texts);
        }
        crate::windows::autosize(&mut view.window, ui, &mut ctx.state.text);
        view.finish();
        let state = &mut *ctx.state;
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut view.window, &mut state.ui);
    }
}
