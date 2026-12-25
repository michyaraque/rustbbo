use proto::messages::{Achievement, PictureZoom, RequestCameraConfiguration};
use std::rc::Rc;

use super::finder::{Mode, ViewFinder};
use super::slots::{Photo, Stored};
use super::tracking::Tracked;
use super::{ALERT_TITLE, AVAILABLE_EFFECTS, Camera, EFFECTS_ENABLED, TOO_MUCH, alert, effects, picture, texts, tracking};
use crate::host::{CameraOrigin, Ctx, Event, LockedWindow};
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::scene::capture::Finder;

const DOUBLE: f32 = 2.0;
const DISABLED_IN_ROOM: &str = "camera.alert.disabled_in_room";
const IMAGE_LIBRARY: &str = "image.library.url";
const PHOTO_ACHIEVEMENT: &str = "ACH_CameraPhotoCount";
const ACHIEVEMENT_CATEGORIES: [&str; 2] = ["explore", "archive"];

pub(super) fn cannot_photograph(ctx: &Ctx) -> bool {
    ctx.state.screen.room_scale < 1.0 || ctx.state.screen.mirrored
}

fn zoom_of(scale: f32) -> PictureZoom {
    if scale < DOUBLE { PictureZoom::Normal } else { PictureZoom::Double }
}

fn photo_level(achievements: &[Achievement]) -> i32 {
    let level = |category: &str| {
        let photos = achievements.iter().find(|a| a.category == category && a.badge_id.starts_with(PHOTO_ACHIEVEMENT))?;
        Some(if photos.final_level { photos.level } else { (photos.level - 1).max(0) })
    };
    ACHIEVEMENT_CATEGORIES.iter().filter_map(|category| level(category)).find(|&level| level > 0).unwrap_or_default()
}

impl Camera {
    pub(super) fn level(&self) -> i32 {
        self.achievements.as_deref().map_or(0, photo_level)
    }

    pub(super) fn enter_room(&mut self, ctx: &mut Ctx) {
        self.blocked = false;
        self.hide(ctx);
        self.drop_finder(ctx);
        self.slots.activate(0);
        if self.allowed {
            ctx.post(&RequestCameraConfiguration);
        }
        if self.achievements.is_none() {
            ctx.send("GetAchievements", |_| {});
        }
    }

    pub(super) fn drop_finder(&mut self, ctx: &mut Ctx) {
        if let Some(mut finder) = self.finder.take() {
            finder.dispose(&mut ctx.state.assets);
        }
    }

    pub(super) fn hide_finder(&mut self) {
        if let Some(finder) = self.finder.as_mut() {
            finder.window.visible = false;
        }
    }

    pub(super) fn hide(&mut self, ctx: &mut Ctx) {
        self.hide_finder();
        self.close_lab(ctx);
        self.drag = None;
    }

    pub(super) fn toggle(&mut self, ctx: &mut Ctx, origin: CameraOrigin) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if ctx.state.room.is_none() {
            return;
        }
        if self.blocked && !ctx.state.unlocked_windows.contains(LockedWindow::Camera) {
            let reason = boot.gamedata.texts.get(DISABLED_IN_ROOM);
            let reason = reason.as_deref().unwrap_or_else(|| texts::disabled_in_room(ctx.state.language_hotel()));
            return alert(ctx, "${camera.interface.title}", reason);
        }
        if cannot_photograph(ctx) {
            return alert(ctx, "${camera.zoom.missing.header}", "${camera.zoom.missing.body}");
        }
        if boot.gamedata.variables.boolean(EFFECTS_ENABLED) {
            let names = boot.gamedata.variables.get(AVAILABLE_EFFECTS).unwrap_or_default();
            let library = boot.gamedata.variables.get(IMAGE_LIBRARY).unwrap_or_default();
            self.images.preload(&ctx.state.assets.http, &library, effects::available(&names));
        }
        self.close_lab(ctx);
        let template = &boot.content.ui.camera.finder.root;
        let finder = self.finder.get_or_insert_with(|| ViewFinder::new(template, &self.slots));
        if finder.window.visible {
            finder.window.visible = false;
            return;
        }
        finder.open(&self.slots, &mut ctx.state.assets, ctx.state.screen.size());
        ctx.state.ui.activate(finder.window.id());
        tracking::log(ctx, Tracked::Opened(origin));
    }

    pub(super) fn take_photo(&mut self, ctx: &mut Ctx) {
        let Some(finder) = self.finder.as_mut() else { return };
        if finder.mode == Mode::Preview {
            return finder.set_mode(Mode::Live);
        }
        if let Some(view) = finder.view() {
            ctx.emit(Event::Sound(SoundRequest::Play(Cue::CameraShutter)));
            ctx.state.capture.shoot(Finder::Camera, view);
        }
    }

    pub(super) fn develop(&mut self, ctx: &mut Ctx) {
        let Some(shot) = ctx.state.capture.take_shot(Finder::Camera) else { return };
        let Some(finder) = self.finder.as_mut() else { return };
        let taken_ms = jiff::Timestamp::now().as_millisecond();
        let Some(picture) = picture::describe(&shot, ctx.state, taken_ms) else {
            return alert(ctx, ALERT_TITLE, TOO_MUCH);
        };
        let filled = self.slots.active();
        let stored = self.slots.store(Photo { image: Rc::new(shot.image), picture: Rc::new(picture), zoom: zoom_of(shot.scale) });
        finder.refresh_slot(&self.slots, filled, &mut ctx.state.assets);
        finder.mark_active(self.slots.active());
        finder.show_slots();
        finder.start_flash(ctx.time() * 1000.0);
        tracking::log(ctx, Tracked::PhotoTaken);
        ctx.emit(Event::PhotoTaken { photos: self.slots.count(), is_full: stored == Stored::Full });
        if stored == Stored::Full && !std::mem::replace(&mut self.full_alert_shown, true) {
            alert(ctx, "${camera.full.header}", "${camera.full.body}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn achievement(category: &str, badge: &str, level: i32, final_level: bool) -> Achievement {
        Achievement {
            id: 1,
            level,
            badge_id: badge.into(),
            score_at_start_of_level: 0,
            score_limit_raw: 1,
            level_reward_points: 0,
            level_reward_point_type: 0,
            current_points_raw: 0,
            final_level,
            category: category.into(),
            sub_category: String::new(),
            level_count: 10,
            display_method: 0,
            state: 0,
        }
    }

    #[test]
    fn the_photo_level_is_the_last_finished_one() {
        assert_eq!(photo_level(&[]), 0);
        assert_eq!(photo_level(&[achievement("explore", "ACH_CameraPhotoCount4", 4, false)]), 3);
        assert_eq!(photo_level(&[achievement("archive", "ACH_CameraPhotoCount10", 10, true)]), 10);
        assert_eq!(photo_level(&[achievement("social", "ACH_CameraPhotoCount3", 3, false)]), 0);
    }
}
