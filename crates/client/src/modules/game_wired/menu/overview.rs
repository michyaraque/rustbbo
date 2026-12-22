use proto::messages::{VariableHolders, WiredVariable};
use ui::layout::Node;

use super::picker::TypePicker;
use crate::windows::table::{Align, Cell, Column, Table, TableEvent, TableRow};
use crate::modules::game_wired::variables::{self as vars, TARGET_CONTEXT, TARGET_FURNI, TARGET_GLOBAL, TARGET_USER, TYPE_CUSTOM, TYPE_INTERNAL};
use super::{Env, disable, set_caption};

const POLL_MS: f64 = 500.0;
const MAX_HIGHLIGHTS: usize = 1000;
const MAX_HIGHLIGHTS_WITH_VALUE: usize = 400;
const MAX_TEXT_CONNECTIONS: usize = 400;
const OWNERS_PAGE_SIZE: i32 = 50;

pub struct VariableRow(pub WiredVariable);

impl TableRow for VariableRow {
    fn id(&self) -> String {
        self.0.id.clone()
    }

    fn cell(&self, column: usize) -> Cell {
        Cell::text(if column == 0 { self.0.name.clone() } else { String::new() })
    }

    fn updated(&self, column: usize, old: &Self) -> bool {
        column == 0 && self.0.name != old.0.name
    }
}

pub struct PropertyRow {
    id: &'static str,
    label: String,
    value: String,
    inspectable: bool,
}

impl TableRow for PropertyRow {
    fn id(&self) -> String {
        self.id.into()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.label.clone()),
            1 if self.inspectable => Cell::text(self.value.clone()).inspectable(false, None),
            1 => Cell::text(self.value.clone()),
            _ => Cell::text(""),
        }
    }

    fn updated(&self, column: usize, old: &Self) -> bool {
        column == 1 && self.value != old.value
    }
}

pub struct TextRow {
    value: String,
    text: String,
}

impl TableRow for TextRow {
    fn id(&self) -> String {
        self.value.clone()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.value.clone()),
            1 => Cell::text(self.text.clone()).inspectable(false, None),
            _ => Cell::text(""),
        }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        false
    }
}

pub enum OverviewAction {
    ConfirmDeleteAll,
    TooManyHolders,
}

pub struct OverviewTab {
    pub list: Table<VariableRow>,
    pub properties: Table<PropertyRow>,
    pub texts: Table<TextRow>,
    pub picker: TypePicker,
    all: Option<Vec<WiredVariable>>,
    highlight: bool,
    pub highlighted: Vec<(i32, i32, Option<String>)>,
    last_request: f64,
    last_holders_request: f64,
    pending_focus: Option<String>,
    jump_to: Option<String>,
}

impl OverviewTab {
    pub fn new(table: &Node, env: &Env) -> Self {
        Self {
            list: Table::new(table, "ovl_", vec![Column::new("", 1.0, Align::None)], false, true),
            properties: Table::new(
                table,
                "ovp_",
                vec![
                    Column::new(env.loc("wiredmenu.variable_overview.properties.column.property"), 0.52, Align::None),
                    Column::new(env.loc("wiredmenu.variable_overview.properties.column.value"), 0.48, Align::None),
                ],
                true,
                true,
            ),
            texts: Table::new(
                table,
                "ovt_",
                vec![
                    Column::new(env.loc("wiredmenu.variable_overview.text.column.value"), 0.2, Align::None),
                    Column::new(env.loc("wiredmenu.variable_overview.text.column.text"), 0.8, Align::Right),
                ],
                true,
                true,
            ),
            picker: TypePicker::default(),
            all: None,
            highlight: false,
            highlighted: Vec::new(),
            last_request: f64::NEG_INFINITY,
            last_holders_request: f64::NEG_INFINITY,
            pending_focus: None,
            jump_to: None,
        }
    }

    pub fn ready(&self) -> bool {
        self.all.is_some()
    }

    pub fn wants_variables(&mut self, env: &Env) -> bool {
        if self.last_request < env.now - POLL_MS {
            self.last_request = env.now;
            return true;
        }
        false
    }

    pub fn start_viewing(&mut self, env: &Env) {
        self.all = None;
        self.last_request = env.now;
    }

    pub fn stop_viewing(&mut self) {
        if self.highlight {
            self.highlighted.clear();
        }
    }

    pub fn on_variables(&mut self, all: &[WiredVariable]) {
        self.all = Some(all.to_vec());
    }

    pub fn update(&mut self, env: &mut Env) {
        if self.can_highlight() && self.highlight && self.last_holders_request < env.now - POLL_MS {
            self.request_holders(env);
        }
    }

    pub fn initialize(&mut self, env: &mut Env, node: &mut Node) {
        if let Some(name) = self.pending_focus.take() {
            self.find_focus(&name, node);
        }
        self.update_list(env, node);
        self.update_properties(env);
        self.update_texts(node, env);
        self.update_buttons(env, node);
    }

