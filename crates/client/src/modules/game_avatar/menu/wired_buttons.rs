use proto::messages::WiredClickUserResponse;

use super::wired;
use super::{AvatarMenu, Kind};
use crate::engine::pick::Target;
use crate::host::{Ctx, Frame};
use crate::widgets::context_menu::locate;
use crate::windows::WindowPainter;

impl AvatarMenu {
    pub(super) fn hide_wired(&mut self) {
        if let Some(w) = self.wired.as_mut() {
            w.hide();
        }
    }

    pub(super) fn wired_index(&self) -> Option<i32> {
        self.wired.as_ref().and_then(|w| w.index)
    }

    fn has_visible_buttons(&self) -> bool {
        self.window.as_ref().and_then(|w| w.root.find("buttons")).is_some_and(|l| l.children.iter().any(|c| c.visible))
    }

    pub(super) fn wired_click(&mut self, ctx: &mut Ctx, response: &WiredClickUserResponse) {
        let index = response.index;
        if ctx.state.selected != Some(Target::Unit(index)) {
            return;
        }
        if self.wired_index() == Some(index) {
            self.hide_wired();
            self.wait = wired::Wait::on(index);
        }
        if let Some(response) = self.wait.answered(response.clone()) {
            self.answer(ctx, &response);
        }
    }

    pub(super) fn answer(&mut self, ctx: &mut Ctx, response: &WiredClickUserResponse) {
        let index = response.index;
        if response.menu.is_empty() {
            if response.open_menu {
                self.open(ctx, index);
            }
            return;
        }
        self.open(ctx, index);
        if self.kind != Kind::Bot && (self.unit != Some(index) || self.window.is_none()) {
            return;
        }
        self.name_tag = None;
        let normal = response.open_menu && self.kind != Kind::Bot && (self.kind != Kind::RentableBot || self.has_visible_buttons());
        let name = ctx.state.units.get(index).map(|u| u.info.name.clone()).unwrap_or_default();
        let clearance = self.clearance();
        self.window = None;
        self.unit = None;
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let caption = normal.then(|| boot.gamedata.texts.get(wired::NORMAL_KEY).unwrap_or_default());
        let menu = self.wired.get_or_insert_with(|| wired::WiredAvatarMenu::new(&boot.content.ui));
        menu.show(&boot.content.ui, &mut state.text, wired::Subject { index, name: &name, clearance }, &response.menu, caption.as_deref());
    }

    pub(super) fn click_wired(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(w) = self.wired.as_ref().filter(|w| w.index.is_some() && w.menu.window.accepts(&ctx.state.ui, x, y)) else { return false };
        match w.clicked(x, y) {
            Some(wired::Choice::Selected(selected)) => {
                self.hide_wired();
                ctx.post(&selected);
            }
            Some(wired::Choice::Normal(index)) => {
                self.hide_wired();
                self.open(ctx, index);
            }
            None => {}
        }
        true
    }

    pub(super) fn draw_wired(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(index) = self.wired_index() else { return };
        let state = &mut *ctx.state;
        let (Some(boot), Some(w)) = (state.boot.as_ref(), self.wired.as_mut()) else { return };
        let Some(rect) = locate::unit(state, index) else {
            w.hide();
            return;
        };
        w.place(rect);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut w.menu.window, &mut state.ui);
    }
}
