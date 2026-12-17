mod controls;
mod editor;
mod elements;
mod form;
mod layout;
mod style;

use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{WiredKind, parse_object_remove, parse_wired_definition, parse_wired_validation_error};
use proto::wire::Reader;
use ui::layout::{Node, localize};
use ui::window::Window;

use self::editor::{Confirmation, Editor, SaveStep, element_name};
use self::form::{Control, ControlId, Hit, delay_mode_options};
use self::layout::{Env, Layouter, slider_reference};
use self::style::WiredStyle;
use crate::content::UiContent;
use crate::engine::pick::Target;
use crate::engine::text::TextCache;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Focus, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_wired";
const FIELD: &str = "field";
const ERROR_TITLE: &str = "wiredfurni.error.title";
const ERROR_TITLE_FALLBACK: &str = "Update failed";
const PRODUCT_DONATED: i32 = 6;
const BADGE_DONATED: i32 = 7;
const MODE_MENU_WIDTH: i32 = 90;
const CONFIRM_OK: &str = "_alert_button_ok";
const CONFIRM_CANCEL: [&str; 2] = ["_alert_button_cancel", "header_button_close"];
const DESCRIPTION: &str = "DESCRIPTION";

struct ClientEnv<'a> {
    ui: &'a UiContent,
    text: &'a mut TextCache,
    texts: &'a Variables,
}

impl Env for ClientEnv<'_> {
    fn fit(&mut self, node: &mut Node) {
        let mut window = Window::new(std::mem::take(node));
        crate::windows::autosize(&mut window, self.ui, self.text);
        *node = window.root;
    }

    fn has_asset(&self, name: &str) -> bool {
        self.ui.url(name).is_some()
    }

    fn text(&self, key: &str) -> Option<String> {
        self.texts.get(key)
    }
}

struct ModeMenu {
    control: ControlId,
    window: Window,
}

struct ConfirmDialog {
    window: Window,
    placed: bool,
}

#[derive(Default)]
pub struct Wired {
    editor: Option<Editor>,
    window: Option<Window>,
    dirty: bool,
    saved_position: Option<(i32, i32)>,
    focused: Option<ControlId>,
    drag: Option<(i32, i32)>,
    knob: Option<ControlId>,
    mode_menu: Option<ModeMenu>,
    confirm: Option<ConfirmDialog>,
    change_confirmed: bool,
    can_modify: bool,
}

impl ModuleDef<Client> for Wired {
    const MANIFEST: Manifest = Manifest::new(NAME).describe("Wired furni configuration windows").autoload(45).layer(150).packets(&[
        "WiredFurniTrigger",
        "WiredFurniAction",
        "WiredFurniCondition",
        "WiredFurniAddon",
        "WiredFurniSelector",
        "WiredFurniVariable",
        "Open",
        "WiredSaveSuccess",
        "WiredValidationError",
        "WiredRewardResult",
        "WiredPermissions",
        "ObjectRemove",
        "CloseConnection",
    ]);
}

fn alert(ctx: &mut Ctx, title: impl Into<String>, summary: impl Into<String>) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

impl Wired {
    fn close(&mut self, ctx: &mut Ctx) {
        if let Some(window) = self.window.take() {
            self.saved_position = Some(window.origin);
        }
        self.editor = None;
        self.mode_menu = None;
        self.confirm = None;
        self.knob = None;
        self.drag = None;
        if self.focused.take().is_some() && ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    fn can_write(&self, ctx: &Ctx) -> bool {
        let owner = ctx.state.room.as_ref().is_some_and(|r| r.rights.owner);
        let staff = ctx.state.me.as_ref().is_some_and(|m| m.is_employee());
        owner || staff || self.can_modify
    }

    fn open(&mut self, ctx: &mut Ctx, kind: WiredKind, r: &mut Reader) {
        let Ok(def) = parse_wired_definition(r, kind) else { return };
        if self.editor.is_some() {
            self.close(ctx);
        }
        let name = ctx.state.boot.as_ref().and_then(|b| b.gamedata.furnidata.floor(def.stuff_type_id).map(|f| f.name.to_string()));
        let name = element_name(name.as_deref(), def.stuff_type_id);
        let can_write = self.can_write(ctx);
        self.editor = Editor::open(def, name, can_write);
        self.dirty = true;
    }

    fn is_owner(&self, ctx: &Ctx) -> bool {
        let Some(editor) = self.editor.as_ref() else { return false };
        let (Some(furni), Some(me)) = (ctx.state.furni.floor.get(&editor.def.id), ctx.state.me.as_ref()) else { return false };
        furni.object.owner_id == me.id
    }

    fn save(&mut self, ctx: &mut Ctx) {
        let owner = self.is_owner(ctx);
        let Some(editor) = self.editor.as_ref() else { return };
        let step = editor.save(owner, self.change_confirmed);
        self.apply(ctx, step);
    }

    fn apply(&mut self, ctx: &mut Ctx, step: SaveStep) {
        match step {
            SaveStep::Confirm(kind) => self.ask(ctx, kind),
            SaveStep::Invalid(key) => {
                let message = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(&key)).unwrap_or(key);
                alert(ctx, format!("${{{ERROR_TITLE}}}"), message);
            }
            SaveStep::Send(update) => {
                let Some(editor) = self.editor.as_mut() else { return };
                editor.store(&update);
                editor.set_save_disabled(true);
                self.dirty = true;
                ctx.send(editor.def.kind().update_composer(), |w| update.write(w));
            }
        }
    }

