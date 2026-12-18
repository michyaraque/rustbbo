use proto::messages::{NavigatorWindowPreferences, SetNewNavigatorWindowPreferences};

use super::prefs::{Geometry, Restore, keep_inside};
use super::tracking::track;
use super::view::NavigatorView;
use super::{NAME, Navigator, SEARCH_FIELD};
use crate::host::{Ctx, Frame};
use crate::windows::WindowPainter;

fn geometry(view: &NavigatorView) -> Geometry {
    let bounds = view.window.bounds();
    Geometry { x: bounds.x, y: bounds.y, width: bounds.w, height: bounds.h, left_pane: view.left_pane_visible() }
}

fn place(view: &mut NavigatorView, x: i32, y: i32) {
    let r = view.window.root.rect;
    view.window.origin = (x - r.x, y - r.y);
}

fn center(view: &mut NavigatorView, screen: (i32, i32)) {
    let b = view.window.root.rect;
    place(view, (screen.0 - b.w) / 2, (screen.1 - b.h) / 2);
}

fn restore(view: &mut NavigatorView, restore: Restore) {
    if restore.show_left_pane {
        view.set_left_pane(true);
    }
    place(view, restore.x, restore.y);
    let width = view.window.root.rect.w;
    view.window.root.resize(width, restore.height);
    view.window.arrange();
}

impl Navigator {
    pub(super) fn receive_preferences(&mut self, prefs: &NavigatorWindowPreferences) {
        match self.view.as_mut().filter(|_| self.placed) {
            Some(view) => {
                view.set_left_pane(!prefs.left_pane_hidden);
                restore(view, Restore { x: prefs.x, y: prefs.y, height: prefs.height, show_left_pane: false });
            }
            None => self.prefs.store(prefs),
        }
    }

    pub(super) fn update_preferences(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(view) = self.view.as_mut().filter(|_| self.placed) else { return };
        if !self.prefs.advance(dt) {
            return;
        }
        let screen = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        let g = geometry(view);
        let (x, y) = keep_inside(g.x, g.y, g.width, g.height, screen);
        place(view, x, y);
        let Some(prefs) = self.prefs.due(geometry(view)) else { return };
        ctx.post(&SetNewNavigatorWindowPreferences(prefs));
        track(ctx, "windowsettings", "Interface", &format!("{} x {}", prefs.width, prefs.height), 0);
    }

    pub(super) fn draw_navigator(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.visible {
            return;
        }
        self.ensure_view(ctx);
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (self.view.as_mut(), state.boot.as_ref()) else { return };
        if !self.placed {
            let screen = (state.screen.width as i32, state.screen.height as i32);
            center(view, screen);
            if let Some(saved) = self.prefs.created(geometry(view)) {
                restore(view, saved);
                center(view, screen);
            }
            self.placed = true;
        }
        match state.focus.as_ref().filter(|f| f.is(NAME, SEARCH_FIELD)) {
            Some(focus) => {
                self.typed.clone_from(&focus.text);
                view.set_search_text(&focus.text, true);
            }
            None => view.set_search_text(&self.typed, false),
        }
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut view.window, &mut state.ui);
        if let Some(popup) = self.filter_popup.as_mut() {
            painter.window(popup, &mut state.ui);
        }
        if let Some(popup) = self.room_popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
