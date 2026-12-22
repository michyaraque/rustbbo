mod configuration;
mod cutscene;
mod dialog;
mod inputs;
mod keyboard;
pub mod keyboard_layout;
mod safety;
mod views;

use std::collections::HashMap;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    UI_CUTSCENE, UI_INPUT_ACCEPTED, UI_KEYBOARD, WiredUiConfiguration, WiredUiInputResult, WiredUiSaveConfigurationResult, write_ui_input,
};
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;

use self::configuration::Configuration;
use self::cutscene::{Click as CutsceneClick, Cutscene, Room};
use self::dialog::Dialog;
use self::inputs::{Pending, hides_on_local_result, resolves_locally};
use self::keyboard::{Click as KeyboardClick, Keyboard};
use self::safety::{Reminder, SafetyWarning, WarningClick, WarningKind};
use crate::engine::text::TextCache;
use crate::host::{Client, Ctx, Event, Focus, Frame, OptOut};
use crate::modules::game_settings::UiFlag;
use crate::windows::WindowPainter;

const NAME: &str = "game_wired_dialogs";
const KEYBOARD_FOCUS: &str = "keyboard_focus";
const LAST_DIALOG_KIND: i16 = UI_KEYBOARD;

fn supported(kind: i16) -> bool {
    (0..=LAST_DIALOG_KIND).contains(&kind) || kind == UI_CUTSCENE
}

enum View {
    Dialog(Box<Dialog>),
    Cutscene(Box<Cutscene>),
    Keyboard(Box<Keyboard>),
}

struct Entry {
    view: View,
    pending: Pending,
}

impl Entry {
    fn window(&self) -> &Window {
        match &self.view {
            View::Dialog(d) => &d.window,
            View::Cutscene(c) => &c.window,
            View::Keyboard(k) => &k.window,
        }
    }

    fn window_mut(&mut self) -> &mut Window {
        match &mut self.view {
            View::Dialog(d) => &mut d.window,
            View::Cutscene(c) => &mut c.window,
            View::Keyboard(k) => &mut k.window,
        }
    }

    fn painted(&mut self, cache: &mut TextCache) -> (&mut Window, &[Quad]) {
        match &mut self.view {
            View::Dialog(d) => d.painted(cache),
            View::Cutscene(c) => (&mut c.window, &[]),
            View::Keyboard(k) => (&mut k.window, &[]),
        }
    }

    fn data(&self) -> &WiredUiConfiguration {
        match &self.view {
            View::Dialog(d) => &d.data,
            View::Cutscene(c) => &c.data,
            View::Keyboard(k) => &k.data,
        }
    }

    fn hide(&mut self) {
        self.pending.reset();
        if let View::Keyboard(k) = &mut self.view {
            k.reset();
        }
        self.window_mut().visible = false;
    }
}

#[derive(Default)]
pub struct WiredDialogs {
    views: HashMap<i32, Entry>,
    order: Vec<i32>,
    requests: i32,
    warning: Option<SafetyWarning>,
    reminder: Reminder,
    drag: Option<(i32, (i32, i32))>,
    room: Room,
    configuration: Configuration,
}

impl ModuleDef<Client> for WiredDialogs {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Wired dialogs, cutscenes and the wired UI safety warning")
        .deps(&["game_wired"])
        .autoload(47)
        .layer(152)
        .packets(&["WiredUiShow", "WiredUiHide", "WiredUiInputResult", "WiredUiOpenConfiguration", "WiredUiConfiguration", "WiredUiSaveConfigurationResult"]);
}

impl WiredDialogs {
    fn warn(&mut self, ctx: &mut Ctx) {
        if self.reminder.is_due(ctx.time()) && self.warning.is_none() && !ctx.state.preferences.has_flag(UiFlag::WiredWarningIgnored) {
            self.open_warning(ctx, WarningKind::Reminder);
        }
    }