    fn ask(&mut self, ctx: &mut Ctx, kind: Confirmation) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (title, body) = kind.keys();
        let texts = &boot.gamedata.texts;
        let mut root = boot.content.ui.confirm.root.clone();
        root.set_caption(&localize(title, |k| texts.get(k)));
        if let Some(summary) = root.find_tag_mut(DESCRIPTION) {
            summary.caption = localize(body, |k| texts.get(k));
        }
        let mut window = Window::new(root);
        window.arrange();
        self.confirm = Some(ConfirmDialog { window, placed: false });
    }

    fn confirmed(&mut self, ctx: &mut Ctx) {
        self.change_confirmed = true;
        let Some(step) = self.editor.as_ref().map(|e| e.update()) else { return };
        self.apply(ctx, step);
    }

    fn with_control(&mut self, id: ControlId, f: impl FnOnce(&mut Control)) {
        let Some(editor) = self.editor.as_mut() else { return };
        if let Some(control) = editor.form.control_mut(id) {
            f(control);
        }
        editor.element.changed(&mut editor.form);
        self.dirty = true;
    }

    fn focus(&mut self, ctx: &mut Ctx, id: ControlId) {
        let Some(editor) = self.editor.as_ref() else { return };
        let text = match editor.form.control(id) {
            Some(Control::Input(t)) if !t.disabled => t.text.clone(),
            Some(Control::Slider(s)) => s.number.as_ref().map(|n| n.text.clone()).unwrap_or_default(),
            Some(Control::Delay(d)) => d.number.text.clone(),
            _ => return,
        };
        self.focused = Some(id);
        ctx.state.focus = Some(Focus::new(NAME, FIELD, text));
        self.dirty = true;
    }

    fn typed(&mut self, text: &str) -> Option<String> {
        let id = self.focused?;
        let editor = self.editor.as_mut()?;
        let accepted = match editor.form.control_mut(id)? {
            Control::Input(t) => {
                if t.text == text {
                    return None;
                }
                t.set(text);
                t.text.clone()
            }
            Control::Slider(s) => {
                let number = s.number.as_ref()?;
                if number.text == text {
                    return None;
                }
                let filtered: String = text.chars().filter(|&c| number.allows(c)).collect();
                s.typed(&filtered);
                filtered
            }
            Control::Delay(d) => {
                if d.number.text == text {
                    return None;
                }
                let filtered: String = text.chars().filter(|&c| d.number.allows(c)).collect();
                d.typed(&filtered);
                filtered
            }
            _ => return None,
        };
        editor.element.changed(&mut editor.form);
        self.dirty = true;
        (accepted != text).then_some(accepted)
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.confirm.is_some() {
            return;
        }
        let Some(window) = self.window.as_ref() else { return };
        if !window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if let Some(Hit::Knob(id)) = window.hit(x, y).and_then(|p| Hit::from_path(&p)) {
            self.knob = Some(id);
            return;
        }
        if window.drag_handle(x, y) {
            self.drag = Some((x - window.origin.0, y - window.origin.1));
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        if let (Some((dx, dy)), Some(window)) = (self.drag, self.window.as_mut()) {
            window.origin = (x - dx, y - dy);
        }
        if let Some(id) = self.knob {
            self.drag_knob(id, x);
        }
        if let Some(c) = self.confirm.as_mut() {
            c.window.hover(x, y, false);
            return;
        }
        if let Some(menu) = self.mode_menu.as_mut() {
            menu.window.hover(x, y, false);
        }
        if let Some(window) = self.window.as_mut() {
            window.hover(x, y, false);
        }
    }

    fn drag_knob(&mut self, id: ControlId, x: i32) {
        let Some(window) = self.window.as_ref() else { return };
        let Some((area, reference)) = slider_reference(&window.root, id) else { return };
        let local = (x - window.origin.0 - area.x).clamp(0, reference.max(0));
        self.with_control(id, |control| match control {
            Control::Slider(s) => {
                s.bar.drag_to(local, reference);
                s.slider_changed();
            }
            Control::Delay(d) => {
                d.active_mut_bar().drag_to(local, reference);
                d.slider_changed();
            }
            _ => {}
        });
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(c) = self.confirm.as_ref() {
            if !c.window.accepts(&ctx.state.ui, x, y) {
                return;
            }
            let path = c.window.hit(x, y).unwrap_or_default();
            if path.iter().any(|p| p == CONFIRM_OK) {
                self.confirm = None;
                self.confirmed(ctx);
            } else if path.iter().any(|p| CONFIRM_CANCEL.contains(&p.as_str())) {
                self.confirm = None;
            }
            return;
        }
        if let Some(menu) = self.mode_menu.take()
            && menu.window.contains(x, y)
        {
            {
                let index = menu.window.hit(x, y).and_then(|p| p.last().and_then(|n| n.strip_prefix("item_")?.parse::<usize>().ok()));
                if let Some(mode) = index.and_then(|i| delay_mode_options().get(i).map(|o| o.0)) {
                    self.with_control(menu.control, |c| {
                        if let Control::Delay(d) = c {
                            d.set_mode(mode);
                        }
                    });
                }
                return;
            }
        }
        let Some(window) = self.window.as_ref() else { return };
        if !window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let Some(hit) = window.hit(x, y).and_then(|p| Hit::from_path(&p)) else { return };
        match hit {
            Hit::Close | Hit::Cancel => self.close(ctx),
            Hit::Save => {
                if !self.editor.as_ref().is_some_and(Editor::save_disabled) {
                    self.save(ctx);
                }
            }
            Hit::Snapshot => {
                if let Some(id) = self.editor.as_ref().map(|e| e.def.id) {
                    ctx.send("ApplySnapshot", |w| {
                        w.int(id);
                    });
                }
            }
            Hit::Radio(id, option) => self.with_control(id, |c| {
                if let Control::Radio(r) = c {
                    r.select(option);
                }
            }),
            Hit::Check(id, option) => self.with_control(id, |c| {
                if let Control::Checks(checks) = c {
                    let on = checks.get(option);
                    checks.set(option, !on);
                }
            }),
            Hit::Input(id) | Hit::Number(id) => self.focus(ctx, id),
            Hit::Left(id) | Hit::Right(id) => {
                let right = matches!(hit, Hit::Right(_));
                self.with_control(id, |c| match c {
                    Control::Slider(s) => {
                        if right {
                            s.bar.right()
                        } else {
                            s.bar.left()
                        }
                        s.slider_changed();
                    }
                    Control::Delay(d) => {
                        let bar = d.active_mut_bar();
                        if right {
                            bar.right()
                        } else {
                            bar.left()
                        }
                        d.slider_changed();
                    }
                    _ => {}
                });
            }
            Hit::Knob(_) => {}
            Hit::Mode(id) => self.open_mode_menu(ctx, id),
        }
    }

    fn open_mode_menu(&mut self, ctx: &Ctx, id: ControlId) {
        let (Some(boot), Some(window), Some(editor)) = (ctx.state.boot.as_ref(), self.window.as_ref(), self.editor.as_ref()) else {
            return;
        };
        let Some(delay) = editor.form.delay(id) else { return };
        let Some(button) = window.rect_of(&Hit::Mode(id).name()) else { return };
        let ui = &boot.content.ui;
        let texts = &boot.gamedata.texts;
        let mut menu = WiredStyle::new(&ui.wired_style.root).dropdown();
        menu.rect.w = MODE_MENU_WIDTH;
        menu.items = delay_mode_options().iter().map(|(_, key)| texts.get(key).unwrap_or_else(|| key.to_string())).collect();
        let selected = delay_mode_options().iter().position(|(m, _)| *m == delay.mode).unwrap_or(0);
        let mut list = crate::windows::drop_list(ui, &menu, selected);
        list.origin = (button.x + button.w - MODE_MENU_WIDTH, button.y + button.h);
        self.mode_menu = Some(ModeMenu { control: id, window: list });
    }
}

