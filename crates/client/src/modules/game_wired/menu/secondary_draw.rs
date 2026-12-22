use assets::gamedata::Gamedata;
use crate::content::UiContent;
use crate::host::{Ctx, Frame, State};
use crate::windows::WindowPainter;

use super::preview::{HEAD_ONLY, Subject};
use super::secondary::Win;
use super::{Env, WiredMenu};

impl WiredMenu {
    pub(super) fn secondary_hover(&mut self, x: i32, y: i32) {
        if let Some((win, dx, dy)) = self.drag
            && win != Win::Main
            && let Some(w) = self.window_mut(win)
        {
            w.origin = (x - dx, y - dy);
        }
        for win in [Win::Logs, Win::Owners, Win::Holder, Win::Transactions, Win::TransactionDetails] {
            if let Some(w) = self.window_mut(win) {
                w.hover(x, y, false);
            }
        }
        self.transaction_details.hover(x, y);
        if let Some((_, p)) = self.menu.as_mut() {
            p.window.hover(x, y, false);
        }
    }

    pub(super) fn picker_hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        for holder in [true, false] {
            let env = menu_env!(self, ctx);
            let texts = |k: &str| env.loc(k);
            let picker = match holder {
                true => self.holder.as_mut().map(|h| &mut h.picker),
                false => self.view.as_mut().map(|v| v.picker()),
            };
            if let Some(p) = picker
                && p.hover(x, y)
            {
                p.rebuild_popup(&texts);
            }
            if let Some(p) = self.picker_mut(holder).and_then(|p| p.popup.as_mut()) {
                p.hover(x, y, false);
            }
        }
    }

    pub(super) fn secondary_update(&mut self, ctx: &mut Ctx) {
        let mut env = menu_env!(self, ctx);
        self.logs.update(&mut env);
    }

    pub(super) fn secondary_draw(
        &mut self,
        ui: &UiContent,
        gamedata: &Gamedata,
        state: &mut State,
        frame: &mut Frame,
        now: f64,
    ) {
        if let Some(v) = self.logs.view.as_mut().filter(|v| v.is_showing()) {
            v.draw_tables(ui, &mut state.text, now);
            if std::mem::take(&mut v.relayout) {
                crate::windows::autosize(&mut v.window, ui, &mut state.text);
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut v.window, &mut state.ui);
        }
        if let Some(v) = self.owners.view.as_mut().filter(|v| v.is_showing()) {
            v.draw_tables(ui, &mut state.text, now);
            if std::mem::take(&mut v.relayout) {
                crate::windows::autosize(&mut v.window, ui, &mut state.text);
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut v.window, &mut state.ui);
        }
        if let Some(v) = self.transactions.view.as_mut().filter(|v| v.is_showing()) {
            v.draw_tables(ui, &mut state.text, now);
            if std::mem::take(&mut v.relayout) {
                crate::windows::autosize(&mut v.window, ui, &mut state.text);
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut v.window, &mut state.ui);
        }
        self.transaction_details.draw(ui, gamedata, state, frame);
        if let Some(h) = self.holder.as_mut().filter(|h| h.is_showing()) {
            h.draw_tables(ui, &mut state.text, now);
            self.reading.sync(super::NAME, &mut h.window, state.focus.as_ref());
            if std::mem::take(&mut h.relayout) {
                crate::windows::autosize(&mut h.window, ui, &mut state.text);
            }
            let center = [47.0, 47.0];
            let figure = h.preview().map(|(pet, f)| (pet, f.to_string()));
            match figure {
                Some((true, f)) => self.holder_preview.render(state, Subject::Pet(&f), center),
                Some((false, f)) => self.holder_preview.render(state, Subject::Avatar(&f, HEAD_ONLY), center),
                None => self.holder_preview.quads.clear(),
            }
            let slots = [(super::view::PREVIEW_SLOT, self.holder_preview.quads.as_slice())];
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut h.window, &mut state.ui);
        }
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        for holder in [true, false] {
            let popup = match holder {
                true => self.holder.as_mut().and_then(|h| h.picker.popup.as_mut()),
                false => self.view.as_mut().and_then(|v| v.picker().popup.as_mut()),
            };
            if let Some(p) = popup {
                painter.window(p, &mut state.ui);
            }
        }
        if let Some((_, p)) = self.menu.as_mut() {
            painter.window(&mut p.window, &mut state.ui);
        }
    }
}