    fn open_warning(&mut self, ctx: &mut Ctx, kind: WarningKind) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let screen = ctx.state.screen.size();
        self.warning = Some(SafetyWarning::new(&boot.content.ui, &boot.gamedata.texts, &mut ctx.state.text, screen, kind));
    }

    fn click_warning(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(warning) = self.warning.as_ref() else { return };
        let Some(click) = warning.window.hit(x, y).and_then(|path| warning.clicked(&path)) else { return };
        match (warning.kind, click) {
            (WarningKind::Reminder, _) => self.reminder.acknowledge(),
            (WarningKind::OptOut, WarningClick::Accepted) => ctx.emit(Event::WiredWarningOptOut(OptOut::Accepted)),
            (WarningKind::OptOut, WarningClick::Cancelled) => {}
        }
        self.warning = None;
    }

    fn show(&mut self, ctx: &mut Ctx, data: WiredUiConfiguration) {
        if !supported(data.kind) {
            return;
        }
        if data.kind != UI_KEYBOARD {
            self.warn(ctx);
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (ui, texts) = (&boot.content.ui, &boot.gamedata.texts);
        let screen = ctx.state.screen.size();
        let furni = data.furni_id;
        let entry = self.views.entry(furni).or_insert_with(|| Entry {
            view: match data.kind {
                UI_CUTSCENE => View::Cutscene(Box::new(Cutscene::new(ui))),
                UI_KEYBOARD => View::Keyboard(Box::new(Keyboard::new(ui))),
                _ => View::Dialog(Box::new(Dialog::new(ui))),
            },
            pending: Pending::for_kind(data.kind),
        });
        entry.pending.reset();
        match &mut entry.view {
            View::Dialog(d) => d.show(ui, texts, &mut ctx.state.text, data, screen),
            View::Cutscene(c) => {
                let room = Room::of(ctx.state);
                c.show(ui, texts, &mut ctx.state.text, data, room);
            }
            View::Keyboard(k) => {
                k.show(ui, texts, data, ctx.state.preferences.keyboard_layout, screen);
                ctx.state.focus = Some(Focus::new(NAME, KEYBOARD_FOCUS, ""));
            }
        }
        self.order.retain(|f| *f != furni);
        self.order.push(furni);
    }

    fn input(&mut self, ctx: &mut Ctx, furni: i32, input: &str, value: &str) {
        let Some(entry) = self.views.get_mut(&furni) else { return };
        self.requests += 1;
        let request = self.requests;
        if !entry.pending.begin(entry.window().visible, request) {
            return;
        }
        ctx.send("WiredUiInput", |w| write_ui_input(w, furni, request, input, value));
        let (kind, prefix) = (entry.data().kind, entry.data().input_prefix());
        if resolves_locally(kind, &prefix, input, &ctx.state.wired_environment.ui_inputs) {
            if entry.pending.finish(request, true) {
                entry.hide();
            }
            if hides_on_local_result(kind, input) {
                entry.hide();
            }
        }
    }

    fn result(&mut self, r: WiredUiInputResult) {
        let Some(entry) = self.views.get_mut(&r.furni_id) else { return };
        if entry.pending.finish(r.request_id, r.result == UI_INPUT_ACCEPTED) {
            entry.hide();
        }
    }

    fn clear(&mut self, now: f64) {
        self.views.clear();
        self.order.clear();
        if self.warning.take_if(|w| w.kind == WarningKind::Reminder).is_some() {
            self.reminder.pause(now);
        }
        self.drag = None;
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        if self.warning.is_some() {
            self.click_warning(ctx, x, y);
            return true;
        }
        let Some(&furni) = self.order.iter().rev().find(|f| self.views.get(f).is_some_and(|e| e.window().visible && e.window().accepts(&ctx.state.ui, x, y))) else {
            return false;
        };
        let Some(path) = self.views.get(&furni).and_then(|e| e.window().hit(x, y)) else { return true };
        let action = match &self.views[&furni].view {
            View::Dialog(d) => d.clicked(&path).map(|input| (input.to_string(), None)),
            View::Cutscene(c) => c.clicked(&path).map(|click| match click {
                CutsceneClick::Option(i) => (c.data.option_input_name(i), None),
                CutsceneClick::Previous => (String::new(), Some(-1)),
                CutsceneClick::Next => (String::new(), Some(1)),
            }),
            View::Keyboard(_) => {
                if let Some(View::Keyboard(k)) = self.views.get_mut(&furni).map(|e| &mut e.view)
                    && let Some(KeyboardClick::Transparency) = k.clicked(&path)
                {
                    k.toggle_transparency();
                    if let Some(boot) = ctx.state.boot.clone() {
                        k.render(&boot.content.ui);
                    }
                }
                None
            }
        };
        match action {
            Some((_, Some(step))) => self.turn_page(ctx, furni, step),
            Some((input, None)) => self.input(ctx, furni, &input, ""),
            None => {}
        }
        true
    }

    fn keyboard_focused(ctx: &Ctx) -> bool {
        ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, KEYBOARD_FOCUS))
    }

    fn keyboard(&mut self) -> Option<(i32, &mut Keyboard)> {
        self.views.iter_mut().find_map(|(furni, e)| match &mut e.view {
            View::Keyboard(k) if k.window.visible => Some((*furni, k.as_mut())),
            _ => None,
        })
    }

    fn cutscenes(&mut self) -> impl Iterator<Item = &mut Cutscene> {
        self.views.values_mut().filter_map(|e| match &mut e.view {
            View::Cutscene(c) if c.window.visible => Some(c.as_mut()),
            _ => None,
        })
    }

    fn rerender(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some((_, k)) = self.keyboard() {
            k.render(&boot.content.ui);
        }
    }

    fn key_down(&mut self, ctx: &mut Ctx, code: i32) {
        if !Self::keyboard_focused(ctx) {
            return;
        }
        let now = ctx.time() * 1000.0;
        let Some((furni, k)) = self.keyboard() else { return };
        if let Some(input) = k.key_down(code, now) {
            self.input(ctx, furni, &input, "");
        }
        self.rerender(ctx);
    }

    fn key_up(&mut self, ctx: &mut Ctx, code: i32) {
        let focused = Self::keyboard_focused(ctx);
        let Some((_, k)) = self.keyboard() else { return };
        if k.key_up(code) && focused {
            k.handed_to_chat = true;
            ctx.state.focus = None;
        }
        self.rerender(ctx);
    }

    fn keyboard_press(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let now = ctx.time() * 1000.0;
        let accepts = |w: &Window| w.visible && w.accepts(&ctx.state.ui, x, y);
        let Some((furni, k)) = self.keyboard() else { return false };
        if !accepts(&k.window) {
            k.handed_to_chat = false;
            if Self::keyboard_focused(ctx) {
                ctx.state.focus = None;
            }
            k.reset();
            return false;
        }
        let path = k.window.hit(x, y).unwrap_or_default();
        let pressed = match k.clicked(&path) {
            Some(KeyboardClick::Key(code)) => k.press(code, false, now),
            _ => None,
        };
        let drag = k.window.drag_handle(x, y).then(|| (x - k.window.origin.0, y - k.window.origin.1));
        k.handed_to_chat = false;
        ctx.state.focus = Some(Focus::new(NAME, KEYBOARD_FOCUS, ""));
        if let Some(offset) = drag {
            self.drag = Some((furni, offset));
        }
        if let Some(input) = pressed {
            self.input(ctx, furni, &input, "");
        }
        self.rerender(ctx);
        true
    }

    fn keyboard_update(&mut self, ctx: &mut Ctx) {
        let focused = Self::keyboard_focused(ctx);
        if focused && let Some(f) = ctx.state.focus.as_mut().filter(|f| !f.text.is_empty()) {
            f.text.clear();
            f.selection = ui::edit::Selection::at(0);
        }
        let now = ctx.time() * 1000.0;
        let Some((furni, k)) = self.keyboard() else {
            if focused {
                ctx.state.focus = None;
            }
            return;
        };
        if !focused {
            if k.holding() {
                k.reset();
                self.rerender(ctx);
            }
            return;
        }
        if let Some(input) = k.repeat(now) {
            self.input(ctx, furni, &input, "");
        }
    }

    fn turn_page(&mut self, ctx: &mut Ctx, furni: i32, step: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let room = Room::of(ctx.state);
        let Some(entry) = self.views.get_mut(&furni) else { return };
        if !entry.pending.idle() {
            return;
        }
        if let View::Cutscene(c) = &mut entry.view {
            c.page = c.page.saturating_add_signed(step as isize);
            c.layout(&boot.content.ui, &boot.gamedata.texts, &mut ctx.state.text, room);
        }
    }
}

