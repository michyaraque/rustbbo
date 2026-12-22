mod choice;
mod progress;
mod sheet;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    Achievement, AchievementResolutionCompleted, AchievementResolutionProgress, AchievementResolutions, GetResolutionAchievements,
    ResetResolutionAchievement, parse_achievement_level_up,
};
use proto::wire::{Reader, WireResult};

use self::choice::{Choice, Click};
use self::progress::{ProgressSheet, RESET};
use self::sheet::{Sheet, Tone};
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};
use crate::windows::panel::{has, is_close};

const COMPLETED_VIEW: &str = "achievement_resolution_completed";
const COMPLETED_CLOSE: &str = "cancel_button";

#[derive(Default)]
pub struct Resolutions {
    choice: Option<Choice>,
    progress: Option<ProgressSheet>,
    completed: Option<Sheet>,
}

impl ModuleDef<Client> for Resolutions {
    const MANIFEST: Manifest = Manifest::new("game_achievements_resolution")
        .views(views::VIEWS)
        .describe("Achievement resolutions: choosing the achievement, its progress and its completion")
        .deps(&["game_achievements"])
        .autoload(42)
        .layer(110)
        .packets(&[
            "AchievementResolutions",
            "AchievementResolutionProgress",
            "AchievementResolutionCompleted",
            "Achievement",
            "AchievementNotification",
        ]);
}

fn confirm(ctx: &mut Ctx, action: ConfirmAction, title: &str, summary: &str) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::ConfirmThen(action), title: title.into(), summary: summary.into() }));
}

impl Resolutions {
    fn offer(&mut self, ctx: &mut Ctx, offer: AchievementResolutions) {
        if offer.achievements.is_empty() {
            return;
        }
        let now = ctx.time();
        match self.choice.as_mut() {
            Some(choice) => choice.update(ctx.state, offer, now),
            None => self.choice = Choice::open(ctx.state, offer, now),
        }
    }

    fn show_progress(&mut self, ctx: &mut Ctx, message: &AchievementResolutionProgress) {
        if self.progress.is_none() {
            self.progress = ProgressSheet::open(ctx.state);
        }
        let now = ctx.time();
        if let Some(progress) = self.progress.as_mut() {
            progress.show(ctx.state, message, now);
        }
    }

    fn show_completed(&mut self, ctx: &mut Ctx, message: &AchievementResolutionCompleted) {
        if self.completed.is_none() {
            self.completed = Sheet::open(ctx.state, COMPLETED_VIEW);
        }
        if let Some(sheet) = self.completed.as_mut() {
            sheet.centre();
            sheet.badge(&message.badge_code, Tone::Color);
            sheet.window.visible = true;
        }
    }

    fn achievement_changed(&self, ctx: &mut Ctx, achievement_id: i32) {
        if let Some(progress) = self.progress.as_ref().filter(|progress| progress.is_about(achievement_id)) {
            ctx.post(&GetResolutionAchievements { furni_id: progress.furni_id, achievement_id: None });
        }
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "AchievementResolutions" => self.offer(ctx, AchievementResolutions::parse(r)?),
            "AchievementResolutionProgress" => self.show_progress(ctx, &AchievementResolutionProgress::parse(r)?),
            "AchievementResolutionCompleted" => self.show_completed(ctx, &AchievementResolutionCompleted::parse(r)?),
            "Achievement" => self.achievement_changed(ctx, Achievement::parse(r)?.id),
            _ => self.achievement_changed(ctx, parse_achievement_level_up(r)?.kind),
        }
        Ok(())
    }

    fn choose(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(choice) = self.choice.as_mut() else { return };
        let Some(click) = choice.sheet.clicked(&ctx.state.ui, event).and_then(|path| choice::classify(&path)) else { return };
        match click {
            Click::Close => choice.sheet.window.visible = false,
            Click::Save => {
                choice.sheet.window.visible = false;
                confirm(ctx, ConfirmAction::PickResolution, "${resolution.confirmation.title}", "${resolution.confirmation.text}");
            }
            Click::Achievement(index) => {
                if let Some(boot) = ctx.state.boot.as_ref() {
                    choice.select(&boot.gamedata.texts, &ctx.state.badge_limits, index);
                }
            }
        }
    }

    fn follow_progress(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(progress) = self.progress.as_mut() else { return };
        let Some(path) = progress.sheet.clicked(&ctx.state.ui, event) else { return };
        let resets = has(&path, RESET);
        if resets {
            let action = ConfirmAction::ResetResolution(progress.furni_id);
            confirm(ctx, action, "${resolution.reset.confirmation.title}", "${resolution.reset.confirmation.text}");
        }
        if resets || is_close(&path) {
            progress.sheet.window.visible = false;
        }
    }

    fn picked(&self, ctx: &mut Ctx) {
        if let Some(choice) = self.choice.as_ref() {
            ctx.post(&GetResolutionAchievements { furni_id: choice.furni_id(), achievement_id: choice.selected_id() });
        }
    }

    fn reset(&self, ctx: &mut Ctx, furni_id: i32) {
        ctx.post(&ResetResolutionAchievement(furni_id));
        let shown = self.progress.as_ref().map_or(furni_id, |progress| progress.furni_id);
        ctx.post(&GetResolutionAchievements { furni_id: shown, achievement_id: None });
    }
}

impl Module<Client> for Resolutions {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Confirmed(ConfirmAction::PickResolution) => self.picked(ctx),
            Event::Confirmed(ConfirmAction::ResetResolution(furni_id)) => self.reset(ctx, furni_id),
            Event::Dismissed(ConfirmAction::PickResolution) => {
                if let Some(choice) = self.choice.as_mut() {
                    choice.sheet.window.visible = true;
                }
            }
            _ => {
                self.choose(ctx, event);
                self.follow_progress(ctx, event);
                if let Some(sheet) = self.completed.as_mut()
                    && let Some(path) = sheet.clicked(&ctx.state.ui, event)
                    && (is_close(&path) || has(&path, COMPLETED_CLOSE))
                {
                    sheet.window.visible = false;
                }
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let sheets = [
            self.choice.as_mut().map(|choice| &mut choice.sheet),
            self.progress.as_mut().map(|progress| &mut progress.sheet),
            self.completed.as_mut(),
        ];
        for sheet in sheets.into_iter().flatten() {
            sheet.draw(ctx, frame);
        }
    }
}