    pub fn jump_to(&mut self, env: &mut Env, node: &mut Node, name: &str) {
        if self.ready() {
            self.find_focus(name, node);
            self.initialize(env, node);
        } else {
            self.pending_focus = Some(name.to_string());
        }
    }

    fn find_focus(&mut self, name: &str, node: &mut Node) {
        let prefix = format!("{name}.");
        let all = self.all.as_deref().unwrap_or_default();
        let mut found = None;
        for v in all.iter().filter(|v| !v.invisible) {
            if v.name == name {
                found = Some(v);
                break;
            }
            if found.is_none() && v.name.starts_with(&prefix) {
                found = Some(v);
            }
        }
        if let Some(v) = found {
            let (target, id) = (v.target, v.id.clone());
            self.picker.set_selected_type(node, target);
            self.jump_to = Some(id);
        }
    }

    fn selected(&self) -> Option<&WiredVariable> {
        self.list.selected().map(|r| &r.0)
    }

    fn selected_id(&self) -> String {
        self.selected().map_or_else(|| vars::NO_VARIABLE_ID.to_string(), |v| v.id.clone())
    }

    fn update_list(&mut self, env: &mut Env, node: &mut Node) {
        let had = self.list.selected_index().is_some();
        let kind = self.picker.selected_type();
        let rows: Vec<VariableRow> =
            self.all.iter().flatten().filter(|v| !v.invisible && v.target == kind).map(|v| VariableRow(v.clone())).collect();
        let jump = self.jump_to.take().and_then(|id| rows.iter().position(|r| r.0.id == id));
        let empty = rows.is_empty();
        let mut events: Vec<TableEvent> = self.list.set_rows(rows, env.now).into_iter().collect();
        match jump {
            Some(i) => events.extend(self.list.try_select(Some(i))),
            None if !had && !empty => events.extend(self.list.try_select(Some(0))),
            None if had && self.list.selected_index().is_none() => events.extend(self.list.try_select(Some(0))),
            None => {}
        }
        if events.iter().any(|e| matches!(e, TableEvent::Selected(_))) {
            self.on_select(env, node);
        }
    }

    fn can_highlight(&self) -> bool {
        self.selected().is_some_and(|v| {
            !v.requires_execution_context && v.variable_type != TYPE_INTERNAL && matches!(v.target, TARGET_USER | TARGET_FURNI)
        })
    }

    fn can_manage(&self) -> bool {
        self.selected().is_some_and(|v| !v.requires_execution_context && v.target == TARGET_USER && vars::is_persisted(v))
    }

    fn can_delete(&self, env: &Env) -> bool {
        env.write
            && self.selected().is_some_and(|v| {
                v.can_create_and_delete
                    && vars::is_persisted(v)
                    && matches!(v.target, TARGET_FURNI | TARGET_USER)
                    && v.variable_type == TYPE_CUSTOM
            })
    }

    fn update_buttons(&self, env: &Env, node: &mut Node) {
        disable(node, "highlight_holders_button", !self.can_highlight());
        disable(node, "manage_button", !self.can_manage());
        disable(node, "delete_button", !self.can_delete(env));
    }

    fn on_select(&mut self, env: &mut Env, node: &mut Node) {
        self.texts.reset_scrolling_next_update();
        self.update_properties(env);
        self.update_texts(node, env);
        if self.highlight {
            self.highlighted.clear();
            if self.can_highlight() {
                self.request_holders(env);
            }
        }
        self.update_buttons(env, node);
    }

    fn request_holders(&mut self, env: &mut Env) {
        self.last_holders_request = env.now;
        let id = self.selected_id();
        env.send("WiredGetAllVariableHolders", |w| {
            w.str(&id);
        });
    }

    pub fn on_holders(&mut self, env: &Env, holders: VariableHolders, viewing: bool) -> Option<OverviewAction> {
        if !self.highlight || !viewing || holders.variable.id != self.selected_id() {
            return None;
        }
        let v = &holders.variable;
        let limit = if v.has_value { MAX_HIGHLIGHTS_WITH_VALUE } else { MAX_HIGHLIGHTS };
        if holders.holders.len() > limit {
            let _ = env;
            return Some(OverviewAction::TooManyHolders);
        }
        self.highlighted = holders
            .holders
            .iter()
            .filter(|_| matches!(v.target, TARGET_FURNI | TARGET_USER))
            .map(|&(id, value)| (v.target, id, vars::value_with_string(v, value)))
            .collect();
        None
    }

    pub fn stop_highlight(&mut self, env: &Env, node: &mut Node) {
        self.highlight = false;
        set_caption(node, "highlight_holders_button", env.loc("wiredmenu.variable_overview.highlight_holders"));
        self.highlighted.clear();
    }

