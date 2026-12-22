use render::Quad;

use super::confirm::IMAGE_SLOT;
use super::mode::CatalogType;
use super::view::{CANVAS, CatalogView, TEASER};
use super::{Catalog, NAME, SEARCH_FIELD, VOUCHER_FIELD, gift, spaces};
use crate::host::{Boot, Ctx, Frame, State};
use crate::session::activity_points::CurrencyIcons;
use crate::windows::{WindowPainter, autosize};

const BUILDER_TITLE: &str = "builder.catalog.title";

impl Catalog {
    pub(super) fn draw_window(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if self.view.is_none() {
            let Some(view) = self.build_view(ctx.state, &boot) else {
                log::warn!("catalogue window layout is incomplete");
                self.visible = false;
                return;
            };
            self.builder_seen = None;
            self.view = Some(view);
            self.rebuild_tabs(ctx);
            if self.page.is_some() {
                self.show_page(ctx);
            }
        }
        if std::mem::take(&mut self.dirty)
            && let Some(view) = self.view.as_mut()
        {
            let ui = &boot.content.ui;
            view.page_texts.typeset(&mut view.window, ui, &mut ctx.state.text);
            autosize(&mut view.window, ui, &mut ctx.state.text);
            view.place_song_description();
        }
        self.prepare_widgets(ctx);
        self.draw_images(ctx);
        self.draw_gift_images(ctx);
        if self.mode == CatalogType::Normal {
            self.special.draw(ctx);
        }
        if let Some(view) = self.view.as_ref().filter(|_| self.mode == CatalogType::Normal) {
            self.market.prepare(ctx, &view.window);
            self.club.prepare(ctx, &view.window);
        }
        self.sync_fields(ctx.state);
        if self.visible && self.view.is_some() {
            self.paint_window(ctx.state, &boot, frame);
            self.draw_widgets(ctx, frame);
        }
    }

    fn build_view(&self, state: &mut State, boot: &Boot) -> Option<CatalogView> {
        let builder = self.mode == CatalogType::Builder;
        let mut view = CatalogView::new(&boot.content.ui.catalog, state.overlays()?, builder)?;
        let screen = state.screen.size();
        let size = (view.window.root.rect.w, view.window.root.rect.h);
        view.window.origin = self.position.unwrap_or(((screen.0 - size.0) / 2, (screen.1 - size.1) / 2));
        if builder {
            let title = boot.gamedata.texts.get(BUILDER_TITLE).unwrap_or_default();
            if let Some(label) = view.window.root.find_tag_mut("_TITLE") {
                label.caption = title.clone();
            }
            view.window.root.caption = title;
        }
        view.currency = CurrencyIcons::new(boot.gamedata.clone());
        Some(view)
    }

    fn sync_fields(&mut self, state: &State) {
        let Some(view) = self.view.as_mut() else { return };
        view.set_loading(self.loading.is_some());
        self.market.mark_loading(&mut view.window);
        if let Some(rotatable) = self.rotatable {
            view.set_rotatable(rotatable);
        }
        let typed = |field| state.focus.as_ref().filter(|focus| focus.is(NAME, field)).map(|focus| focus.text.as_str());
        let search = typed(SEARCH_FIELD);
        view.set_search(search.unwrap_or(&self.search.query), search.is_some());
        let voucher = typed(VOUCHER_FIELD);
        if let Some(text) = voucher {
            text.clone_into(&mut self.voucher);
        }
        view.set_voucher(&self.voucher, voucher.is_some());
    }

    fn paint_window(&mut self, state: &mut State, boot: &Boot, frame: &mut Frame) {
        let Some(view) = self.view.as_mut() else { return };
        let ui = &boot.content.ui;
        self.position = Some(view.window.origin);
        let mut slots: Vec<(&str, &[Quad])> = self.drawings.slots().collect();
        slots.push((CANVAS, self.canvas.quads()));
        slots.push((TEASER, self.trophy_image.quads()));
        slots.push((spaces::CANVAS, self.spaces_image.quads()));
        slots.extend(self.market.slots());
        if self.mode == CatalogType::Normal {
            self.special.slots(&mut slots);
        }
        let club = &mut self.club;
        let texts = match self.mode {
            CatalogType::Normal => club.html.quads(&view.window, &mut state.text),
            CatalogType::Builder => view.status.quads(&view.window, &mut state.text),
        };
        let texts = view.page_texts.quads_after(texts, &view.window, &mut state.text);
        slots.extend(club.icons.slots());
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .with_filters(self.room.filters())
            .with_content(texts)
            .window(&mut view.window, &mut state.ui);
        if let Some(popup) = self.room_ads.popup_mut() {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(popup, &mut state.ui);
        }
    }

    pub(super) fn draw_dialogs(&mut self, ctx: &mut Ctx, boot: &Boot, frame: &mut Frame) {
        let ui = &boot.content.ui;
        if let Some(confirmation) = self.confirmation.as_ref() {
            self.confirmation_drawing.draw(boot, ctx.state, &confirmation.window);
        }
        self.market.draw_overlays(ctx, frame);
        self.club.draw_overlays(ctx, frame);
        let now = ctx.time();
        let state = &mut *ctx.state;
        if let Some(confirmation) = self.confirmation.as_mut() {
            confirmation.animate_raffle(now);
            autosize(&mut confirmation.window, ui, &mut state.text);
            let drawn = self.confirmation_drawing.slots().next().map_or(self.product_image.quads(), |(_, quads)| quads);
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&[(IMAGE_SLOT, drawn)])
                .window(&mut confirmation.window, &mut state.ui);
        }
        if let Some(gift) = self.gift.as_mut() {
            autosize(&mut gift.window, ui, &mut state.text);
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&[(gift::BOX_IMAGE, self.gift_box.as_slice()), (gift::AVATAR_IMAGE, self.gift_head.as_slice())])
                .window(&mut gift.window, &mut state.ui);
        }
    }
}
