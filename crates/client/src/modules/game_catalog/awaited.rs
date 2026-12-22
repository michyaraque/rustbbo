use super::Catalog;
use super::mode::CatalogType;
use crate::host::Ctx;

const PATIENCE: f64 = 5.0;
const MOST_PATIENCE: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Request<T> {
    subject: T,
    asked: f64,
    patience: f64,
}

impl<T> Request<T> {
    fn is_late(&self, now: f64) -> bool {
        now - self.asked >= self.patience
    }
}

#[derive(Debug)]
pub struct Awaited<T = ()> {
    request: Option<Request<T>>,
}

impl<T> Default for Awaited<T> {
    fn default() -> Self {
        Self { request: None }
    }
}

impl<T: Copy> Awaited<T> {
    pub fn ask(&mut self, subject: T, now: f64) {
        self.request = Some(Request { subject, asked: now, patience: PATIENCE });
    }

    pub fn answered(&mut self) {
        self.request = None;
    }

    pub fn is_asked(&self) -> bool {
        self.request.is_some()
    }

    fn ask_again(&mut self, now: f64) -> Option<T> {
        let request = self.request.as_mut().filter(|request| request.is_late(now))?;
        request.asked = now;
        request.patience = (request.patience * 2.0).min(MOST_PATIENCE);
        Some(request.subject)
    }
}

impl Catalog {
    pub(super) fn request_index(&mut self, ctx: &mut Ctx) {
        self.index_awaited.ask((), ctx.time());
        self.send_index_request(ctx);
    }

    fn send_index_request(&self, ctx: &mut Ctx) {
        let mode = self.mode.wire();
        ctx.send("GetCatalogIndex", |w| {
            w.str(mode);
        });
    }

    pub(super) fn request_page(&mut self, ctx: &mut Ctx, page_id: i32, offer_id: i32) {
        self.loading = Some(page_id);
        self.page_awaited.ask(offer_id, ctx.time());
        self.send_page_request(ctx, page_id, offer_id);
    }

    fn send_page_request(&self, ctx: &mut Ctx, page_id: i32, offer_id: i32) {
        let mode = self.mode.wire();
        ctx.send("GetCatalogPage", |w| {
            w.int(page_id).int(offer_id).str(mode);
        });
    }

    pub(super) fn insist(&mut self, ctx: &mut Ctx) {
        for mode in [self.mode, self.other()] {
            if self.is_kept_waiting(mode) {
                self.in_mode(ctx, mode, Self::ask_again);
            }
        }
    }

    fn is_kept_waiting(&self, mode: CatalogType) -> bool {
        if mode == self.mode {
            self.visible && (self.navigation.is_none() || self.loading.is_some())
        } else {
            self.parked.is_kept_waiting()
        }
    }

    fn ask_again(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        if self.navigation.is_none() {
            if self.index_awaited.ask_again(now).is_some() {
                ctx.state.net.remarks.push(format!("the index of the {} shop was not answered, asked again", self.mode.wire()));
                self.send_index_request(ctx);
            }
        } else if let Some(page_id) = self.loading
            && let Some(offer_id) = self.page_awaited.ask_again(now)
        {
            ctx.state.net.remarks.push(format!("page {page_id} of the {} shop was not answered, asked again", self.mode.wire()));
            self.send_page_request(ctx, page_id, offer_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_answers_is_asked_again_less_and_less_often() {
        let mut awaited = Awaited::default();
        assert_eq!(awaited.ask_again(100.0), None);
        awaited.ask(7, 100.0);
        let asked: Vec<i32> = (100..300).filter(|now| awaited.ask_again(f64::from(*now)) == Some(7)).collect();
        assert_eq!(asked, [105, 115, 135, 175, 235, 295]);
        awaited.answered();
        assert!(!awaited.is_asked() && awaited.ask_again(1000.0).is_none());
    }
}
