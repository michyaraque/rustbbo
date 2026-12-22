use render::Quad;
use ui::window::Window;

use super::form::{Caption, Control, ControlId, Form, Pick};
use super::hit::Hit;
use super::layout::{Layouter, SCROLL_VIEW, Scroll};
use super::style::WiredStyle;
use super::{ClientEnv, WHEEL_STEP, scroll_offset, set_scroll_offset};
use crate::host::{Ctx, Focus, Frame};
use crate::windows::WindowPainter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormEvent {
    Closed,
    Saved,
    Pressed(ControlId),
    Changed(ControlId),
}

pub struct FormWindow {
    pub form: Form,
    pub title: Caption,
    owner: &'static str,
    field: &'static str,
    width: i32,
    scroll: Option<Scroll>,
    window: Option<Window>,
    menu: Option<(ControlId, Window)>,
    focused: Option<ControlId>,
    drag: Option<(i32, i32)>,
    visible: bool,
    dirty: bool,
    activate: bool,
    start: Start,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Centre { dx: i32 },
    At((i32, i32)),
}

impl FormWindow {
    pub fn new(form: Form, (owner, field): (&'static str, &'static str), width: i32, scroll: Option<Scroll>) -> Self {
        Self {
            form,
            title: Caption::Raw(String::new()),
            owner,
            field,
            width,
            scroll,
            window: None,
            menu: None,
            focused: None,
            drag: None,
            visible: false,
            dirty: true,
            activate: false,
            start: Start::Centre { dx: 0 },
        }
    }

    pub fn set_start(&mut self, start: Start) {
        self.start = start;
    }

    pub fn window(&self) -> Option<&Window> {
        self.shown()
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn show(&mut self) {
        if !self.visible {
            self.window = None;
        }
        self.visible = true;
        self.dirty = true;
        self.activate = true;
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        self.visible = false;
        self.menu = None;
        self.drag = None;
        self.blur(ctx);
    }

    pub fn refresh(&mut self) {
        self.dirty = true;
    }

    fn blur(&mut self, ctx: &mut Ctx) {
        self.focused = None;
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(self.owner, self.field)) {
            ctx.state.focus = None;
        }
    }

    fn shown(&self) -> Option<&Window> {
        self.window.as_ref().filter(|_| self.visible)
    }

