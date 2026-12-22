use super::lab::{Locks, PhotoLab};
use super::{AVAILABLE_EFFECTS, Camera, EFFECTS_ENABLED, effects, env};
use crate::host::Ctx;

const LEVEL_CAPTION: &str = "camera.effect.required.level";

impl Camera {
    pub(super) fn close_lab(&mut self, ctx: &mut Ctx) {
        self.dialog = None;
        if let Some(mut lab) = self.lab.take() {
            lab.dispose(&mut ctx.state.assets);
        }
    }

    pub(super) fn edit(&mut self, ctx: &mut Ctx) {
        self.hide_finder();
        let (Some(photo), Some(boot)) = (self.slots.current().cloned(), ctx.state.boot.clone()) else { return };
        let (screen, now_ms) = (ctx.state.screen.size(), ctx.time() * 1000.0);
        let lab = PhotoLab::new(&boot.content.ui, photo, &mut env(ctx.state, now_ms), screen);
        ctx.state.ui.activate(lab.window.id());
        self.lab = Some(lab);
        if !boot.gamedata.variables.boolean(EFFECTS_ENABLED) {
            self.open_purchase(ctx, &boot);
        }
    }

    pub(super) fn build_lab(&mut self, ctx: &mut Ctx) {
        let level = self.level();
        let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.as_ref()) else { return };
        if lab.is_built() || !self.images.finished() {
            return;
        }
        let names = boot.gamedata.variables.get(AVAILABLE_EFFECTS).unwrap_or_default();
        let texts = &boot.gamedata.texts;
        let caption = texts.get(LEVEL_CAPTION).unwrap_or_else(|| LEVEL_CAPTION.into());
        let template = &boot.content.ui.camera.filter_button.root;
        let locks = Locks { level, caption: &caption };
        lab.build(template, effects::available(&names), &self.images, locks, |key| texts.get(key), &mut ctx.state.assets);
    }
}
