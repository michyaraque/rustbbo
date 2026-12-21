mod cutscene_editor;
mod dialog_editor;
mod keyboard_editor;

use proto::messages::{UI_CUTSCENE, UI_KEYBOARD, WiredUiConfiguration, WiredUiGetConfiguration, WiredUiSaveConfiguration, WiredUiSaveConfigurationResult};
use ui::edit::Selection;
use ui::window::Window;

use self::cutscene_editor::CutsceneEditor;
use self::dialog_editor::{Click, DialogEditor};
use self::keyboard_editor::KeyboardEditor;
use crate::host::{Alert, AlertKind, Ctx, Event, Focus, Frame};
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, List, Text, collapsible, section};
use crate::modules::game_wired::hit::Hit;
use crate::modules::game_wired::layout::{Layouter, Scroll};
use crate::modules::game_wired::style::{StyleKind, WiredStyle};
use crate::modules::game_wired::ClientEnv;
use crate::windows::WindowPainter;

pub const FIELD: &str = "config_field";
pub const INLINE: &str = "config_inline";
const DIALOG_WIDTH: i32 = 400;
const KEYBOARD_WIDTH: i32 = 460;
const CUTSCENE_WIDTH: i32 = 580;
const DESKTOP_MARGIN: i32 = 24;
const MIN_SCROLL_HEIGHT: i32 = 160;
const SCROLL_MARGIN: i32 = 80;
const WINDOW_ID_LENGTH: usize = 64;
const RESTRICT: &str = "a-zA-Z_0-9 ";
const WHEEL_STEP: i32 = 20;

enum Editor {
    Dialog(Box<DialogEditor>),
    Keyboard(KeyboardEditor),
    Cutscene(CutsceneEditor),
}

struct Ui {
    kind: i16,
    form: Form,
    editor: Editor,
    window_id: Option<ControlId>,
    preview: Option<ControlId>,
    window: Option<Window>,
    embed_width: i32,
}

fn soft(form: &Form, key: &str) -> Block {
    Block::Text(Text::multiline(Caption::key(key)).colored(form.metrics().soft_text_color))
}

impl Ui {
    fn new(kind: i16, ui: &crate::content::UiContent, can_write: bool) -> Self {
        let mut form = Form::styled(StyleKind::Ubuntu);
        let (editor, block, preview) = match kind {
            UI_KEYBOARD => {
                let (e, b) = KeyboardEditor::build(&mut form);
                (Editor::Keyboard(e), b, None)
            }
            UI_CUTSCENE => {
                let (e, b) = CutsceneEditor::build(&mut form);
                (Editor::Cutscene(e), b, None)
            }
            _ => {
                let preview = form.add(Control::Embed(Box::default()));
                (Editor::Dialog(Box::new(DialogEditor::new(ui))), Block::Control(preview), Some(preview))
            }
        };
        let mut window_id = None;
        if kind == UI_CUTSCENE {
            let Block::Section(mut s) = section(Caption::Raw(String::new()), block) else { unreachable!() };
            s.header = false;
            form.blocks.push(Block::Section(s));
        } else {
            let description = if kind == UI_KEYBOARD { "wired.ui.keyboard.editor.description" } else { "wired.ui.editor.description" };
            let editor = Block::List(List::vertical(vec![soft(&form, description), block]));
            form.blocks.push(section(Caption::key("wired.ui.editor.title"), editor));
            let mut input = TextInput::new(WINDOW_ID_LENGTH);
            input.restrict = Some(RESTRICT);
            let id = form.add(Control::Input(input));
            let expand = form.add(Control::Expand(false));
            let child = Block::List(List::vertical(vec![soft(&form, "wired.ui.window_id.description"), Block::Control(id)]));
            form.blocks.push(collapsible(Caption::key("wired.ui.window_id"), child, expand));
            window_id = Some(id);
        }
        form.blocks.push(Block::Footer { save_disabled: !can_write });
        Self { kind, form, editor, window_id, preview, window: None, embed_width: 0 }
    }

