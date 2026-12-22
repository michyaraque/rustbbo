use render::Quad;
use ui::window::Window;

use super::confirm::IMAGE_SLOT;
use super::offer::MarketOffer;
use super::{Market, Widget, own, public};
use crate::host::{Ctx, Frame};
use crate::imaging::furni_image::thumbnail;
use crate::windows::WindowPainter;

impl Market {
    fn icon_requests(&self) -> Vec<(String, MarketOffer)> {
        let mut out = Vec::new();
        match &self.widget {
            Some(Widget::Public(w)) => {
                if let Some(offers) = &self.offers {
                    out.extend(offers.iter().enumerate().map(|(i, o)| (format!("{}{i}", public::IMAGE_PREFIX), o.clone())));
                }
                if let Some(detail) = &w.detail {
                    out.push((public::DETAIL_IMAGE.to_string(), detail.clone()));
                }
            }
            Some(Widget::Own(_)) => {
                if let Some(own) = &self.own {
                    out.extend(own.iter().map(|o| (format!("{}{}", own::IMAGE_PREFIX, o.offer_id), o.clone())));
                }
            }
            Some(Widget::Private(w)) => out.extend(w.image_slots()),
            None => {}
        }
        out
    }

    pub fn prepare(&mut self, ctx: &mut Ctx, window: &Window) {
        if self.widget.is_none() && self.confirm.is_none() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let requests = self.icon_requests();
        self.slots.resize_with(requests.len(), Default::default);
        for (slot, (name, offer)) in self.slots.iter_mut().zip(requests) {
            slot.1.clear();
            let size = window.rect_of(&name).map_or([40.0, 40.0], |r| [r.w as f32, r.h as f32]);
            slot.0 = name;
            if let Some(class) = offer.class(gamedata) {
                thumbnail(&mut ctx.state.assets, gamedata, &class, [size[0] / 2.0, size[1] / 2.0], &mut slot.1);
            }
        }
        self.chart.refresh(&ctx.state.assets);
        self.confirm_image.clear();
        if let Some(c) = self.confirm.as_ref()
            && let Some(rect) = c.window.rect_of(IMAGE_SLOT)
            && let Some(class) = c.offer.class(gamedata)
        {
            let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
            thumbnail(&mut ctx.state.assets, gamedata, &class, center, &mut self.confirm_image);
        }
    }

    pub fn slots(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        let chart = self.widget.as_ref().filter(|w| matches!(w, Widget::Public(_))).map(|_| (public::CHART, self.chart.quads.as_slice()));
        self.slots.iter().map(|(n, q)| (n.as_str(), q.as_slice())).chain(chart)
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some(c) = self.confirm.as_mut() {
            c.window.hover(x, y, false);
        }
        if let Some(p) = self.popup.as_mut() {
            p.window.hover(x, y, false);
        }
    }

    pub fn draw_overlays(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        if let Some(c) = self.confirm.as_mut() {
            crate::windows::autosize(&mut c.window, ui, &mut state.text);
            let slots: [(&str, &[Quad]); 1] = [(IMAGE_SLOT, &self.confirm_image)];
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut c.window, &mut state.ui);
        }
        if let Some(p) = self.popup.as_mut() {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut p.window, &mut state.ui);
        }
    }

    pub fn has_overlays(&self) -> bool {
        self.confirm.is_some() || self.popup.is_some()
    }
}
