use ui::layout::localize;
use ui::window::{Frame as Desktop, Window};

use crate::host::{Ctx, Event, Frame, State};
use crate::modules::game_achievements::view::badge_image;
use crate::widgets::composite;
use crate::widgets::countdown::{self, Timer};
use crate::windows::panel::{self, Drag};
use crate::windows::{WindowPainter, autosize};

const BADGE: &str = "achievement_badge";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Color,
    Grey,
}

pub struct Sheet {
    pub window: Window,
    drag: Drag,
    countdown: Option<(&'static str, Timer)>,
    unsettled: bool,
    uncentred: bool,
}

impl Sheet {
    pub fn open(state: &mut State, view: &str) -> Option<Self> {
        let mut root = state.instantiate(view)?;
        let boot = state.boot.as_ref()?;
        composite::build(&mut root, &boot.content.ui, &|text: &str| localize(text, |key| boot.gamedata.texts.get(key)));
        Some(Self { window: Window::new(root), drag: Drag::default(), countdown: None, unsettled: true, uncentred: true })
    }

    pub fn centre(&mut self) {
        self.uncentred = true;
    }

    pub fn show_part(&mut self, name: &str, visible: bool) {
        self.window.show(name, visible);
        self.unsettled = true;
    }

    pub fn caption(&mut self, name: &str, text: impl Into<String>) {
        self.window.caption(name, text);
        self.unsettled = true;
    }

    pub fn badge(&mut self, code: &str, tone: Tone) {
        if let Some(node) = self.window.node_mut(BADGE) {
            badge_image(node, code, tone == Tone::Grey);
        }
    }

    pub fn count_down(&mut self, widget: &'static str, seconds: i32, now: f64) {
        self.countdown = Some((widget, Timer::new(seconds, now)));
    }

    pub fn clicked(&mut self, desktop: &Desktop, event: &Event) -> Option<Vec<String>> {
        if !self.window.visible {
            return None;
        }
        match *event {
            Event::Press { x, y } => {
                self.drag.press(&self.window, desktop, x as i32, y as i32);
            }
            Event::Release { .. } => self.drag.release(),
            Event::Hover { x, y } => self.drag.hover(&mut self.window, x as i32, y as i32),
            Event::Click { x, y } => return panel::clicked(&self.window, desktop, x as i32, y as i32),
            _ => {}
        }
        None
    }

    fn tick(&mut self, state: &State, now: f64) {
        let Some((widget, timer)) = self.countdown.as_mut() else { return };
        let (Some(left), Some(boot)) = (timer.changed(now), state.boot.as_ref()) else { return };
        let clock = countdown::clock(&boot.content.ui.landing.countdown.root, countdown::DIGITS, left, |key| {
            boot.gamedata.texts.get(key).unwrap_or_default()
        });
        if let Some(node) = self.window.node_mut(widget) {
            node.children = vec![clock];
            self.unsettled = true;
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.window.visible {
            return;
        }
        let now = ctx.time();
        let state = &mut *ctx.state;
        self.tick(state, now);
        let Some(boot) = state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        if std::mem::take(&mut self.unsettled) {
            autosize(&mut self.window, ui, &mut state.text);
        }
        if std::mem::take(&mut self.uncentred) {
            self.window.center(state.screen.size());
        }
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut self.window, &mut state.ui);
    }
}