    fn show(&mut self, data: &WiredUiConfiguration) {
        match &mut self.editor {
            Editor::Dialog(e) => e.show(data),
            Editor::Keyboard(e) => e.show(&mut self.form, data),
            Editor::Cutscene(e) => e.show(&mut self.form, data),
        }
        if let Some(t) = self.window_id.and_then(|id| self.form.input_mut(id)) {
            t.set(&data.unique_group_override_id);
        }
    }

    fn set_editable(&mut self, editable: bool) {
        for block in &mut self.form.blocks {
            if let Block::Footer { save_disabled } = block {
                *save_disabled = !editable;
            }
        }
        match &mut self.editor {
            Editor::Dialog(e) => {
                e.finish(true);
                e.editable = editable;
            }
            Editor::Keyboard(e) => e.set_editable(&mut self.form, editable),
            Editor::Cutscene(e) => e.set_editable(&mut self.form, editable),
        }
        if let Some(id) = self.window_id {
            self.form.set_section_disabled(id, !editable);
        }
    }

    fn data(&mut self, furni_id: i32) -> WiredUiConfiguration {
        let mut data = match &mut self.editor {
            Editor::Dialog(e) => {
                e.finish(true);
                e.data.clone()
            }
            Editor::Keyboard(e) => e.data(&self.form),
            Editor::Cutscene(e) => e.data(&self.form),
        };
        data.furni_id = furni_id;
        data.unique_group_override_id = self.window_id.and_then(|id| self.form.input(id)).map(|t| t.text.clone()).unwrap_or_default();
        data
    }

    fn width(&self, desktop: (i32, i32)) -> i32 {
        match self.kind {
            UI_KEYBOARD => KEYBOARD_WIDTH.min(desktop.0 - DESKTOP_MARGIN),
            UI_CUTSCENE => CUTSCENE_WIDTH.min(desktop.0 - DESKTOP_MARGIN),
            _ => DIALOG_WIDTH,
        }
    }

    fn scroll(&self, desktop: (i32, i32)) -> Option<i32> {
        matches!(self.kind, UI_KEYBOARD | UI_CUTSCENE).then(|| MIN_SCROLL_HEIGHT.max(desktop.1 - SCROLL_MARGIN))
    }

    fn enabled(&self, id: ControlId) -> bool {
        self.form.enabled_controls().contains(&id)
    }
}

#[derive(Default)]
pub struct Configuration {
    requested: i32,
    saving: i32,
    editing: Option<WiredUiConfiguration>,
    ui: Option<Ui>,
    position: Option<(i32, i32)>,
    focused: Option<ControlId>,
    drag: Option<(i32, i32)>,
    dirty: bool,
}

fn supported(kind: i16) -> bool {
    (0..=UI_KEYBOARD).contains(&kind) || kind == UI_CUTSCENE
}

fn normalized(text: &str) -> String {
    text.replace(' ', "_").to_lowercase()
}

impl Configuration {
    pub fn open(&mut self, ctx: &mut Ctx, furni: i32) {
        self.requested = furni;
        ctx.post(&WiredUiGetConfiguration(furni));
    }

