use std::rc::Rc;

use assets::gamedata::{Gamedata, Variables};
use ui::layout::Node;
use ui::window::Window;

use super::entries::{Choice, Entry, Kind, owners};
use crate::content::UiContent;
use crate::content::localization::fill;
use crate::engine::pick::Target;
use crate::host::{Frame, State};
use crate::windows::dialog::{Dialog, named};
use crate::windows::dropdown::{DropPopup, populate};
use crate::windows::table::{Align, Column, Table, TableEvent};
use crate::windows::{WindowPainter, autosize, text_width};

const TABLE: &str = "table_container";
const INPUT: &str = "text_input";
const PLACEHOLDER: &str = "search_placeholder";
const CLEAR: &str = "clear_button";
const AMOUNT: &str = "amount_indicator";
const CLOSE: &str = "header_button_close";
const TYPES: &str = "type_dropdown";
const OWNERS: &str = "username_dropdown";
const USER_TYPES: [i32; 3] = [1, 2, 4];
const LEAST_OWNERS: usize = 2;
const DISABLED_BLEND: f32 = 0.5;
const MARGIN: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Search,
    Clear,
    Menu,
}

impl Kind {
    pub const fn search_field(self) -> &'static str {
        match self {
            Self::Users => "user_chooser_search",
            Self::Furni => "furni_chooser_search",
        }
    }

    pub const fn cell_field(self) -> &'static str {
        match self {
            Self::Users => "user_chooser_cell",
            Self::Furni => "furni_chooser_cell",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Users => "widget.chooser.user.title",
            Self::Furni => "widget.chooser.furni.title",
        }
    }

    const fn amount(self) -> &'static str {
        match self {
            Self::Users => "new_user_chooser.amount_indicator",
            Self::Furni => "new_furni_chooser.amount_indicator",
        }
    }

    const fn menu(self) -> &'static str {
        match self {
            Self::Users => TYPES,
            Self::Furni => OWNERS,
        }
    }

    fn columns(self, texts: &Variables) -> Vec<Column> {
        let column = |key: &str, width: f32| Column::new(texts.get(key).unwrap_or_else(|| key.to_string()), width, Align::None);
        match self {
            Self::Users => vec![column("new_user_chooser.col.name", 0.65), column("new_user_chooser.col.type", 0.35)],
            Self::Furni => vec![
                column("new_furni_chooser.col.name", 0.5),
                column("new_furni_chooser.col.owner", 0.25),
                column("new_furni_chooser.col.id", 0.25),
            ],
        }
    }

    const fn table_prefix(self) -> &'static str {
        match self {
            Self::Users => "user_chooser_",
            Self::Furni => "furni_chooser_",
        }
    }
}

pub struct Panel {
    pub kind: Kind,
    pub dialog: Dialog,
    pub fingerprint: u64,
    pub text: String,
    table: Table<Rc<Entry>>,
    entries: Vec<Rc<Entry>>,
    owners: Vec<String>,
    popup: Option<DropPopup>,
    rendered: (i32, i32),
    relayout: bool,
    raise: bool,
}

impl Panel {
    pub fn new(kind: Kind, ui: &UiContent, texts: &Variables, screen: (i32, i32)) -> Self {
        let layout = match kind {
            Kind::Users => &ui.chooser.users,
            Kind::Furni => &ui.chooser.furni,
        };
        let mut window = Window::new(layout.root.clone());
        window.root.set_caption(&texts.get(kind.title()).unwrap_or_default());
        window.origin = (screen.0 - window.root.rect.w - MARGIN, MARGIN);
        Self {
            kind,
            dialog: Dialog::new(window),
            fingerprint: 0,
            text: String::new(),
            table: Table::new(&ui.table.root, kind.table_prefix(), kind.columns(texts), true, true),
            entries: Vec::new(),
            owners: Vec::new(),
            popup: None,
            rendered: (0, 0),
            relayout: true,
            raise: true,
        }
    }

    pub fn raise(&mut self) {
        self.raise = true;
    }

    pub fn set_entries(&mut self, gamedata: &Gamedata, entries: Vec<Rc<Entry>>, now: f64) {
        self.entries = entries;
        if self.kind == Kind::Furni {
            self.sync_owners(&gamedata.texts);
        }
        self.filter(&gamedata.texts, now);
    }

    fn sync_owners(&mut self, texts: &Variables) {
        let owners = owners(&self.entries);
        if owners.len() == self.owners.len() && !owners.is_empty() {
            return;
        }
        let everybody = texts.get("new_furni_chooser.owner_selector.default").unwrap_or_default();
        let options: Vec<String> = std::iter::once(everybody).chain(owners.iter().cloned()).collect();
        let selectable = options.len() > LEAST_OWNERS;
        self.owners = owners;
        self.popup = None;
        let window = &mut self.dialog.window;
        populate(window, OWNERS, options, 0);
        window.enable(OWNERS, selectable);
        if let Some(menu) = window.node_mut(OWNERS) {
            menu.blend = if selectable { 1.0 } else { DISABLED_BLEND };
        }
    }

