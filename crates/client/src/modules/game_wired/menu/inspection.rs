use ahash::AHashMap;
use proto::messages::{
    INSPECTION_TYPE_FURNI, INSPECTION_TYPE_USER, VARIABLE_ACTION_CREATE, VARIABLE_ACTION_DELETE, VARIABLE_ACTION_SET_VALUE,
    WiredObjectInspection, WiredVariable,
};
use ui::layout::Node;
use ui::skin::State;

use super::picker::TypePicker;
use super::search::{self, Marks, VariableSearch};
use crate::modules::client_login::hotel;
use crate::windows::table::{Align, Cell, Column, Cut, Table, TableEvent, TableRow};
use crate::modules::game_wired::variables::{self as vars, TARGET_GLOBAL};
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};
use super::{Env, disable, set_visible};

const SEARCH_ROOM: &str = "variable_values_container";
const TABLE_ROOM: &str = "variable_values_table_container";
const SEARCH_GAP: i32 = 9;
const PICKER_CONTAINER: &str = "var_picker_container";
pub const VALUE_INPUT: &str = "value_input";

const POLL_VARIABLES_MS: f64 = 500.0;
const FLASH_RESTRICTION_COLOR: u32 = 16734003;
const PACKED_COLOR: u32 = 10158534;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Nothing,
    Fetching,
    Awaiting,
    Displaying,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueTexts {
    flash_text: String,
    flash_desc: String,
    packed_desc: String,
}

impl ValueTexts {
    pub fn new(env: &Env) -> Self {
        Self {
            flash_text: env.loc("wiredmenu.inspection.flash_restriction.text"),
            flash_desc: env.loc("wiredmenu.inspection.flash_restriction.desc"),
            packed_desc: env.loc("wiredmenu.inspection.packed_variable.desc"),
        }
    }
}

pub fn value_cell(v: &WiredVariable, value: i32, texts: &ValueTexts, highlight: bool, can_modify: bool) -> Cell {
    if !v.has_value {
        return Cell::text("");
    }
    if value == i32::MAX || value == i32::MIN {
        return Cell::text(texts.flash_text.clone()).tooltip(texts.flash_desc.clone(), FLASH_RESTRICTION_COLOR);
    }
    let editable = v.can_write_value && can_modify;
    match vars::packed_text(v, value) {
        Some(text) => Cell::text(text.clone())
            .inspectable(editable, Some(value.to_string()))
            .highlight(highlight)
            .tooltip(format!("{text}\n{}", texts.packed_desc), PACKED_COLOR),
        None => Cell::text(vars::value_with_string(v, value).unwrap_or_default())
            .inspectable(editable, Some(value.to_string()))
            .highlight(highlight),
    }
}

pub struct ValueRow {
    pub variable: WiredVariable,
    value: i32,
    can_modify: bool,
    highlight: bool,
    texts: ValueTexts,
    marks: Marks,
}

impl ValueRow {
    pub fn new(variable: WiredVariable, value: i32, can_modify: bool, highlight: bool, texts: ValueTexts) -> Self {
        Self { variable, value, can_modify, highlight, texts, marks: Marks::from([]) }
    }

    fn marked(self, marks: Marks) -> Self {
        Self { marks, ..self }
    }

    fn value_cell(&self) -> Cell {
        value_cell(&self.variable, self.value, &self.texts, self.highlight, self.can_modify)
    }
}