    pub fn configuration(&mut self, ctx: &mut Ctx, data: WiredUiConfiguration) {
        if data.furni_id != self.requested || !supported(data.kind) {
            return;
        }
        self.requested = 0;
        self.saving = 0;
        self.hide(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let can_write = ctx.state.wired_write();
        let mut ui = Ui::new(data.kind, &boot.content.ui, can_write);
        ui.show(&data);
        ui.set_editable(can_write);
        self.ui = Some(ui);
        self.editing = Some(data);
        self.dirty = true;
    }

    pub fn save_result(&mut self, ctx: &mut Ctx, result: WiredUiSaveConfigurationResult) {
        if result.furni_id != self.saving && result.furni_id != self.requested {
            return;
        }
        self.requested = 0;
        self.saving = 0;
        let can_write = ctx.state.wired_write();
        if let Some(ui) = self.ui.as_mut() {
            ui.set_editable(can_write);
            self.dirty = true;
        }
        if result.error_code == 0 {
            self.hide(ctx);
        } else {
            ctx.emit(Event::Alert(Alert {
                kind: AlertKind::Alert,
                title: "${wiredfurni.error.title}".into(),
                summary: format!("${{wired.ui.error.{}}}", result.error_code),
            }));
        }
    }

    fn save(&mut self, ctx: &mut Ctx) {
        let (Some(editing), Some(ui)) = (self.editing.as_ref(), self.ui.as_mut()) else { return };
        if !ctx.state.wired_write() {
            return;
        }
        let data = ui.data(editing.furni_id);
        self.saving = data.furni_id;
        self.dirty = true;
        ctx.post(&WiredUiSaveConfiguration(data));
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        let Some(mut ui) = self.ui.take() else { return };
        if let Editor::Dialog(e) = &mut ui.editor {
            e.finish(false);
        }
        if let Some(w) = ui.window.as_ref() {
            self.position = Some(w.origin);
        }
        self.focused = None;
        self.drag = None;
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == super::NAME) {
            ctx.state.focus = None;
        }
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        self.hide(ctx);
        self.editing = None;
        self.requested = 0;
        self.saving = 0;
    }

    fn window(&self) -> Option<&Window> {
        self.ui.as_ref()?.window.as_ref()
    }

    fn focus(&mut self, ctx: &mut Ctx, id: ControlId) {
        let Some(ui) = self.ui.as_ref() else { return };
        let Some(text) = ui.form.input(id).filter(|t| !t.disabled).map(|t| t.text.clone()) else { return };
        self.focused = Some(id);
        ctx.state.focus = Some(Focus::new(super::NAME, FIELD, text));
        self.dirty = true;
    }

    fn start_inline(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(Editor::Dialog(e)) = self.ui.as_mut().map(|u| &mut u.editor) else { return };
        let Some((text, _)) = e.start(index) else { return };
        let count = text.chars().count();
        let mut focus = Focus::new(super::NAME, INLINE, text);
        focus.selection = Selection::range(0, count);
        ctx.state.focus = Some(focus);
        self.focused = None;
        self.dirty = true;
    }

    fn finish_inline(&mut self, ctx: &mut Ctx, keep: bool) {
        let Some(Editor::Dialog(e)) = self.ui.as_mut().map(|u| &mut u.editor) else { return };
        if e.finish(keep) {
            self.dirty = true;
        }
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(super::NAME, INLINE)) {
            ctx.state.focus = None;
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx) {
        let focus = ctx.state.focus.as_ref().filter(|f| f.owner == super::NAME).map(|f| (f.field, f.text.clone()));
        let inline = matches!(self.ui.as_ref().map(|u| &u.editor), Some(Editor::Dialog(e)) if e.inline.is_some());
        match focus {
            Some((INLINE, text)) => {
                if let Some(Editor::Dialog(e)) = self.ui.as_mut().map(|u| &mut u.editor) {
                    let before = e.inline.as_ref().map(|i| i.text.clone());
                    if let Some(accepted) = e.typed(&text)
                        && let Some(f) = ctx.state.focus.as_mut()
                    {
                        f.text = accepted;
                    }
                    self.dirty |= before.as_deref() != Some(text.as_str());
                }
            }
            Some((FIELD, text)) => self.typed(ctx, &text),
            _ => {
                if inline {
                    self.finish_inline(ctx, true);
                }
                if self.focused.take().is_some() {
                    self.dirty = true;
                }
            }
        }
    }

