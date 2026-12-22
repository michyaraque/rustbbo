use assets::gamedata::Variables;
use proto::messages::GroupSummary;
use ui::skin::State as Look;
use ui::window::{Window, WindowId};

use super::texts::text;
use crate::host::{Ctx, Frame};
use crate::imaging::badge_slots::BadgeSlots;
use crate::windows::dialog::{Dialog, named};
use crate::windows::dropdown::{DropPopup, Menus};
use crate::windows::{WindowPainter, autosize, disable_section};

const VIEW: &str = "group_invitation";
const BADGE: &str = "group_badge";
const ERROR: &str = "error_text";
const SUPPRESS: &str = "suppress_session";
const SUPPRESS_LABEL: &str = "suppress_session_label";
const SCOPE: &str = "suppression_scope";
const ANSWERS: [&str; 2] = ["accept", "reject"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Accept,
    Reject,
    Later,
    Suppressed(Suppression),
    Handled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suppression {
    Nothing,
    ThisRoom,
    Everywhere,
}

pub struct InvitationPopup {
    pub dialog: Dialog,
    badges: BadgeSlots,
    menu: Option<DropPopup>,
    dirty: bool,
}

impl Menus for InvitationPopup {
    const MENUS: &'static [&'static str] = &[SCOPE];

    fn window(&self) -> &Window {
        &self.dialog.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.dialog.window
    }
}

impl InvitationPopup {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?);
        let boot = ctx.state.boot.as_ref()?;
        autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        let mut dialog = Dialog::new(window);
        dialog.place(ctx);
        Some(Self { dialog, badges: BadgeSlots::default(), menu: None, dirty: true })
    }

    pub fn id(&self) -> WindowId {
        self.dialog.window.id()
    }

    pub fn show(&mut self, ctx: &mut Ctx, group: &GroupSummary) {
        let window = &mut self.dialog.window;
        window.caption("group_name", group.name.as_str());
        window.caption("group_description", group.description.as_str());
        window.select(SUPPRESS, false);
        window.show(ERROR, false);
        window.visible = true;
        self.badges.show(BADGE.to_owned(), &group.badge_code);
        self.select(SCOPE, 0);
        self.disable_scope(true);
        self.dirty = true;
        ctx.state.ui.activate(self.id());
    }

    pub fn hide(&mut self) {
        self.menu = None;
        self.dialog.window.visible = false;
        self.dialog.release();
    }

    pub fn show_error(&mut self, code: i32, texts: &Variables) {
        self.dialog.window.show(ERROR, true);
        self.dialog.window.caption(ERROR, text(texts, &format!("groups.result.{code}")));
        self.dirty = true;
    }

    pub fn set_busy(&mut self, busy: bool) {
        for name in ANSWERS {
            if let Some(button) = self.dialog.window.node_mut(name) {
                disable_section(button, busy);
            }
        }
    }

    fn disable_scope(&mut self, disabled: bool) {
        if let Some(scope) = self.dialog.window.node_mut(SCOPE) {
            disable_section(scope, disabled);
        }
    }

    fn is_suppressed(&self) -> bool {
        self.dialog.window.root.find(SUPPRESS).is_some_and(|node| node.state == Look::Selected)
    }

    fn suppression(&mut self) -> Suppression {
        let suppressed = self.is_suppressed();
        self.disable_scope(!suppressed);
        match self.selection(SCOPE) {
            _ if !suppressed => Suppression::Nothing,
            Some(0) => Suppression::ThisRoom,
            Some(1) => Suppression::Everywhere,
            _ => Suppression::Nothing,
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.dialog.hover(x, y);
        if let Some(menu) = self.menu.as_mut() {
            menu.window.hover(x, y, false);
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> Option<Click> {
        if let Some(menu) = self.menu.take() {
            if let Some(index) = menu.picked(x, y) {
                self.select(SCOPE, index);
                return Some(Click::Suppressed(self.suppression()));
            }
            if menu.window.contains(x, y) {
                return Some(Click::Handled);
            }
        }
        let path = crate::windows::panel::clicked(&self.dialog.window, &ctx.state.ui, x, y)?;
        let click = if named(&path, "accept") {
            Click::Accept
        } else if named(&path, "reject") {
            Click::Reject
        } else if named(&path, "later") || crate::windows::panel::is_close(&path) {
            Click::Later
        } else if named(&path, SUPPRESS) || named(&path, SUPPRESS_LABEL) {
            let suppressed = self.is_suppressed();
            self.dialog.window.select(SUPPRESS, !suppressed);
            Click::Suppressed(self.suppression())
        } else {
            if self.menu_at(&path).is_some() {
                self.open_menu(ctx);
            }
            Click::Handled
        };
        Some(click)
    }

    fn open_menu(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        self.menu = DropPopup::open(&boot.content.ui, &mut state.text, &self.dialog.window, SCOPE, state.ui.desktop);
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.dialog.window.visible {
            return;
        }
        self.badges.load(ctx, &mut self.dialog.window.root);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        if std::mem::take(&mut self.dirty) {
            autosize(&mut self.dialog.window, &boot.content.ui, &mut state.text);
        }
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut self.dialog.window, &mut state.ui);
        if let Some(menu) = self.menu.as_mut() {
            painter.window(&mut menu.window, &mut state.ui);
        }
    }
}