    fn choice(&self) -> Choice<'_> {
        let selected = self.dialog.window.root.find(self.kind.menu()).and_then(ui::dropmenu::selection).unwrap_or(0);
        let Some(index) = selected.checked_sub(1) else { return Choice::All };
        match self.kind {
            Kind::Users => USER_TYPES.get(index).map_or(Choice::All, |&code| Choice::UserType(code)),
            Kind::Furni => self.owners.get(index).map_or(Choice::All, |owner| Choice::Owner(owner)),
        }
    }

    pub fn filter(&mut self, texts: &Variables, now: f64) {
        let choice = self.choice();
        let shown: Vec<Rc<Entry>> = self.entries.iter().filter(|entry| entry.matches(&self.text, choice)).cloned().collect();
        let amount = fill(&texts.get(self.kind.amount()).unwrap_or_default(), "amount", &shown.len().to_string());
        self.table.set_rows(shown, now);
        self.dialog.window.caption(AMOUNT, amount);
        self.relayout = true;
    }

    pub fn sync_input(&mut self, typed: Option<&str>) -> bool {
        let changed = typed.is_some_and(|typed| typed != self.text);
        if let Some(typed) = typed.filter(|_| changed) {
            self.text = typed.to_owned();
        }
        let window = &mut self.dialog.window;
        window.show(CLEAR, !self.text.is_empty());
        window.show(PLACEHOLDER, self.text.is_empty());
        if let Some(input) = window.node_mut(INPUT) {
            if input.caption != self.text {
                input.caption.clone_from(&self.text);
            }
            let caret = if typed.is_some() { "true" } else { "false" };
            if input.var("caret") != Some(caret) {
                input.vars.insert("caret".into(), caret.into());
            }
        }
        changed
    }

    pub fn press(&mut self, ui: &ui::window::Frame, x: i32, y: i32) -> Option<Target> {
        if self.popup.as_ref().is_some_and(|popup| popup.window.contains(x, y)) {
            return None;
        }
        if !self.dialog.press(ui, x, y) {
            self.table.click_away();
            return None;
        }
        let path = self.dialog.window.hit(x, y).unwrap_or_default();
        self.table.press_or_away(&path).into_iter().find_map(|event| match event {
            TableEvent::Clicked(row) => self.table.rows().get(row).map(|entry| entry.target),
            _ => None,
        })
    }

    pub fn hover(&mut self, ui: &ui::window::Frame, x: i32, y: i32) -> Option<Target> {
        if let Some(popup) = self.popup.as_mut() {
            popup.window.hover(x, y, false);
            if popup.window.contains(x, y) {
                return None;
            }
        }
        self.dialog.hover(x, y);
        let path = self.dialog.clicked(ui, x, y)?;
        self.table.row_at(&path).and_then(|row| self.table.rows().get(row)).map(|entry| entry.target)
    }

    pub fn pick(&mut self, x: i32, y: i32) -> Option<bool> {
        let popup = self.popup.take()?;
        if let Some(index) = popup.picked(x, y) {
            let menu = self.dialog.window.node_mut(popup.menu);
            return Some(menu.is_some_and(|menu| ui::dropmenu::select(menu, index)));
        }
        let owner = self.dialog.window.rect_of(popup.menu);
        let again = owner.is_some_and(|r| x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h);
        (again || popup.window.contains(x, y)).then_some(false)
    }

    pub fn click(&self, ui: &ui::window::Frame, x: i32, y: i32) -> Option<Option<Click>> {
        let path = self.dialog.clicked(ui, x, y)?;
        let has = |name: &str| named(&path, name);
        let enabled = |name: &str| self.dialog.window.root.find(name).is_some_and(|node| node.state != ui::skin::State::Disabled);
        Some(match self.kind.menu() {
            _ if has(CLOSE) => Some(Click::Close),
            _ if has(CLEAR) => Some(Click::Clear),
            _ if has(INPUT) => Some(Click::Search),
            menu if has(menu) && enabled(menu) => Some(Click::Menu),
            _ => None,
        })
    }

    pub fn open_menu(&mut self, ui: &UiContent, state: &mut State) {
        self.popup = DropPopup::open(ui, &mut state.text, &self.dialog.window, self.kind.menu(), state.ui.desktop);
    }

    pub fn inspect(&mut self, ui: &ui::window::Frame, x: i32, y: i32) -> Option<String> {
        let path = self.dialog.clicked(ui, x, y)?;
        self.table.double_click(&path)
    }

    pub fn end_inspection(&mut self) {
        self.table.cancel_edit();
    }

    pub fn scroll(&mut self, ui: &ui::window::Frame, x: i32, y: i32, delta: i32) {
        if self.dialog.window.accepts(ui, x, y) {
            self.dialog.window.scroll_at(x, y, delta);
        }
    }

    fn render_table(&mut self, ui: &UiContent, state: &mut State, now: f64) {
        let Some(container) = self.dialog.window.root.find(TABLE) else { return };
        let size = (container.rect.w, container.rect.h);
        self.table.sync_scroll(container);
        if !self.table.is_dirty() && size == self.rendered {
            return;
        }
        let Some(container) = self.dialog.window.root.find_mut(TABLE) else { return };
        self.table.render(container, now, |node: &Node| text_width(ui, &mut state.text, node));
        self.rendered = size;
        self.relayout = true;
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame, now: f64) {
        self.render_table(ui, state, now);
        let window = &mut self.dialog.window;
        if std::mem::take(&mut self.relayout) {
            autosize(window, ui, &mut state.text);
        }
        if std::mem::take(&mut self.raise) {
            state.ui.activate(window.id());
        }
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(window, &mut state.ui);
        if let Some(popup) = self.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