    fn start_highlight(&mut self, env: &mut Env, node: &mut Node) {
        self.highlight = true;
        set_caption(node, "highlight_holders_button", env.loc("wiredmenu.variable_overview.unhighlight_holders"));
        self.request_holders(env);
    }

    fn type_string(env: &Env, v: &WiredVariable) -> String {
        env.loc(&format!("wiredfurni.params.variables.idtype.{}", v.variable_type))
    }

    fn target_string(env: &Env, v: &WiredVariable) -> String {
        match v.target {
            TARGET_FURNI => env.loc("wiredfurni.params.sourcetype.furni"),
            TARGET_USER => env.loc("wiredfurni.params.sourcetype.users"),
            TARGET_GLOBAL => env.loc("wiredfurni.params.sourcetype.global"),
            TARGET_CONTEXT => env.loc("wiredfurni.params.sourcetype.context"),
            _ => String::new(),
        }
    }

    fn update_properties(&mut self, env: &Env) {
        let Some(v) = self.selected().cloned() else {
            self.properties.clear();
            return;
        };
        let yes_no = |b: bool| env.loc(if b { "wiredmenu.bool.yes" } else { "wiredmenu.bool.no" });
        let availability = env.loc_or(
            &format!("wiredfurni.params.variables.availability.{}", v.availability),
            &env.loc("wiredfurni.params.variables.availability.misc"),
        );
        let props: [(&'static str, String, bool); 12] = [
            ("name", v.name.clone(), true),
            ("type", Self::type_string(env, &v), false),
            ("target", Self::target_string(env, &v), false),
            ("availability", availability, false),
            ("has_value", yes_no(v.has_value), false),
            ("can_write_to", yes_no(v.can_write_value), false),
            ("can_create_delete", yes_no(v.can_create_and_delete), false),
            ("can_intercept", yes_no(v.can_intercept_changes), false),
            ("is_always_available", yes_no(v.always_available), false),
            ("can_read_creation_time", yes_no(v.can_read_creation_time), false),
            ("can_read_last_update_time", yes_no(v.can_read_last_update_time), false),
            ("is_text_connected", yes_no(vars::has_text_connector(&v)), false),
        ];
        let rows = props
            .into_iter()
            .map(|(id, value, inspectable)| PropertyRow {
                id,
                label: env.loc(&format!("wiredmenu.variable_overview.properties.{id}")),
                value,
                inspectable,
            })
            .collect();
        self.properties.set_rows(rows, env.now);
    }

    fn update_texts(&mut self, node: &mut Node, env: &Env) {
        let connector = self.selected().and_then(|v| v.text_connector.clone());
        let Some(connector) = connector else {
            self.texts.clear();
            disable(node, "variable_texts_table_container", true);
            return;
        };
        disable(node, "variable_texts_table_container", false);
        let mut values = connector.values.clone();
        values.sort_by_key(|(k, _)| *k);
        let mut rows = Vec::new();
        if values.len() <= MAX_TEXT_CONNECTIONS {
            rows.extend(values.into_iter().map(|(k, t)| TextRow { value: k.to_string(), text: t }));
        }
        if let Some(fallback) = connector.fallback {
            rows.push(TextRow { value: "_".into(), text: fallback });
        }
        self.texts.set_rows(rows, env.now);
    }

    pub fn press(&mut self, env: &mut Env, node: &mut Node, path: &[String]) {
        if self.list.owns(path) {
            let events = self.list.press(path);
            if events.iter().any(|e| matches!(e, TableEvent::Selected(_))) {
                self.on_select(env, node);
            }
        } else {
            self.list.click_away();
        }
        self.properties.press_or_away(path);
        self.texts.press_or_away(path);
    }

    pub fn click(&mut self, env: &mut Env, node: &mut Node, name: &str) -> Option<OverviewAction> {
        if node.find(name).is_some_and(|n| n.state == ui::skin::State::Disabled) {
            return None;
        }
        if let Some(kind) = self.picker.click(node, name) {
            let _ = kind;
            self.list.reset_scrolling_next_update();
            self.initialize(env, node);
            return None;
        }
        match name {
            "highlight_holders_button" => {
                if self.highlight {
                    self.stop_highlight(env, node);
                } else {
                    self.start_highlight(env, node);
                }
                None
            }
            "manage_button" if self.can_manage() => {
                let id = self.selected_id();
                env.send("WiredGetVariableOwnersPage", |w| {
                    w.str(&id).int(1).int(OWNERS_PAGE_SIZE).int(0).int(-1);
                });
                None
            }
            "delete_button" if self.can_delete(env) => Some(OverviewAction::ConfirmDeleteAll),
            _ => None,
        }
    }

    pub fn delete_confirmed(&mut self, env: &mut Env, node: &mut Node) {
        if !self.can_delete(env) {
            return;
        }
        self.stop_highlight(env, node);
        let id = self.selected_id();
        env.send("WiredDeleteAllVariableHolders", |w| {
            w.str(&id);
        });
    }
}
