use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::host::{Frame, State};
use crate::modules::game_wired::menu::table::{Column, Table, TableRow};
use crate::windows::dialog::{Dialog, named};
use crate::windows::{WindowPainter, autosize, text_width};

const EMPTY_TEXT: &str = "nothing_to_display_text";
const NAME_INPUT: &str = "network_name";
const STATUS: &str = "status_text";
pub const CLOSE: &str = "header_button_close";

pub fn is_name(path: &[String]) -> bool {
    named(path, NAME_INPUT)
}

pub struct Pane<R> {
    pub dialog: Dialog,
    pub table: Table<R>,
    pub name: String,
    container: &'static str,
    rendered: (i32, i32),
    relayout: bool,
    placed: bool,
    raise: bool,
}

impl<R: TableRow> Pane<R> {
    pub fn new(layout: &Node, container: &'static str, table: Table<R>) -> Self {
        let mut window = Window::new(layout.clone());
        window.visible = false;
        Self {
            dialog: Dialog::new(window),
            table,
            name: String::new(),
            container,
            rendered: (0, 0),
            relayout: true,
            placed: false,
            raise: false,
        }
    }

    pub fn table(template: &Node, prefix: &'static str, columns: Vec<Column>, can_select: bool) -> Table<R> {
        let mut template = template.clone();
        if let Some(text) = template.find_mut(EMPTY_TEXT) {
            text.visible = false;
        }
        Table::new(&template, prefix, columns, true, can_select)
    }

    pub fn is_showing(&self) -> bool {
        self.dialog.window.visible
    }

    pub fn show(&mut self) {
        self.dialog.window.visible = true;
        self.raise = true;
        self.relayout = true;
    }

    pub fn hide(&mut self) {
        self.dialog.window.visible = false;
        self.dialog.release();
    }

    pub fn caption(&mut self, node: &str, text: &str) {
        self.dialog.window.caption(node, text);
        self.relayout = true;
    }

    pub fn title(&mut self, text: &str) {
        self.dialog.window.root.set_caption(text);
        self.relayout = true;
    }

    pub fn status(&mut self, text: &str) {
        self.caption(STATUS, text);
    }

    pub fn show_status(&mut self, visible: bool) {
        self.dialog.window.show(STATUS, visible);
    }

    pub fn status_color(&mut self, color: u32) {
        if let Some(node) = self.dialog.window.node_mut(STATUS) {
            node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
        }
    }

    pub fn sync_name(&mut self, typed: Option<&str>) {
        if !self.is_showing() {
            return;
        }
        if let Some(text) = typed.filter(|t| *t != self.name) {
            self.name = text.to_owned();
        }
        if let Some(input) = self.dialog.window.node_mut(NAME_INPUT) {
            if input.caption != self.name {
                input.caption.clone_from(&self.name);
            }
            let caret = if typed.is_some() { "true" } else { "false" };
            if input.var("caret") != Some(caret) {
                input.vars.insert("caret".into(), caret.into());
            }
        }
    }

    fn draw_table(&mut self, ui: &UiContent, state: &mut State, now: f64) {
        let Some(container) = self.dialog.window.root.find(self.container) else { return };
        let size = (container.rect.w, container.rect.h);
        self.table.sync_scroll(container);
        self.table.animate(now);
        if !self.table.is_dirty() && size == self.rendered {
            return;
        }
        if let Some(container) = self.dialog.window.root.find_mut(self.container) {
            self.table.render(container, now, |node| text_width(ui, &mut state.text, node));
            self.rendered = size;
            self.relayout = true;
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame, now: f64) {
        if !self.is_showing() {
            return;
        }
        if !std::mem::replace(&mut self.placed, true) {
            self.dialog.window.center(state.screen.size());
        }
        self.draw_table(ui, state, now);
        let window = &mut self.dialog.window;
        if std::mem::take(&mut self.relayout) {
            autosize(window, ui, &mut state.text);
        }
        if std::mem::take(&mut self.raise) {
            state.ui.activate(window.id());
        }
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