    fn typed(&mut self, ctx: &mut Ctx, text: &str) {
        let (Some(id), Some(ui)) = (self.focused, self.ui.as_mut()) else { return };
        let Some(input) = ui.form.input_mut(id) else { return };
        if input.text == text {
            return;
        }
        input.type_text(text);
        if Some(id) == ui.window_id {
            let n = normalized(&input.text);
            if n != input.text {
                input.set(&n);
            }
        }
        if let Editor::Cutscene(e) = &mut ui.editor {
            e.changed(&mut ui.form, id);
        }
        let accepted = ui.form.input(id).map(|t| t.text.clone()).unwrap_or_default();
        if accepted != text
            && let Some(f) = ctx.state.focus.as_mut()
        {
            f.text = accepted;
        }
        self.dirty = true;
    }

    pub fn submit(&mut self, ctx: &mut Ctx, focus: &Focus) {
        if !focus.is(super::NAME, INLINE) {
            return;
        }
        let multiline = matches!(self.ui.as_ref().map(|u| &u.editor), Some(Editor::Dialog(e)) if e.inline_multiline());
        if multiline && !ctx.state.modifiers.ctrl {
            if let Some(f) = ctx.state.focus.as_mut() {
                f.insert("\r");
            }
            return;
        }
        self.finish_inline(ctx, true);
    }

    pub fn cancel(&mut self, ctx: &mut Ctx, focus: &Focus) {
        if focus.is(super::NAME, INLINE) {
            self.finish_inline(ctx, false);
        }
    }

    pub fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(window) = self.window() else { return false };
        if !window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        let path = window.hit(x, y).unwrap_or_default();
        let drag = window.drag_handle(x, y).then(|| (x - window.origin.0, y - window.origin.1));
        if !path.iter().any(|p| p == dialog_editor::INLINE_FIELD) {
            self.finish_inline(ctx, true);
        }
        self.drag = drag;
        true
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let Some(ui) = self.ui.as_mut() else { return };
        let Some(window) = ui.window.as_mut() else { return };
        if let Some((dx, dy)) = self.drag {
            window.origin = (x - dx, y - dy);
        }
        window.hover(x, y, false);
        if let Editor::Dialog(e) = &mut ui.editor {
            let path = window.hit(x, y).unwrap_or_default();
            self.dirty |= e.hover(&path);
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32) -> bool {
        let Some(window) = self.ui.as_mut().and_then(|u| u.window.as_mut()) else { return false };
        if !window.contains(x, y) {
            return false;
        }
        if window.rect_of(crate::modules::game_wired::layout::SCROLL_VIEW).is_some_and(|r| r.contains(x, y)) {
            let current = crate::modules::game_wired::scroll_offset(window);
            crate::modules::game_wired::set_scroll_offset(window, current - steps * WHEEL_STEP);
        }
        true
    }

