use super::form::{Control, ControlId, HeaderButton, OptionSearch, Pick, delay_mode_options};
use super::hit::Hit;
use super::layout::slider_reference;
use super::frame_menu::item_at;
use super::search_menu::{self, Search};
use super::style::WiredStyle;
use super::{FIELD, ModeMenu, NAME, Surface, Wired, texts, toast};
use crate::host::{Ctx, Focus};
use crate::windows::copying;

const MODE_MENU_WIDTH: i32 = 90;
const API_DOCS_LINK: &str = "wired.api.docs.link";
const CONFIRM_OK: &str = "_alert_button_ok";
const CONFIRM_CANCEL: [&str; 2] = ["_alert_button_cancel", "header_button_close"];

impl Wired {
    pub(super) fn with_control(&mut self, id: ControlId, f: impl FnOnce(&mut Control)) {
        let Some(editor) = self.editor.as_mut() else { return };
        if let Some(control) = editor.form.control_mut(id) {
            f(control);
        }
        let request = editor.element.changed(&mut editor.form, Some(id));
        self.requests.push(request);
        self.dirty = true;
    }

    fn focus(&mut self, ctx: &mut Ctx, id: ControlId) {
        let Some(editor) = self.editor.as_ref() else { return };
        let text = match editor.form.control(id) {
            Some(Control::Input(t)) if !t.disabled && !t.readonly => t.text.clone(),
            Some(Control::Slider(s)) => s.number.as_ref().map(|n| n.text.clone()).unwrap_or_default(),
            Some(Control::Delay(d)) => d.number.text.clone(),
            Some(Control::Number(n)) => n.text.clone(),
            Some(Control::Value(v)) => v.text().to_string(),
            _ => return,
        };
        self.searching = None;
        self.focused = Some(id);
        ctx.state.focus = Some(Focus::new(NAME, FIELD, text));
        self.dirty = true;
    }

    pub(super) fn typed(&mut self, text: &str) -> Option<String> {
        let id = self.focused?;
        let editor = self.editor.as_mut()?;
        let accepted = match editor.form.control_mut(id)? {
            Control::Input(t) => {
                if t.text == text {
                    return None;
                }
                t.type_text(text);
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
            Control::Number(n) => {
                if n.text == text {
                    return None;
                }
                let filtered: String = text.chars().filter(|&c| n.allows(c)).collect();
                n.edit(&filtered);
                filtered
            }
            Control::Value(v) => {
                if v.text() == text {
                    return None;
                }
                v.typed(text);
                text.to_string()
            }
            _ => return None,
        };
        let request = editor.element.changed(&mut editor.form, Some(id));
        self.requests.push(request);
        self.dirty = true;
        let accepted = match editor.form.control(id) {
            Some(Control::Input(t)) => t.text.clone(),
            Some(Control::Number(n)) => n.text.clone(),
            _ => accepted,
        };
        (accepted != text).then_some(accepted)
    }

    fn hover_sources(&mut self, x: i32, y: i32) {
        let hit = self.surface_under(x, y).and_then(|s| self.surface(s)).and_then(|w| w.hit(x, y)).and_then(|p| Hit::from_path(&p));
        let over = match hit {
            Some(Hit::Source(id, option)) => Some((id, option)),
            _ => None,
        };
        let picks = match hit {
            Some(Hit::Picks(id)) => Some(id),
            _ => self.hovered_popup_picks(x, y),
        };
        let Some(editor) = self.editor.as_mut() else { return };
        if editor.form.picks.hovered != picks {
            editor.form.picks.hovered = picks;
            self.dirty = true;
        }
        for (i, control) in editor.form.controls.iter_mut().enumerate() {
            if let Control::SourceType(t) = control {
                let hovered = over.filter(|(id, _)| id.0 == i).map(|(_, o)| o);
                if t.hovered != hovered {
                    t.hovered = hovered;
                    self.dirty = true;
                }
            }
        }
    }

    pub(super) fn pick_furni_list(&mut self, id: ControlId) {
        if let Some(editor) = self.editor.as_mut() {
            super::advanced_sections::pick(&mut editor.form, id);
            self.dirty = true;
        }
    }

    fn header_pressed(&mut self, ctx: &mut Ctx) {
        let Some(editor) = self.editor.as_ref() else { return };
        match editor.header_button() {
            Some(HeaderButton::Snapshot) => {
                let id = editor.def.id;
                ctx.send("ApplySnapshot", |w| {
                    w.int(id);
                });
            }
            Some(HeaderButton::VariableMenu(name)) => {
                ctx.emit(crate::host::Event::ClientLink(format!("wiredmenu/open/variable_overview/{name}")));
            }
            Some(HeaderButton::ViewLogs) => ctx.emit(crate::host::Event::ClientLink("wiredmenu/logs".into())),
            Some(HeaderButton::ApiDocs) => {
                if let Some(link) = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(API_DOCS_LINK)) {
                    crate::engine::browser::open(&link);
                }
            }
            None => {}
        }
    }