    pub fn update(&mut self, ctx: &mut Ctx) {
        let Some(id) = self.focused else { return };
        let Some(text) = ctx.state.focus.as_ref().filter(|f| f.is(self.owner, self.field)).map(|f| f.text.clone()) else {
            self.focused = None;
            self.dirty = true;
            return;
        };
        let accepted = match self.form.control_mut(id) {
            Some(Control::Input(input)) if input.text != text => {
                input.type_text(&text);
                input.text.clone()
            }
            Some(Control::Number(number)) if number.text != text => {
                let allowed: String = text.chars().filter(|&c| number.allows(c)).collect();
                number.edit(&allowed);
                allowed
            }
            _ => return,
        };
        if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.text != accepted) {
            focus.text = accepted;
        }
        self.dirty = true;
    }

    pub fn submit(&mut self, ctx: &mut Ctx, focus: &Focus) {
        let area = self.focused.and_then(|id| self.form.input(id)).is_some_and(|t| t.area.is_some());
        if area
            && focus.is(self.owner, self.field)
            && let Some(f) = ctx.state.focus.as_mut()
        {
            f.insert("\r");
        }
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        self.drag = self
            .shown()
            .filter(|w| w.accepts(&ctx.state.ui, x, y) && w.drag_handle(x, y))
            .map(|w| (x - w.origin.0, y - w.origin.1));
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some((_, menu)) = self.menu.as_mut() {
            menu.hover(x, y, false);
        }
        let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            window.origin = (x - dx, y - dy);
        }
        window.hover(x, y, false);
        let over = match window.hit(x, y).and_then(|p| Hit::from_path(&p)) {
            Some(Hit::Rule(id, part)) => Some((id, part)),
            _ => None,
        };
        for (i, control) in self.form.controls.iter_mut().enumerate() {
            if let Control::Rule(rule) = control {
                self.dirty |= rule.hover(over.filter(|(id, _)| id.0 == i).map(|(_, part)| part));
            }
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32) {
        let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
        if window.rect_of(SCROLL_VIEW).is_some_and(|r| r.contains(x, y)) {
            let current = scroll_offset(window);
            set_scroll_offset(window, current - steps * WHEEL_STEP);
        }
    }

    fn click_menu(&mut self, x: i32, y: i32) -> Option<Option<FormEvent>> {
        let (id, menu) = self.menu.take()?;
        if !menu.contains(x, y) {
            return None;
        }
        let picked = crate::windows::dropdown::picked(&menu, x, y).and_then(|i| self.form.dropdown_mut(id).map(|d| d.pick(i)));
        self.dirty = true;
        Some((picked == Some(Pick::Changed)).then_some(FormEvent::Changed(id)))
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> Option<FormEvent> {
        if let Some(event) = self.click_menu(x, y) {
            return event;
        }
        let hit = self.shown().filter(|w| w.accepts(&ctx.state.ui, x, y))?.hit(x, y).and_then(|p| Hit::from_path(&p))?;
        if hit.control().is_some_and(|id| !self.form.enabled_controls().contains(&id)) {
            return None;
        }
        match hit {
            Hit::Close | Hit::Cancel => Some(FormEvent::Closed),
            Hit::Save => Some(FormEvent::Saved),
            Hit::Button(id) => Some(FormEvent::Pressed(id)),
            Hit::Input(id) => {
                let text = self.form.input(id).filter(|t| !t.disabled && !t.readonly)?.text.clone();
                self.focused = Some(id);
                ctx.state.focus = Some(Focus::new(self.owner, self.field, text));
                self.dirty = true;
                None
            }
            Hit::Number(id) => {
                let text = self.form.number(id)?.text.clone();
                self.focused = Some(id);
                ctx.state.focus = Some(Focus::new(self.owner, self.field, text));
                self.dirty = true;
                None
            }
            Hit::Radio(id, option) => {
                let radio = self.form.radio_mut(id).filter(|r| !r.is_disabled(option))?;
                radio.select(option);
                self.dirty = true;
                Some(FormEvent::Changed(id))
            }
            Hit::Rule(id, part) => {
                if let Some(Control::Rule(rule)) = self.form.control_mut(id) {
                    rule.press(part);
                }
                Some(FormEvent::Pressed(id))
            }
            Hit::Check(id, option) => {
                let checks = self.form.checks_mut(id)?;
                let on = checks.get(option);
                checks.set(option, !on);
                self.dirty = true;
                Some(FormEvent::Changed(id))
            }
            Hit::Expand(id) => {
                if let Some(Control::Expand(open)) = self.form.control_mut(id) {
                    *open = !*open;
                }
                self.dirty = true;
                None
            }
            Hit::Dropdown(id) => {
                self.open_menu(ctx, id);
                None
            }
            _ => None,
        }
    }

    fn open_menu(&mut self, ctx: &mut Ctx, id: ControlId) {
        let name = Hit::Dropdown(id).name();
        let (Some(boot), Some(window)) = (ctx.state.boot.clone(), self.window.as_ref()) else { return };
        let (Some(dropdown), Some(node), Some(at)) = (self.form.dropdown(id), window.root.find(&name), window.rect_of(&name)) else { return };
        let list = crate::windows::drop_list(&boot.content.ui, &mut ctx.state.text, node, at, dropdown.index(), ctx.state.ui.desktop);
        self.menu = Some((id, list));
    }

    fn rebuild(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let mut env = ClientEnv {
            ui,
            text: &mut state.text,
            assets: &mut state.assets,
            texts: &boot.gamedata.texts,
            views: &mut state.views,
            pending: false,
        };
        let style = WiredStyle::new(self.form.style, self.form.style.template(&ui.wired_styles))
            .with_scroll_list(&ui.wired_scroll_list.root)
            .with_value_icons(&ui.wired_value_icons.root);
        let mut layouter = Layouter::new(style, &mut env, &self.form, self.focused);
        let title = layouter.localize(&self.title);
        let mut window = Window::new(layouter.titled(&title, &self.form.blocks, self.width, self.scroll));
        match self.window.as_ref() {
            Some(old) => {
                window.origin = old.origin;
                set_scroll_offset(&mut window, scroll_offset(old));
            }
            None => {
                window.center(state.screen.size());
                match self.start {
                    Start::Centre { dx } => window.origin.0 += dx,
                    Start::At(origin) => window.origin = origin,
                }
            }
        }
        self.dirty = env.pending;
        self.window = Some(window);
    }

    pub fn prepare(&mut self, ctx: &mut Ctx) -> Option<&mut Window> {
        if !self.visible {
            return None;
        }
        if self.dirty || self.window.is_none() {
            self.rebuild(ctx);
        }
        self.window.as_mut()
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_with(ctx, frame, &[]);
    }

    pub fn draw_with(&mut self, ctx: &mut Ctx, frame: &mut Frame, bitmaps: &[(&str, &[Quad])]) {
        if self.prepare(ctx).is_none() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        let Some(window) = self.window.as_mut() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(bitmaps);
        painter.window(window, &mut state.ui);
        if std::mem::take(&mut self.activate) {
            state.ui.activate(window.id());
        }
        if let Some((_, menu)) = self.menu.as_mut() {
            painter.window(menu, &mut state.ui);
        }
    }
}
