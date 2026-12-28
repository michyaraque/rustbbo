use avatar::compose::{Portrait, Scale};
use render::{Quad, TexRect};

use super::view::{COLORMAP, GHOST, HEIGHTMAP_BITMAP, PREVIEW_BITMAP};
use super::{FloorPlanEditor, sprites};
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::host::{Ctx, Frame};
use crate::imaging::portrait::Faces;
use crate::windows::WindowPainter;

pub(super) fn texture(assets: &mut AssetStore, ui: &UiContent, name: &str) -> Option<TexRect> {
    let tex = assets.peek_image(name);
    if tex.is_none() {
        assets.request_image(name, || ui.url(name));
    }
    tex
}

impl FloorPlanEditor {
    fn build_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(view) = self.view.as_mut() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let white = state.text.white;
        let images = &mut self.images;
        if !images.heightmap_ready {
            let assets = &mut state.assets;
            images.heightmap_ready = sprites::heightmap(
                &self.heightmap_view,
                self.heightmap.zoom(),
                &self.colors,
                white,
                |n| texture(assets, ui, n),
                &mut images.heightmap,
            );
        }
        if !images.preview_ready {
            let assets = &mut state.assets;
            images.preview_ready = sprites::preview(&self.preview, white, |n| texture(assets, ui, n), &mut images.preview);
        }
        if !images.colormap_ready
            && let Some(node) = view.window.root.find(COLORMAP)
        {
            sprites::colormap(&self.colors, white, (node.rect.w, node.rect.h), &mut images.colormap);
            images.colormap_ready = true;
        }
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let portrait = Portrait { scale: Scale::Large, dir: self.ghost_direction as u8, head_only: false };
        images.ghost.clear();
        if let Some(tex) = faces.avatar_image(&mut self.composer, &mut state.compositions, &self.ghost_figure, portrait, true, None) {
            images.ghost.push(Quad::sprite(tex, 0.0, 0.0, false));
            view.set_ghost_size((tex.w as i32, tex.h as i32));
        }
    }

    pub(super) fn paint(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if self.visible() {
            self.build_images(ctx);
        }
        let state = &mut *ctx.state;
        let ui = &boot.content.ui;
        if let Some(view) = self.view.as_mut().filter(|v| v.window.visible) {
            view.set_mode(self.heightmap.mode);
            if view.window.take_resize().is_some() {
                view.sync_scrolls();
            }
            let images = &self.images;
            let slots: [(&str, &[Quad]); 4] = [
                (HEIGHTMAP_BITMAP, &images.heightmap),
                (PREVIEW_BITMAP, &images.preview),
                (COLORMAP, &images.colormap),
                (GHOST, &images.ghost),
            ];
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut view.window, &mut state.ui);
        }
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        if let Some(dialog) = self.import.as_mut() {
            if std::mem::take(&mut dialog.raise) {
                state.ui.activate(dialog.window.id());
            }
            painter.window(&mut dialog.window, &mut state.ui);
        }
        if let Some(popup) = self.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
