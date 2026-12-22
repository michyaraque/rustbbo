use ui::window::Window;

use super::finder::Mode;
use super::purchase::Request;
use super::slider::Pressed;
use super::tracking::Tracked;
use super::{Camera, env, finder, lab, purchase, tracking};
use crate::host::{CameraOrigin, Ctx, Event};
use crate::imaging::picture_file;
use crate::imaging::picture_notice::{Picture, tell_saved};

const HELP_LINK: &str = "habbopages/camera";
const INVENTORY_LINK: &str = "inventory/open/furni";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Finder,
    Lab,
    Dialog,
}

impl Camera {
    fn click_dialog(&mut self, ctx: &mut Ctx, path: &[String], (x, y): (i32, i32)) {
        if let Some(link) = self.dialog.as_ref().and_then(|dialog| dialog.rules_link(x, y)) {
            return crate::engine::browser::open(link);
        }
        match purchase::classify(path) {
            Some(purchase::Click::Close) => {
                self.toggle(ctx, CameraOrigin::PhotoPurchaseCancel);
                self.dialog = None;
            }
            Some(purchase::Click::Buy) => self.request(ctx, Request::Purchase),
            Some(purchase::Click::Publish) => self.request(ctx, Request::Publish),
            Some(purchase::Click::Compete) => self.request(ctx, Request::Compete),
            Some(purchase::Click::Disclaimer) => {
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.toggle_disclaimer();
                }
            }
            Some(purchase::Click::Inventory) => ctx.emit(Event::ClientLink(INVENTORY_LINK.into())),
            Some(purchase::Click::PublishedPage) => self.open_published_page(ctx),
            None => {}
        }
    }

    fn click_lab(&mut self, ctx: &mut Ctx, path: &[String]) {
        let level = self.level();
        let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.clone()) else { return };
        match lab::classify(path) {
            lab::Click::Cancel => self.toggle(ctx, CameraOrigin::EffectEditorCancel),
            lab::Click::Close => self.close_lab(ctx),
            lab::Click::Help => ctx.emit(Event::ClientLink(HELP_LINK.into())),
            lab::Click::Save => {
                let saved = picture_file::save(&picture_file::photo_name(&jiff::ZonedDateTime::now()), lab.image());
                tell_saved(ctx, Picture::Photo, &saved);
            }
            lab::Click::Zoom => lab.toggle_zoom(&self.images, &mut ctx.state.assets),
            lab::Click::Buy => {
                for name in lab.chosen() {
                    tracking::log(ctx, Tracked::EffectChosen(name));
                }
                self.open_purchase(ctx, &boot);
            }
            lab::Click::Slider => {}
            lab::Click::Effect(name) => {
                let now_ms = ctx.time() * 1000.0;
                lab.choose(&name, level, &self.images, &boot.content.ui, &mut env(ctx.state, now_ms));
            }
            lab::Click::RemoveEffect(name) => lab.remove(&name, &self.images, &mut ctx.state.assets),
            lab::Click::Type(kind) => {
                lab.deselect();
                lab.list(kind);
            }
            lab::Click::Elsewhere => lab.deselect(),
        }
    }

    fn click_finder(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(finder) = self.finder.as_mut() else { return };
        match finder::classify(path) {
            Some(finder::Click::Close) => self.hide_finder(),
            Some(finder::Click::Edit) => self.edit(ctx),
            Some(finder::Click::Delete) => {
                self.slots.delete_current();
                finder.refresh_slot(&self.slots, self.slots.active(), &mut ctx.state.assets);
                finder.set_mode(Mode::Live);
            }
            Some(finder::Click::Help) => ctx.emit(Event::ClientLink(HELP_LINK.into())),
            Some(finder::Click::Release) => self.take_photo(ctx),
            Some(finder::Click::Photo(index)) => {
                finder.set_mode(Mode::Live);
                finder.show_photo(&self.slots, index, &mut ctx.state.assets);
                self.slots.activate(index);
                finder.mark_active(index);
            }
            Some(finder::Click::ChooseSlot(index)) => {
                self.slots.activate(index);
                finder.mark_active(index);
                finder.set_mode(Mode::Live);
            }
            None => {}
        }
    }

    pub(super) fn window(&self, part: Part) -> Option<&Window> {
        match part {
            Part::Finder => self.finder.as_ref().map(|f| &f.window),
            Part::Lab => self.lab.as_ref().map(|l| &l.window),
            Part::Dialog => self.dialog.as_ref().map(|d| &d.window),
        }
        .filter(|w| w.visible)
    }

    pub(super) fn window_mut(&mut self, part: Part) -> Option<&mut Window> {
        match part {
            Part::Finder => self.finder.as_mut().map(|f| &mut f.window),
            Part::Lab => self.lab.as_mut().map(|l| &mut l.window),
            Part::Dialog => self.dialog.as_mut().map(|d| &mut d.window),
        }
        .filter(|w| w.visible)
    }

    fn part_at(&self, ctx: &Ctx, x: i32, y: i32) -> Option<Part> {
        [Part::Dialog, Part::Lab, Part::Finder].into_iter().find(|&part| self.window(part).is_some_and(|w| w.accepts(&ctx.state.ui, x, y)))
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(part) = self.part_at(ctx, x, y) else { return };
        let path = self.window(part).and_then(|w| w.hit(x, y)).unwrap_or_default();
        match part {
            Part::Dialog => self.click_dialog(ctx, &path, (x, y)),
            Part::Lab if self.drag.is_none_or(|(dragged, ..)| dragged != Part::Lab) => self.click_lab(ctx, &path),
            Part::Lab => {}
            Part::Finder => self.click_finder(ctx, &path),
        }
    }

    pub(super) fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(part) = self.part_at(ctx, x, y) else { return };
        if part == Part::Lab
            && let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.clone())
        {
            let now_ms = ctx.time() * 1000.0;
            if lab.press((x, y), &self.images, &boot.content.ui, &mut env(ctx.state, now_ms)) != Pressed::Elsewhere {
                return;
            }
        }
        if part == Part::Finder
            && let Some(finder) = self.finder.as_mut()
        {
            finder.hover(x, y, true);
        }
        let origin = self.window(part).filter(|w| w.drag_handle(x, y)).map(|w| w.origin);
        self.drag = origin.map(|origin| (part, x - origin.0, y - origin.1));
    }

    pub(super) fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        if let Some((part, dx, dy)) = self.drag
            && let Some(window) = self.window_mut(part)
        {
            window.origin = (x - dx, y - dy);
        }
        if let Some(lab) = self.lab.as_mut().filter(|l| l.window.visible) {
            lab.drag(x);
            lab.window.hover(x, y, false);
        }
        if let Some(finder) = self.finder.as_mut().filter(|f| f.window.visible) {
            finder.hover(x, y, ctx.state.ui.down);
        }
        if let Some(dialog) = self.dialog.as_mut() {
            dialog.window.hover(x, y, false);
        }
    }

    pub(super) fn release(&mut self, ctx: &mut Ctx) {
        self.drag = None;
        let now_ms = ctx.time() * 1000.0;
        if let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.clone()) {
            lab.release(&self.images, &boot.content.ui, &mut env(ctx.state, now_ms));
        }
    }
}