impl Module<Client> for WiredDialogs {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "WiredUiShow" => {
                if let Ok(data) = WiredUiConfiguration::parse(r) {
                    self.show(ctx, data);
                }
            }
            "WiredUiHide" => {
                if let Ok(furni) = r.int()
                    && let Some(entry) = self.views.get_mut(&furni)
                {
                    entry.hide();
                }
            }
            "WiredUiInputResult" => {
                if let Ok(result) = WiredUiInputResult::parse(r) {
                    self.result(result);
                }
            }
            "WiredUiOpenConfiguration" => {
                if let Ok(furni) = r.int() {
                    self.configuration.open(ctx, furni);
                }
            }
            "WiredUiConfiguration" => {
                if let Ok(data) = WiredUiConfiguration::parse(r) {
                    self.configuration.configuration(ctx, data);
                }
            }
            "WiredUiSaveConfigurationResult" => {
                if let Ok(result) = WiredUiSaveConfigurationResult::parse(r) {
                    self.configuration.save_result(ctx, result);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::WiredSafetyWarning => self.warn(ctx),
            Event::WiredWarningOptOut(OptOut::Ask) => self.open_warning(ctx, WarningKind::OptOut),
            Event::WiredWarningOptOut(OptOut::Dismiss) => self.warning = self.warning.take().filter(|w| w.kind != WarningKind::OptOut),
            Event::Click { x, y } => {
                if !self.configuration.click(ctx, x as i32, y as i32) {
                    self.click(ctx, x as i32, y as i32);
                }
            }
            Event::DoubleClick { x, y } => {
                self.configuration.double_click(ctx, x as i32, y as i32);
            }
            Event::Wheel { steps, x, y } => {
                self.configuration.wheel(x as i32, y as i32, steps);
            }
            Event::Submit { ref focus } => self.configuration.submit(ctx, focus),
            Event::Cancel { ref focus } => self.configuration.cancel(ctx, focus),
            Event::Press { x, y } => {
                let (px, py) = (x as i32, y as i32);
                if self.configuration.press(ctx, px, py) || self.keyboard_press(ctx, px, py) {
                    return;
                }
                self.cutscenes().for_each(Cutscene::press);
                let dialog = self.order.iter().rev().copied().find(|f| {
                    self.views.get(f).is_some_and(|e| matches!(e.view, View::Dialog(_)) && e.window().visible && e.window().accepts(&ctx.state.ui, px, py))
                });
                if let Some(furni) = dialog
                    && let Some(e) = self.views.get(&furni)
                    && e.window().drag_handle(px, py)
                {
                    self.drag = Some((furni, (px - e.window().origin.0, py - e.window().origin.1)));
                }
            }
            Event::Release { .. } => {
                self.drag = None;
                self.configuration.release();
                self.cutscenes().for_each(Cutscene::release);
                if let Some((_, k)) = self.keyboard() {
                    k.release_mouse();
                }
                self.rerender(ctx);
            }
            Event::Hover { x, y } => {
                let (px, py) = (x as i32, y as i32);
                self.configuration.hover(px, py);
                if let Some((furni, (dx, dy))) = self.drag
                    && let Some(e) = self.views.get_mut(&furni)
                {
                    e.window_mut().origin = (px - dx, py - dy);
                }
                for e in self.views.values_mut().filter(|e| e.window().visible) {
                    match &mut e.view {
                        View::Cutscene(c) => c.hover(px, py),
                        _ => e.window_mut().hover(px, py, false),
                    }
                }
                if let Some(w) = self.warning.as_mut() {
                    w.window.hover(px, py, false);
                }
            }
            Event::KeyDown { code } => self.key_down(ctx, code),
            Event::KeyUp { code } => self.key_up(ctx, code),
            Event::Text { .. } => {
                if let Some((_, k)) = self.keyboard().filter(|(_, k)| k.handed_to_chat) {
                    k.handed_to_chat = false;
                    ctx.state.focus = Some(Focus::new(NAME, KEYBOARD_FOCUS, ""));
                }
            }
            Event::RoomLeft | Event::RoomSessionStarted { .. } => {
                self.clear(ctx.time());
                self.configuration.clear(ctx);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.configuration.update(ctx);
        if let Some(boot) = ctx.state.boot.clone() {
            if let Some(w) = self.warning.as_mut() {
                w.update(dt, &boot.gamedata.texts);
            }
            let layout = ctx.state.preferences.keyboard_layout;
            if let Some((_, k)) = self.keyboard() {
                k.set_layout(&boot.content.ui, layout);
            }
        }
        self.keyboard_update(ctx);
        let room = Room::of(ctx.state);
        if room != self.room {
            self.room = room;
            let Some(boot) = ctx.state.boot.clone() else { return };
            for e in self.views.values_mut() {
                if let View::Cutscene(c) = &mut e.view
                    && c.window.visible
                {
                    c.layout(&boot.content.ui, &boot.gamedata.texts, &mut ctx.state.text, room);
                }
            }
            if let Some(w) = self.warning.as_mut() {
                crate::windows::modal::fit(&mut w.window, room.screen);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        for furni in &self.order {
            if let Some(e) = self.views.get_mut(furni)
                && e.window().visible
            {
                let (window, texts) = e.painted(&mut state.text);
                WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                    .with_content(texts)
                    .window(window, &mut state.ui);
            }
        }
        if let Some(w) = self.warning.as_mut() {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut w.window, &mut state.ui);
        }
        self.configuration.paint(ctx, frame);
    }
}