    fn collapse_dropdown(&mut self, control: ControlId) {
        if let Some(d) = self.editor.as_mut().and_then(|e| e.form.dropdown_mut(control)) {
            d.collapsed();
            self.dirty = true;
        }
    }

    pub(super) fn focused_area(&self) -> bool {
        let Some(id) = self.focused else { return false };
        self.editor.as_ref().and_then(|e| e.form.input(id)).is_some_and(|t| t.area.is_some())
    }

    fn enabled(&self, id: ControlId) -> bool {
        self.editor.as_ref().is_some_and(|e| e.form.enabled_controls().contains(&id))
    }

    fn close_menu(&mut self) {
        self.menu_open = false;
        self.menu_window = None;
        self.menu.hovered = None;
    }

    pub(super) fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.confirm.is_some() {
            return;
        }
        if self.covers_field(x, y) {
            ctx.state.text.field.ignore_press();
        }
        if self.menu_window.as_ref().is_some_and(|m| m.contains(x, y)) {
            return;
        }
        self.close_menu();
        if self.picker_press(ctx, x, y) {
            return;
        }
        let Some(surface) = self.surface_at(&ctx.state.ui, x, y) else { return };
        let Some(window) = self.surface(surface) else { return };
        if let Some(Hit::Knob(id)) = window.hit(x, y).and_then(|p| Hit::from_path(&p))
            && self.enabled(id)
        {
            self.knob = Some(id);
            return;
        }
        if let Some(Hit::Floor(id)) = window.hit(x, y).and_then(|p| Hit::from_path(&p))
            && self.enabled(id)
        {
            self.press_floor(ctx, id, x, y);
            return;
        }
        if window.drag_handle(x, y) {
            self.drag = Some((surface, (x - window.origin.0, y - window.origin.1)));
        }
    }

    pub(super) fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        if let Some((surface, (dx, dy))) = self.drag
            && let Some(window) = self.surface_mut(surface)
        {
            let from = window.origin;
            window.origin = (x - dx, y - dy);
            self.move_popups(ctx, surface, (x - dx - from.0, y - dy - from.1));
        }
        if let Some(id) = self.knob {
            self.drag_knob(id, x);
        }
        self.drag_floor(x, y);
        if let Some(c) = self.confirm.as_mut() {
            c.window.hover(x, y, false);
            return;
        }
        if let Some(menu) = self.mode_menu.as_mut() {
            menu.window.hover(x, y, false);
        }
        self.picker_hover(ctx, x, y);
        self.hierarchy_hover(ctx, x, y);
        if let Some(menu) = self.menu_window.as_ref() {
            let hovered = menu.hit(x, y).and_then(|p| item_at(&p));
            if hovered != self.menu.hovered {
                self.menu.hovered = hovered;
                self.dirty = true;
            }
        }
        if let Some(window) = self.window.as_mut() {
            window.hover(x, y, false);
        }
        for window in self.detached.iter_mut().flatten() {
            window.hover(x, y, false);
        }
        self.hover_sources(x, y);
    }

    fn drag_knob(&mut self, id: ControlId, x: i32) {
        let Some(window) = self.window_with(&Hit::Knob(id).name()) else { return };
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

    fn menu_clicked(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(menu) = self.menu_window.as_ref() else { return false };
        if !menu.contains(x, y) {
            self.close_menu();
            return false;
        }
        let action = menu.hit(x, y).and_then(|p| item_at(&p)).and_then(|i| self.menu.action(i));
        let Some(action) = action.filter(|a| !a.disabled(self.permissions(ctx))) else { return true };
        if !action.has_checkbox() {
            self.close_menu();
        }
        self.menu_action(ctx, action);
        true
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(c) = self.confirm.as_ref() {
            if !c.window.accepts(&ctx.state.ui, x, y) {
                return;
            }
            let path = c.window.hit(x, y).unwrap_or_default();
            let undo = c.undo;
            if path.iter().any(|p| p == CONFIRM_OK) {
                self.confirm = None;
                if undo.is_none() {
                    self.confirmed(ctx);
                }
            } else if path.iter().any(|p| CONFIRM_CANCEL.contains(&p.as_str())) {
                self.confirm = None;
                if let Some((id, option)) = undo {
                    self.uncheck(id, option);
                }
            }
            return;
        }
        if let Some(menu) = self.mode_menu.take() {
            let control = menu.control;
            if menu.window.contains(x, y) {
                let row = crate::windows::dropdown::picked(&menu.window, x, y);
                if let Some(search) = &menu.search {
                    match row.and_then(|row| search.option(row)) {
                        Some(option) => self.pick_option(ctx, control, option),
                        None => self.mode_menu = Some(menu),
                    }
                    return;
                }
                let Some(index) = row else {
                    self.collapse_dropdown(control);
                    return;
                };
                let picked = self.editor.as_mut().and_then(|e| e.form.dropdown_mut(control)).map(|d| d.pick(index));
                match picked {
                    Some(Pick::ShowMore) => {
                        self.dirty = true;
                        self.open_dropdown(ctx, control);
                        return;
                    }
                    Some(_) => self.with_control(control, |_| {}),
                    None => self.with_control(control, |c| {
                        if let Control::Delay(d) = c
                            && let Some(mode) = delay_mode_options().get(index).map(|o| o.0)
                        {
                            d.set_mode(mode);
                        }
                    }),
                }
                self.collapse_dropdown(control);
                return;
            }
            self.collapse_dropdown(control);
        }
        if self.hierarchy_click(ctx, x, y) || self.menu_clicked(ctx, x, y) || self.picker_click(ctx, x, y) {
            return;
        }
        let Some(surface) = self.surface_at(&ctx.state.ui, x, y) else { return };
        let Some(window) = self.surface(surface) else { return };
        if let Some(boot) = ctx.state.boot.clone()
            && let Some(text) = copying::copied_at(&boot.content.ui, &mut ctx.state.text, window, (x, y))
        {
            toast(ctx, &texts::copied(ctx.state.language_hotel(), &text));
            ctx.state.clipboard = Some(text);
            return;
        }
        let Some(hit) = window.hit(x, y).and_then(|p| Hit::from_path(&p)) else { return };
        if hit.control().is_some_and(|id| !self.enabled(id)) {
            return;
        }
        if let (Surface::Detached(index), Hit::Close) = (surface, hit) {
            if let Some(editor) = self.editor.as_mut() {
                let request = editor.element.detached_closed(&mut editor.form, super::form::DetachedId(index));
                self.requests.push(request);
                self.dirty = true;
            }
            return;
        }
        match hit {
            Hit::Close | Hit::Cancel => self.close(ctx),
            Hit::Menu => {
                self.close_menu();
                self.menu_open = true;
            }
            Hit::Save => {
                if !self.editor.as_ref().is_some_and(|e| e.save_disabled()) {
                    self.save(ctx);
                }
            }
            Hit::Snapshot => self.header_pressed(ctx),
            Hit::Radio(id, option) => self.with_control(id, |c| {
                if let Control::Radio(r) = c
                    && !r.is_disabled(option)
                {
                    r.select(option);
                }
            }),
            Hit::Check(id, option) => self.with_control(id, |c| {
                if let Control::Checks(checks) = c
                    && !checks.is_disabled(option)
                {
                    let on = checks.get(option);
                    checks.set(option, !on);
                    checks.last_toggled = Some(option);
                }
            }),
            Hit::Input(id) | Hit::Number(id) | Hit::Value(id) => self.focus(ctx, id),
            Hit::Source(id, option) => {
                self.with_control(id, |c| {
                    if let Control::SourceType(t) = c {
                        t.select(option);
                    }
                });
                if let Some(editor) = self.editor.as_mut() {
                    editor.retype_source(id);
                }
            }
            Hit::Picks(id) => self.pick_furni_list(id),
            Hit::Palette(id, index) => self.with_control(id, |c| {
                if let Control::Palette(p) = c {
                    p.select(index.max(0) as usize);
                }
            }),
            Hit::Sample(id, index) => self.with_control(id, |c| {
                if let Control::Samples(pad) = c {
                    pad.selected = index;
                }
            }),
            Hit::Pack(id, pack) => self.with_control(id, |c| {
                if let Control::Packs(grid) = c {
                    grid.picked = Some(pack);
                }
            }),
            Hit::Picker(id) => self.open_picker(ctx, id, false),
            Hit::ValueIcon(id) => self.open_picker(ctx, id, true),
            Hit::Left(id) | Hit::Right(id) => {
                let right = matches!(hit, Hit::Right(_));
                if let Some(editor) = self.editor.as_mut().filter(|e| e.form.source(id).is_some()) {
                    editor.step_source(id, right);
                    self.dirty = true;
                    return;
                }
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
            Hit::Tool(id, tool) => self.message_tool(ctx, id, tool),
            Hit::Knob(_) | Hit::Embed(_) | Hit::Floor(_) | Hit::Rule(..) => {}
            Hit::Mode(id) => self.open_mode_menu(ctx, id),
            Hit::Dropdown(id) => self.open_dropdown(ctx, id),
            Hit::Button(id) => {
                if let Some(editor) = self.editor.as_mut() {
                    let request = editor.element.pressed(&mut editor.form, id);
                    self.requests.push(request);
                    self.dirty = true;
                }
            }
            Hit::Expand(id) => self.with_control(id, |c| {
                if let Control::Expand(expanded) = c {
                    *expanded = !*expanded;
                }
            }),
        }
    }

    pub(super) fn rebuild_hierarchy(&mut self, ctx: &Ctx, id: ControlId) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let desktop = ctx.state.ui.desktop;
        let name = Hit::Dropdown(id).name();
        let Some(selector) = self.window_with(&name).and_then(|w| w.rect_of(&name)) else { return };
        let template = &boot.content.ui.hierarchical_dropdown.root;
        let (Some(column), Some(row)) = (template.find("column_template"), template.find("row_template")) else { return };
        let Some(h) = self.editor.as_mut().and_then(|e| e.form.hierarchy_mut(id)) else { return };
        if !h.is_open() {
            self.hierarchy_popup = None;
            return;
        }
        let width = super::hierarchy::Hierarchy::column_width(selector.w, desktop);
        let mut nodes = Vec::new();
        for depth in 0..h.columns.len() {
            let mut node = h.column(depth, (column, row), width, desktop, &|key| boot.gamedata.texts.get(key));
            let (w, height) = (node.rect.w, node.rect.h);
            let (x, y) = if depth == 0 {
                let x = selector.x.min(desktop.0 - w).max(0);
                let below = selector.y + selector.h;
                let y = if below + height > desktop.1 { selector.y - height } else { below };
                (x, y.max(0))
            } else {
                let parent = h.columns[depth - 1].rect;
                let hovered = h.columns[depth - 1].hovered.unwrap_or(0) as i32;
                let row_y = parent.y + 2 + hovered * row.rect.h - h.columns[depth - 1].scroll;
                let mut x = parent.x + parent.w - 1;
                if x + w > desktop.0 {
                    x = parent.x - w + 1;
                }
                (x.max(0), (row_y - 2).min(desktop.1 - height).max(0))
            };
            node.rect.x = x;
            node.rect.y = y;
            h.columns[depth].rect = ui::skin::Rect::new(x, y, w, height);
            nodes.push(node);
        }
        let root = ui::layout::Node { name: "hierarchy_popup".into(), rect: ui::skin::Rect::new(0, 0, desktop.0, desktop.1), children: nodes, ..Default::default() };
        let mut window = ui::window::Window::new(root);
        window.arrange();
        self.hierarchy_popup = Some((id, window));
    }

    pub(super) fn wheel_popups(&mut self, ctx: &Ctx, x: i32, y: i32, delta: i32) -> bool {
        if let Some(menu) = self.mode_menu.as_mut().filter(|m| m.window.contains(x, y)) {
            menu.window.scroll_at(x, y, delta);
            return true;
        }
        let Some((id, window)) = self.hierarchy_popup.as_mut() else { return false };
        let id = *id;
        let Some(h) = self.editor.as_mut().and_then(|e| e.form.hierarchy_mut(id)) else { return false };
        let Some(depth) = h.columns.iter().position(|c| c.rect.contains(x, y)) else { return false };
        if window.scroll_at(x, y, delta) {
            h.scroll_to(depth, super::hierarchy::column_scroll(&window.root, depth));
            self.rebuild_hierarchy(ctx, id);
        }
        true
    }

    fn hierarchy_hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let Some((id, window)) = self.hierarchy_popup.as_ref() else { return };
        let id = *id;
        let Some((depth, row)) = window.hit(x, y).and_then(|p| super::hierarchy::row_at(&p)) else { return };
        let Some(h) = self.editor.as_mut().and_then(|e| e.form.hierarchy_mut(id)) else { return };
        for (at, column) in h.columns.iter_mut().enumerate() {
            column.scroll = super::hierarchy::column_scroll(&window.root, at);
        }
        let before = h.columns.clone();
        h.hover(depth, row);
        if h.columns != before {
            self.rebuild_hierarchy(ctx, id);
        }
    }

    fn hierarchy_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some((id, window)) = self.hierarchy_popup.as_ref() else { return false };
        let id = *id;
        let inside = self.editor.as_ref().and_then(|e| e.form.hierarchy(id)).is_some_and(|h| h.columns.iter().any(|c| c.rect.contains(x, y)));
        if !inside {
            if let Some(h) = self.editor.as_mut().and_then(|e| e.form.hierarchy_mut(id)) {
                h.close();
            }
            self.hierarchy_popup = None;
            self.dirty = true;
            let on_selector = self.window_with(&Hit::Dropdown(id).name()).and_then(|w| w.rect_of(&Hit::Dropdown(id).name())).is_some_and(|r| r.contains(x, y));
            return on_selector;
        }
        let Some((depth, row)) = window.hit(x, y).and_then(|p| super::hierarchy::row_at(&p)) else { return true };
        let chosen = self.editor.as_mut().and_then(|e| e.form.hierarchy_mut(id)).and_then(|h| h.choose(depth, row));
        if chosen.is_some() {
            self.hierarchy_popup = None;
            self.with_control(id, |_| {});
        } else {
            self.rebuild_hierarchy(ctx, id);
        }
        true
    }

    pub(super) fn open_dropdown(&mut self, ctx: &mut Ctx, id: ControlId) {
        if let Some(h) = self.editor.as_mut().and_then(|e| e.form.hierarchy_mut(id)) {
            if h.open() {
                self.rebuild_hierarchy(ctx, id);
            }
            return;
        }
        let (Some(boot), Some(window), Some(editor)) = (ctx.state.boot.clone(), self.window_with(&Hit::Dropdown(id).name()), self.editor.as_ref()) else {
            return;
        };
        let Some(dropdown) = editor.form.dropdown(id).filter(|d| !d.disabled) else { return };
        let Some(node) = window.root.find(&Hit::Dropdown(id).name()) else { return };
        let Some(at) = window.rect_of(&Hit::Dropdown(id).name()) else { return };
        if dropdown.search == OptionSearch::ByName {
            let search = Search::new(node.clone(), at, dropdown.index(), search_menu::hint(ctx));
            return self.open_search(ctx, id, search);
        }
        let ui = &boot.content.ui;
        let list = crate::windows::drop_list(ui, &mut ctx.state.text, node, at, dropdown.index(), ctx.state.ui.desktop);
        self.mode_menu = Some(ModeMenu { control: id, window: list, search: None });
    }

    fn open_mode_menu(&mut self, ctx: &mut Ctx, id: ControlId) {
        let (Some(boot), Some(window), Some(editor)) = (ctx.state.boot.clone(), self.window_with(&Hit::Mode(id).name()), self.editor.as_ref()) else {
            return;
        };
        let Some(delay) = editor.form.delay(id) else { return };
        let Some(button) = window.rect_of(&Hit::Mode(id).name()) else { return };
        let ui = &boot.content.ui;
        let texts = &boot.gamedata.texts;
        let kind = editor.form.style;
        let mut menu = WiredStyle::new(kind, kind.template(&ui.wired_styles)).dropdown();
        menu.rect.w = MODE_MENU_WIDTH;
        menu.items = delay_mode_options().iter().map(|(_, key)| texts.get(key).unwrap_or_else(|| key.to_string())).collect();
        let selected = delay_mode_options().iter().position(|(m, _)| *m == delay.mode).unwrap_or(0);
        let at = ui::skin::Rect::new(button.x + button.w - MODE_MENU_WIDTH, button.y + button.h, MODE_MENU_WIDTH, menu.rect.h);
        let list = crate::windows::drop_list(ui, &mut ctx.state.text, &menu, at, Some(selected), ctx.state.ui.desktop);
        self.mode_menu = Some(ModeMenu { control: id, window: list, search: None });
    }
}
