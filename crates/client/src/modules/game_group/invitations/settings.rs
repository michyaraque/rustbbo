use ui::window::Window;

use crate::host::{Ctx, Frame};
use crate::windows::dialog::Dialog;
use crate::windows::dropdown::{DropPopup, Menus};
use crate::windows::{WindowPainter, autosize, disable_section, panel};

const VIEW: &str = "group_invitation_settings";
const MODE: &str = "invitation_mode";

pub struct SettingsWindow {
    pub dialog: Dialog,
    menu: Option<DropPopup>,
    mode: Option<usize>,
    waiting: bool,
}

impl Menus for SettingsWindow {
    const MENUS: &'static [&'static str] = &[MODE];

    fn window(&self) -> &Window {
        &self.dialog.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.dialog.window
    }
}

impl SettingsWindow {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?);
        let boot = ctx.state.boot.as_ref()?;
        autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        Some(Self { dialog: Dialog::new(window), menu: None, mode: None, waiting: false })
    }

    pub fn show(&mut self, ctx: &mut Ctx) {
        self.dialog.window.visible = true;
        ctx.state.ui.activate(self.dialog.window.id());
    }

    pub fn hide(&mut self) {
        self.menu = None;
        self.dialog.window.visible = false;
        self.dialog.release();
    }

    pub fn set_waiting(&mut self, waiting: bool) {
        self.waiting = waiting;
        let disabled = waiting || self.mode.is_none();
        if let Some(menu) = self.dialog.window.node_mut(MODE) {
            disable_section(menu, disabled);
        }
    }

    pub fn receive(&mut self, result_code: i32, mode: i32) {
        if result_code == 0 {
            self.mode = usize::try_from(mode).ok();
        }
        if let Some(mode) = self.mode {
            self.select(MODE, mode);
        }
        self.set_waiting(false);
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.dialog.hover(x, y);
        if let Some(menu) = self.menu.as_mut() {
            menu.window.hover(x, y, false);
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> Option<Option<usize>> {
        if let Some(menu) = self.menu.take() {
            if let Some(index) = menu.picked(x, y) {
                self.select(MODE, index);
                let changed = !self.waiting && self.mode.is_some_and(|mode| mode != index);
                return Some(changed.then_some(index));
            }
            if menu.window.contains(x, y) {
                return Some(None);
            }
        }
        let path = panel::clicked(&self.dialog.window, &ctx.state.ui, x, y)?;
        if panel::is_close(&path) {
            self.hide();
        } else if self.menu_at(&path).is_some() {
            let state = &mut *ctx.state;
            if let Some(boot) = state.boot.as_ref() {
                self.menu = DropPopup::open(&boot.content.ui, &mut state.text, &self.dialog.window, MODE, state.ui.desktop);
            }
        }
        Some(None)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.dialog.window.visible {
            return;
        }
        self.dialog.place(ctx);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut self.dialog.window, &mut state.ui);
        if let Some(menu) = self.menu.as_mut() {
            painter.window(&mut menu.window, &mut state.ui);
        }
    }
}
