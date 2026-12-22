use proto::messages::SearchResults;

use super::search;
use super::tracking::{search_extra, track};
use super::view::NavigatorView;
use super::{DEFAULT_CODE, Navigator, text};
use crate::host::Ctx;

const SEARCH_RETRY: f64 = 5.0;
const BUSY_MASK: &str = "search_waiting_for_results_mask";
const RESULTS: &str = "block_results";

impl Navigator {
    pub(super) fn search(&mut self, ctx: &mut Ctx, code: &str, filter: &str) {
        self.visible = true;
        self.searched_at = Some(ctx.time());
        self.set_busy(ctx, true);
        match self.cache.get(&search::key(code, filter), ctx.time()) {
            Some(cached) => self.show_results(ctx, cached),
            None => {
                ctx.send("NewNavigatorSearch", |w| {
                    w.str(code).str(filter);
                });
                self.last = Some((code.to_string(), filter.to_string()));
                track(ctx, "search", "Search", &search_extra(code, filter), 0);
            }
        }
    }

    pub(super) fn search_last(&mut self, ctx: &mut Ctx) {
        let (code, filter) = self.last.clone().unwrap_or_else(|| (DEFAULT_CODE.into(), String::new()));
        self.cache.remove(&search::key(&code, &filter));
        self.search(ctx, &code, &filter);
    }

    pub(super) fn go_back(&mut self, ctx: &mut Ctx) {
        if let Some((code, filter)) = self.history.back() {
            self.from_history = true;
            self.search(ctx, &code, &filter);
        }
        track(ctx, "browse.back", "Results", "", 0);
    }

    pub(super) fn show_results(&mut self, ctx: &mut Ctx, results: SearchResults) {
        self.searched_at = None;
        if !self.from_history {
            self.history.push(&results.code, &results.filter);
        }
        self.from_history = false;
        self.cache.put(search::key(&results.code, &results.filter), results.clone(), ctx.time());
        self.last = Some((results.code.clone(), results.filter.clone()));
        self.typed = NavigatorView::parse_filter(&results.filter).1.to_string();
        self.results = Some(results);
        self.rendered = false;
        if self.visible {
            self.present(ctx);
        }
    }

    pub(super) fn present(&mut self, ctx: &mut Ctx) {
        self.ensure_view(ctx);
        self.render(ctx);
        self.rendered = self.view.is_some();
        self.set_busy(ctx, false);
        self.room_popup = None;
    }

    pub(super) fn set_busy(&mut self, ctx: &Ctx, busy: bool) {
        self.busy = busy;
        let Some(view) = self.view.as_mut() else { return };
        let title = if busy { text(ctx, "navigator.title.is.busy", "") } else { text(ctx, "navigator.title", "") };
        view.window.root.set_caption(&title);
        view.window.show(BUSY_MASK, busy);
        if let Some(results) = view.window.node_mut(RESULTS) {
            results.set_loading(busy);
        }
    }

    pub(super) fn toggle(&mut self, ctx: &mut Ctx) {
        if let Some(id) = self.view.as_ref().filter(|_| self.visible).map(|v| v.window.id())
            && ctx.state.ui.hidden_by_others(id)
        {
            return ctx.state.ui.activate(id);
        }
        self.visible = !self.visible;
        if !self.visible {
            self.room_popup = None;
            return;
        }
        self.reveal(ctx);
        if self.searched_at.is_none_or(|at| ctx.time() - at >= SEARCH_RETRY) {
            self.search_last(ctx);
        }
    }

    pub(super) fn open(&mut self, ctx: &mut Ctx, at: Option<(i32, i32)>) {
        self.visible = true;
        self.requested_at = at;
        self.reveal(ctx);
    }

    pub(super) fn reveal(&mut self, ctx: &mut Ctx) {
        self.ensure_view(ctx);
        if self.results.is_some() {
            if !self.rendered {
                self.present(ctx);
            }
        } else if !self.busy {
            self.search(ctx, DEFAULT_CODE, "");
        }
    }
}