    pub fn double_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(window) = self.window().filter(|w| w.accepts(&ctx.state.ui, x, y)) else { return false };
        let path = window.hit(x, y).unwrap_or_default();
        let edit = match self.ui.as_ref().map(|u| &u.editor) {
            Some(Editor::Dialog(e)) => match e.clicked(&path) {
                Some(Click::Edit(index)) => Some(index),
                _ => None,
            },
            _ => None,
        };
        if let Some(index) = edit {
            self.start_inline(ctx, index);
        }
        true
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(window) = self.window().filter(|w| w.accepts(&ctx.state.ui, x, y)) else { return false };
        let path = window.hit(x, y).unwrap_or_default();
        let Some(ui) = self.ui.as_mut() else { return true };
        match &mut ui.editor {
            Editor::Dialog(e) => match e.clicked(&path) {
                Some(Click::Add) => {
                    e.secondary(true);
                    self.dirty = true;
                    return true;
                }
                Some(Click::Remove) => {
                    e.secondary(false);
                    self.dirty = true;
                    return true;
                }
                _ => {}
            },
            Editor::Keyboard(e) => {
                if e.toggle(&path) {
                    self.dirty = true;
                    return true;
                }
            }
            Editor::Cutscene(_) => {}
        }
        let Some(hit) = Hit::from_path(&path) else { return true };
        if hit.control().is_some_and(|id| !ui.enabled(id)) {
            return true;
        }
        match hit {
            Hit::Close | Hit::Cancel => self.hide(ctx),
            Hit::Save => {
                if ctx.state.wired_write() {
                    self.save(ctx);
                }
            }
            Hit::Input(id) => self.focus(ctx, id),
            Hit::Check(id, option) => {
                if let Some(c) = ui.form.checks_mut(id) {
                    let on = c.get(option);
                    c.set(option, !on);
                }
                if let Editor::Keyboard(e) = &mut ui.editor {
                    e.changed(&ui.form, id);
                }
                self.dirty = true;
            }
            Hit::Button(id) => {
                if let Editor::Cutscene(e) = &mut ui.editor {
                    e.pressed(&mut ui.form, id);
                }
                self.dirty = true;
            }
            Hit::Expand(id) => {
                if let Some(Control::Expand(open)) = ui.form.control_mut(id) {
                    *open = !*open;
                }
                self.dirty = true;
            }
            _ => {}
        }
        true
    }

    pub fn paint(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(ui) = self.ui.as_mut() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let content = &boot.content.ui;
        let state = &mut *ctx.state;
        let desktop = state.screen.size();
        if self.dirty || ui.window.is_none() {
            self.dirty = false;
            let template = StyleKind::Ubuntu.template(&content.wired_styles);
            let style = || WiredStyle::new(StyleKind::Ubuntu, template).with_scroll_list(&content.wired_scroll_list.root).with_value_icons(&content.wired_value_icons.root);
            let title = boot.gamedata.texts.get(&format!("wired.ui.configuration.title.{}", ui.kind)).unwrap_or_default();
            let width = ui.width(desktop);
            let scroll = ui.scroll(desktop).map(Scroll::up_to);
            let chat = boot.gamedata.texts.get("wired.ui.keyboard.chat_shortcut").unwrap_or_default();
            let mut root = None;
            for _ in 0..2 {
                match &mut ui.editor {
                    Editor::Dialog(e) => {
                        let node = e.build(content, &boot.gamedata.texts, &mut state.text, &style());
                        if let Some(Control::Embed(slot)) = ui.preview.and_then(|id| ui.form.control_mut(id)) {
                            **slot = node;
                        }
                    }
                    Editor::Keyboard(e) => e.embed(&mut ui.form, &style(), ui.embed_width, &chat),
                    Editor::Cutscene(_) => {}
                }
                let mut env = ClientEnv {
                    ui: content,
                    text: &mut state.text,
                    assets: &mut state.assets,
                    texts: &boot.gamedata.texts,
                    views: &mut state.views,
                    pending: false,
                };
                let mut layouter = Layouter::new(style(), &mut env, &ui.form, self.focused);
                let built = layouter.titled(&title, &ui.form.blocks, width, scroll);
                let embed = match &ui.editor {
                    Editor::Keyboard(e) => Some(e.embed_id()),
                    _ => None,
                };
                let measured = embed.and_then(|id| {
                    let probe = Window::new(built.clone());
                    probe.rect_of(&Hit::Embed(id).name()).map(|r| r.w)
                });
                root = Some(built);
                match measured {
                    Some(w) if w != ui.embed_width => ui.embed_width = w,
                    _ => break,
                }
            }
            let Some(root) = root else { return };
            let scrolled = ui.window.as_ref().map_or(0, crate::modules::game_wired::scroll_offset);
            let origin = match (ui.window.as_ref(), self.position) {
                (Some(w), _) => w.origin,
                (None, Some(p)) => p,
                (None, None) => ((desktop.0 - root.rect.w) / 2, (desktop.1 - root.rect.h) / 2),
            };
            let mut window = Window::new(root);
            window.origin = origin;
            if scrolled > 0 {
                crate::modules::game_wired::set_scroll_offset(&mut window, scrolled);
            }
            window.keep_inside(desktop);
            ui.window = Some(window);
        }
        if let Some(window) = ui.window.as_mut() {
            WindowPainter::new(content, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
        }
    }
}