impl TableRow for ValueRow {
    fn id(&self) -> String {
        self.variable.id.clone()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.variable.name.clone())
                .inspectable(false, Some(self.variable.name.clone()))
                .cut(Cut::Middle)
                .marked(self.marks.clone()),
            1 => self.value_cell().marked(self.marks.clone()),
            _ => Cell::text(""),
        }
    }

    fn updated(&self, column: usize, old: &Self) -> bool {
        match column {
            0 => self.variable.name != old.variable.name,
            1 => {
                if self.can_modify != old.can_modify || self.variable.has_value != old.variable.has_value {
                    return true;
                }
                self.variable.has_value
                    && (self.value != old.value
                        || vars::connected_text(&self.variable, self.value) != vars::connected_text(&old.variable, old.value))
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    Clear,
    FurniInstructions,
    UserInstructions,
    Furni(i32),
    User(i32),
    Global,
}

pub struct InspectionTab {
    pub table: Table<ValueRow>,
    pub picker: TypePicker,
    phase: Phase,
    last_request: f64,
    variables: AHashMap<String, WiredVariable>,
    data: Option<WiredObjectInspection>,
    previous: (i32, i32),
    highlighting_for: Option<i32>,
    pub highlighted: Vec<i32>,
    removed_index: Option<usize>,
    pub preview: Preview,
    pinned: bool,
    pub var_picker: VariablePicker,
    pub value: String,
    pub search: VariableSearch,
}

pub enum InspectionAction {
    NeedVariables { refresh: bool },
    CreateBubble,
    FocusValue(String),
    FocusSearch,
    Created(WiredVariable),
}

impl InspectionTab {
    pub fn new(table: &Node, picker: &Node, env: &Env) -> Self {
        let columns = vec![
            Column::new(env.loc("wiredmenu.inspection.variables.variable"), 0.72, Align::None),
            Column::new(env.loc("wiredmenu.inspection.variables.value"), 0.28, Align::Right),
        ];
        Self {
            table: Table::new(table, "ins_", columns, true, true),
            picker: TypePicker::default(),
            phase: Phase::Nothing,
            last_request: f64::NEG_INFINITY,
            variables: AHashMap::default(),
            data: None,
            previous: (-1, 0),
            highlighting_for: None,
            highlighted: Vec::new(),
            removed_index: None,
            preview: Preview::Clear,
            pinned: false,
            var_picker: VariablePicker::new(picker, 0),
            value: "0".into(),
            search: VariableSearch::default(),
        }
    }

    pub fn add_search(&self, env: &mut Env, node: &mut Node) {
        let Some(boot) = env.ctx.state.boot.clone() else { return };
        let state = &mut *env.ctx.state;
        let field = state.views.root(search::VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &[]);
        if let Some((room, field)) = node.find_mut(SEARCH_ROOM).zip(field) {
            room.children.push(field);
            if let Some(table) = room.find_mut(TABLE_ROOM) {
                table.rect.y += SEARCH_GAP;
                table.resize(table.rect.w, table.rect.h - SEARCH_GAP);
            }
        }
    }

    pub fn type_search(&mut self, env: &Env, node: &mut Node, text: &str) {
        if self.search.type_text(text) {
            self.table.reset_scrolling_next_update();
            self.update_table(env, node);
        }
    }

    fn write_search(&self, env: &Env, node: &mut Node) {
        let language = env.ctx.state.language_hotel().map_or("", hotel::environment);
        self.search.write(node, language);
    }

    pub fn create(&mut self, env: &Env, node: &mut Node) {
        let width = node.find(PICKER_CONTAINER).map_or(0, |n| n.rect.w);
        self.var_picker.set_width(width);
        self.update_table(env, node);
        self.update_preview(node);
        set_visible(node, "create_var_bubble", false);
    }

    pub fn ready(&self) -> bool {
        matches!(self.phase, Phase::Nothing | Phase::Displaying)
    }

    fn object_id(&self) -> i32 {
        match self.data.as_ref() {
            Some(d) if d.kind == INSPECTION_TYPE_USER => d.user_index,
            Some(d) if d.kind == INSPECTION_TYPE_FURNI => d.object_id,
            _ => 0,
        }
    }

    fn request(&mut self, env: &mut Env, kind: i32, id: i32) {
        self.last_request = env.now;
        env.send("WiredGetVariablesForObject", |w| {
            w.int(kind).int(id);
        });
    }

    pub fn start_viewing(&mut self, env: &mut Env) {
        self.poll(env, false);
    }

    pub fn stop_viewing(&mut self, node: &mut Node) {
        self.clear_highlights();
        set_visible(node, "create_var_bubble", false);
    }

    fn poll(&mut self, env: &mut Env, keep: bool) {
        if self.phase != Phase::Displaying {
            return;
        }
        if !keep {
            self.phase = Phase::Fetching;
        }
        let (kind, id) = (self.data.as_ref().map_or(0, |d| d.kind), self.object_id());
        self.request(env, kind, id);
    }

    pub fn update(&mut self, env: &mut Env, node: &mut Node) {
        self.picker.apply(node);
        if self.last_request < env.now - POLL_VARIABLES_MS && self.ready() {
            self.poll(env, true);
        }
    }

    fn inspect(&mut self, env: &mut Env, node: &mut Node, kind: i32, id: i32, force: bool, viewing: bool) -> bool {
        if !viewing || (self.pinned && self.phase == Phase::Displaying && !force) {
            return false;
        }
        if force {
            self.pinned = true;
            set_pin(node, true);
        }
        let matches = self.picker.selected_type() == kind;
        if force && !matches {
            self.picker.set_selected_type(node, kind);
            self.update_preview(node);
        } else if !matches {
            return false;
        }
        if self.picker.selected_type() != kind {
            return false;
        }
        let same = self
            .data
            .as_ref()
            .is_some_and(|d| d.kind == kind && if kind == INSPECTION_TYPE_FURNI { d.object_id == id } else { d.user_index == id });
        if same {
            return false;
        }
        self.phase = Phase::Fetching;
        self.request(env, kind, id);
        true
    }

    pub fn inspect_furni(&mut self, env: &mut Env, node: &mut Node, id: i32, force: bool, viewing: bool) -> bool {
        self.inspect(env, node, INSPECTION_TYPE_FURNI, id, force, viewing)
    }

    pub fn inspect_user(&mut self, env: &mut Env, node: &mut Node, index: i32, force: bool, viewing: bool) -> bool {
        self.inspect(env, node, INSPECTION_TYPE_USER, index, force, viewing)
    }

    pub fn on_data(&mut self, node: &mut Node, data: WiredObjectInspection) -> Option<InspectionAction> {
        if !matches!(self.phase, Phase::Fetching | Phase::Displaying) || data.kind != self.picker.selected_type() {
            return None;
        }
        let old = self.data.replace(data);
        self.data_changed(node, old.as_ref());
        self.phase = Phase::Awaiting;
        let all_known = self.data.as_ref().is_some_and(|d| d.values.iter().all(|(id, _)| self.variables.contains_key(id)));
        Some(InspectionAction::NeedVariables { refresh: !all_known })
    }

    pub fn on_variables(&mut self, env: &Env, node: &mut Node, all: &[WiredVariable]) {
        self.variables = all.iter().map(|v| (v.id.clone(), v.clone())).collect();
        if self.phase == Phase::Awaiting {
            self.phase = Phase::Displaying;
            self.update_table(env, node);
            self.update_preview(node);
        }
    }

    pub fn on_not_found(&mut self, env: &Env, node: &mut Node) -> bool {
        if self.phase == Phase::Displaying {
            return false;
        }
        self.clear_data(env, node);
        self.update_preview(node);
        true
    }

    fn clear_data(&mut self, env: &Env, node: &mut Node) {
        self.phase = Phase::Nothing;
        let old = self.data.take();
        self.data_changed(node, old.as_ref());
        self.update_table(env, node);
    }

    fn data_changed(&mut self, node: &mut Node, old: Option<&WiredObjectInspection>) {
        let new = self.data.as_ref().map(|d| (d.kind, d.object_id, d.user_index));
        let moved = match (new, self.highlighting_for) {
            (None, _) => true,
            (Some((kind, object, _)), Some(furni)) => kind != INSPECTION_TYPE_FURNI || object != furni,
            _ => false,
        };
        if moved {
            self.clear_highlights();
        }
        let same = matches!((old, new), (Some(o), Some(n)) if (o.kind, o.object_id, o.user_index) == n);
        if !same {
            set_visible(node, "create_var_bubble", false);
        }
    }

    fn clear_highlights(&mut self) {
        self.highlighted.clear();
        self.highlighting_for = None;
    }

    pub fn update_preview(&mut self, node: &mut Node) {
        let kind = self.picker.selected_type();
        let global = kind == TARGET_GLOBAL;
        disable(node, "pin_option_container", global);
        if !global {
            set_pin(node, self.pinned);
        }
        let (furni, user) = (kind == INSPECTION_TYPE_FURNI, kind == INSPECTION_TYPE_USER);
        let no_wireds =
            self.data.as_ref().is_none_or(|d| d.kind != INSPECTION_TYPE_FURNI || d.configured_in_wireds.as_ref().is_none_or(Vec::is_empty));
        disable(node, "highlight_wired_btn", no_wireds);
        set_visible(node, "highlight_wired_btn", furni);
        self.preview = match (global, furni, user, self.phase) {
            (true, _, _, _) => Preview::Global,
            (_, false, false, _) => Preview::Clear,
            (_, true, _, Phase::Nothing) => Preview::FurniInstructions,
            (_, _, true, Phase::Nothing) => Preview::UserInstructions,
            (_, true, _, Phase::Displaying) => Preview::Furni(self.data.as_ref().map_or(0, |d| d.object_id)),
            (_, _, true, Phase::Displaying) => Preview::User(self.data.as_ref().map_or(0, |d| d.user_index)),
            _ => self.preview,
        };
        set_visible(node, "preview_instruction_furni", self.preview == Preview::FurniInstructions);
        set_visible(node, "preview_instruction_user", self.preview == Preview::UserInstructions);
        set_visible(node, "global_placeholder", self.preview == Preview::Global);
        set_visible(node, "preview_avatar", false);
        set_visible(node, "preview_pet", false);
        set_visible(node, "preview_image_bitmap", false);
    }

    fn update_table(&mut self, env: &Env, node: &mut Node) {
        match self.phase {
            Phase::Nothing => {
                self.table.clear();
                self.search.forget_rows();
                disable(node, TABLE_ROOM, true);
            }
            Phase::Displaying => {
                disable(node, TABLE_ROOM, false);
                let Some(data) = self.data.as_ref() else { return };
                let mut list: Vec<WiredVariable> = data.values.iter().filter_map(|(id, _)| self.variables.get(id).cloned()).collect();
                vars::sort(&mut list);
                let current = (data.kind, self.object_id());
                let same = current.1 == self.previous.1 && current.0 == self.previous.0;
                let rows: Vec<ValueRow> = list
                    .into_iter()
                    .filter(|v| !v.invisible)
                    .map(|v| ValueRow::new(v.clone(), data.value(&v.id).unwrap_or(0), env.write, same, ValueTexts::new(env)))
                    .map(|row| row.marked(self.search.marks()))
                    .collect();
                let rows = if self.table.is_editing() {
                    rows.into_iter().filter(|row| self.table.rows().iter().any(|shown| shown.id() == row.id())).collect()
                } else {
                    self.search.filter(rows, |row| (row.variable.name.clone(), row.value_cell().text))
                };
                let lost = self.table.set_rows(rows, env.now);
                self.previous = current;
                if lost.is_some() {
                    self.row_selected(None);
                }
            }
            Phase::Fetching | Phase::Awaiting => {}
        }
        self.write_search(env, node);
        self.update_buttons(env, node);
    }

    fn update_buttons(&self, env: &Env, node: &mut Node) {
        let (mut delete, mut add) = (false, false);
        if env.write && self.data.as_ref().is_some_and(|d| d.kind != TARGET_GLOBAL) {
            delete = self.table.selected().is_some_and(|r| r.variable.can_create_and_delete);
            add = true;
        }
        disable(node, "delete_var_btn", !delete);
        disable(node, "add_var_btn", !add);
    }

    fn row_selected(&mut self, index: Option<usize>) {
        if index.is_none()
            && let Some(removed) = self.removed_index.take()
        {
            let next = (removed < self.table.len()).then_some(removed);
            self.table.try_select(next);
        }
    }

    pub fn permissions_updated(&mut self, env: &Env, node: &mut Node) {
        self.update_buttons(env, node);
    }

    pub fn initialize(&mut self, env: &Env, node: &mut Node) {
        let _ = (env, node);
    }

    pub fn press(&mut self, env: &Env, node: &mut Node, path: &[String]) {
        for e in self.table.press_or_away(path) {
            if let TableEvent::Selected(i) = e {
                self.row_selected(i);
                self.update_buttons(env, node);
            }
        }
    }

    pub fn click_outside_bubble(&mut self, node: &mut Node, path: &[String]) {
        let inside = path.iter().any(|p| p == "create_var_bubble") || path.last().is_some_and(|p| p == "add_var_btn");
        if !inside {
            set_visible(node, "create_var_bubble", false);
        }
    }

    pub fn edit(&mut self, env: &mut Env, row: usize, column: usize, value: &str) {
        if column != 1 || !env.write {
            return;
        }
        let Some(v) = self.table.rows().get(row).map(|r| r.variable.clone()) else { return };
        if !v.has_value || !v.can_write_value {
            return;
        }
        let parsed = vars::int_from_string(value, i32::MIN, true);
        if parsed == i32::MIN {
            return;
        }
        let id = self.object_id();
        env.send("WiredSetObjectVariableValue", |w| {
            w.int(v.target).int(id).str(&v.id).int(parsed).int(VARIABLE_ACTION_SET_VALUE);
        });
    }

    pub fn click(&mut self, env: &mut Env, node: &mut Node, name: &str) -> Option<InspectionAction> {
        if node.find(name).is_some_and(|n| n.state == State::Disabled) {
            return None;
        }
        if let Some(kind) = self.picker.click(node, name) {
            self.clear_data(env, node);
            if kind == TARGET_GLOBAL {
                self.phase = Phase::Fetching;
                self.request(env, kind, 0);
            }
            self.update_preview(node);
            self.update_buttons(env, node);
            return None;
        }
        match name {
            "pin_checkbox" => {
                self.pinned = !self.pinned;
                set_pin(node, self.pinned);
                None
            }
            "highlight_wired_btn" => {
                self.highlighted.clear();
                let wireds = self.data.as_ref().and_then(|d| d.configured_in_wireds.clone()).unwrap_or_default();
                if self.highlighting_for.is_none() && !wireds.is_empty() {
                    self.highlighted = wireds;
                    self.highlighting_for = self.data.as_ref().map(|d| d.object_id);
                } else {
                    self.highlighting_for = None;
                }
                None
            }
            "delete_var_btn" => {
                let row = self.table.selected_index()?;
                let v = self.table.rows().get(row).map(|r| r.variable.clone())?;
                if !env.write || !v.can_create_and_delete || self.data.is_none() {
                    return None;
                }
                self.removed_index = Some(row);
                let id = self.object_id();
                env.send("WiredSetObjectVariableValue", |w| {
                    w.int(v.target).int(id).str(&v.id).int(0).int(VARIABLE_ACTION_DELETE);
                });
                None
            }
            "create_var_btn" => {
                let v = self.var_picker.selected()?;
                self.data.as_ref()?;
                let value = if v.has_value { vars::int_from_string(&self.value, 0, false) } else { 0 };
                let id = self.object_id();
                env.send("WiredSetObjectVariableValue", |w| {
                    w.int(v.target).int(id).str(&v.id).int(value).int(VARIABLE_ACTION_CREATE);
                });
                set_visible(node, "create_var_bubble", false);
                self.value = "0".into();
                self.refresh_picker(node);
                Some(InspectionAction::Created(v))
            }
            VALUE_INPUT => Some(InspectionAction::FocusValue(self.value.clone())),
            search::INPUT => Some(InspectionAction::FocusSearch),
            "add_var_btn" => {
                if node.find("create_var_bubble").is_some_and(|b| b.visible) {
                    set_visible(node, "create_var_bubble", false);
                    None
                } else {
                    Some(InspectionAction::CreateBubble)
                }
            }
            _ => None,
        }
    }

    pub fn open_create_bubble(&mut self, node: &mut Node, all: &[WiredVariable], room: i32, history: &History) {
        let held = self.data.as_ref().map(|d| d.values.iter().map(|(id, _)| id.clone()).collect()).unwrap_or_default();
        self.var_picker.init(all, PickFilter::Creatable { held, persisted_only: false }, "", self.picker.selected_type());
        self.var_picker.set_history(room, history);
        disable(node, "create_var_btn", true);
        set_visible(node, "create_var_bubble", true);
        self.refresh_picker(node);
    }

    pub fn refresh_picker(&self, node: &mut Node) {
        if let Some(container) = node.find_mut(PICKER_CONTAINER) {
            container.children = vec![self.var_picker.inline(container.rect.w)];
        }
        super::set_caption(node, VALUE_INPUT, self.value.clone());
    }

    pub fn picker_changed(&self, node: &mut Node, v: Option<&WiredVariable>) {
        disable(node, "value_setting", v.is_some_and(|v| !v.has_value));
        disable(node, "create_var_btn", v.is_none());
        self.refresh_picker(node);
    }
}

fn set_pin(node: &mut Node, on: bool) {
    if let Some(n) = node.find_mut("pin_checkbox") {
        n.state = if on { State::Selected } else { State::Default };
    }
}