impl Module<Client> for Wired {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let typed = ctx.state.focus.as_ref().filter(|f| f.is(NAME, FIELD)).map(|f| f.text.clone());
        match typed {
            Some(text) => {
                if let (Some(accepted), Some(focus)) = (self.typed(&text), ctx.state.focus.as_mut()) {
                    focus.text = accepted;
                }
            }
            None if self.focused.is_some() => {
                self.focused = None;
                self.dirty = true;
            }
            None => {}
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Some(kind) = WiredKind::from_event(name) {
            return self.open(ctx, kind, r);
        }
        match name {
            "Open" => {
                let stuff = r.int().unwrap_or(0);
                ctx.send("Open", |w| {
                    w.int(stuff);
                });
            }
            "WiredSaveSuccess" => self.close(ctx),
            "WiredValidationError" => {
                let Ok(error) = parse_wired_validation_error(r) else { return };
                let boot = ctx.state.boot.clone();
                let text = |key: &str| boot.as_ref().and_then(|b| b.gamedata.texts.get(key));
                let mut message = text(&error.localization_key).unwrap_or_else(|| error.localization_key.clone());
                for (key, value) in &error.parameters {
                    message = message.replace(&format!("%{key}%"), value);
                }
                let title = text(ERROR_TITLE).unwrap_or_else(|| ERROR_TITLE_FALLBACK.into());
                alert(ctx, title, message);
                if let Some(editor) = self.editor.as_mut() {
                    editor.set_save_disabled(false);
                    self.dirty = true;
                }
            }
            "WiredRewardResult" => {
                let reason = r.int().unwrap_or(0);
                match reason {
                    PRODUCT_DONATED => alert(ctx, "${wiredfurni.rewardsuccess.title}", "${wiredfurni.rewardsuccess.body}"),
                    BADGE_DONATED => alert(ctx, "${wiredfurni.badgereceived.title}", "${wiredfurni.badgereceived.body}"),
                    _ => alert(ctx, "${wiredfurni.rewardfailed.title}", format!("${{wiredfurni.rewardfailed.reason.{reason}}}")),
                }
            }
            "WiredPermissions" => {
                self.can_modify = r.bool().unwrap_or(false);
            }
            "ObjectRemove" => {
                let Ok(id) = parse_object_remove(r) else { return };
                match self.editor.as_mut() {
                    Some(editor) if editor.def.id == id => self.close(ctx),
                    Some(editor) => self.dirty |= editor.stuff_removed(id),
                    None => {}
                }
            }
            "CloseConnection" => self.close(ctx),
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomLeft => self.close(ctx),
            Event::Selected(Some(target)) => {
                let id = match target {
                    Target::Furni(id) => id,
                    Target::WallItem(id) => -id,
                    Target::Unit(_) => return,
                };
                if let Some(editor) = self.editor.as_mut() {
                    self.dirty |= editor.stuff_selected(id);
                }
            }
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Release { .. } => {
                self.drag = None;
                self.knob = None;
            }
            Event::Hover { x, y } => self.hover(x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(editor) = self.editor.as_ref() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let screen = (state.screen.width as i32, state.screen.height as i32);
        if self.dirty || self.window.is_none() {
            self.dirty = false;
            let mut env = ClientEnv { ui, text: &mut state.text, texts: &boot.gamedata.texts };
            let root = Layouter::new(WiredStyle::new(&ui.wired_style.root), &mut env, &editor.form, self.focused)
                .frame(&editor.form.blocks, editor.width_modifier());
            let origin = match (self.window.as_ref(), self.saved_position) {
                (Some(w), _) => w.origin,
                (None, Some(saved)) => saved,
                (None, None) => ((screen.0 - root.rect.w) / 2, (screen.1 - root.rect.h) / 2),
            };
            let mut window = Window::new(root);
            window.origin = origin;
            self.window = Some(window);
        }
        if let Some(window) = self.window.as_mut() {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
        }
        if let Some(menu) = self.mode_menu.as_mut() {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut menu.window, &mut state.ui);
        }
        if let Some(c) = self.confirm.as_mut() {
            if !c.placed {
                crate::windows::autosize(&mut c.window, ui, &mut state.text);
                let rect = c.window.root.rect;
                c.window.origin = ((screen.0 - rect.w) / 2, (screen.1 - rect.h) / 2);
                c.placed = true;
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut c.window, &mut state.ui);
        }
    }
}
