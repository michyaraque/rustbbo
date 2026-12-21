use proto::messages::ContextMenuEntry;

use super::super::super::form::{AssetButton, Block, Caption, Control, ControlId, DropdownOption, Form, List, collapsible, section};
use super::super::super::hierarchy::{self, Hierarchy};
use super::super::super::sources::{self, SourceTypes};
use super::{Def, Logic, Request, checked, checks, dropdown, dropdown_value, set_checked};

const UNCONFIGURED: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredUIIsOpen {
    option: ControlId,
}

impl Logic for WiredUIIsOpen {
    fn build(form: &mut Form) -> Self {
        let option = checks(form, vec![(0, Caption::key("wiredfurni.params.ui_is_open.option"))]);
        let open = form.add(Control::Expand(false));
        form.blocks.push(collapsible(Caption::key("wired.ui.window_id"), Block::Control(option), open));
        Self { option }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_checked(form, self.option, 0, def.int(0) != 0);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(checked(form, self.option, 0))]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserClicksContextMenu {
    sources: ControlId,
    selection: ControlId,
    menus: Vec<ContextMenuEntry>,
}

impl UserClicksContextMenu {
    fn source(&self, form: &Form) -> i32 {
        form.source_types(self.sources).map_or(sources::USERS, |t| t.selected)
    }

    fn refresh(&self, form: &mut Form, current: &str) {
        let users = self.source(form) == sources::USERS;
        let mut options = vec![DropdownOption::new(UNCONFIGURED, Caption::key("wiredfurni.context_menu.unconfigured"))];
        let mut selected = UNCONFIGURED;
        for m in self.menus.iter().filter(|m| m.for_users == users) {
            options.push(DropdownOption::new(m.id, Caption::Raw(m.name.clone())));
            if m.name == current {
                selected = m.id;
            }
        }
        if let Some(d) = form.dropdown_mut(self.selection) {
            d.reinit(options, selected);
        }
    }
}

impl Logic for UserClicksContextMenu {
    fn build(form: &mut Form) -> Self {
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let selection = dropdown(form, Vec::new());
        form.blocks.push(section(Caption::key("wiredfurni.context_menu.id"), Block::Control(selection)));
        Self { sources, selection, menus: Vec::new() }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(vec![sources::FURNI, sources::USERS], def.int(0));
        }
        self.menus = def.def.context.context_menus.clone().unwrap_or_default();
        self.refresh(form, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![self.source(form)]
    }

    fn string_param(&self, form: &Form) -> String {
        if dropdown_value(form, self.selection) == UNCONFIGURED {
            return String::new();
        }
        let selected = dropdown_value(form, self.selection);
        self.menus.iter().find(|m| m.id == selected).map(|m| m.name.clone()).unwrap_or_default()
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.sources {
            let current = self.string_param(form);
            self.refresh(form, &current);
        }
        Request::None
    }

    fn header_sources(&self) -> Option<ControlId> {
        Some(self.sources)
    }
}

const INPUT_ROWS: usize = 10;
const INVALID_SELECTION: &str = "wired.ui.input.invalid_selection";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiveUIInput {
    rows: Vec<(ControlId, ControlId)>,
    add: ControlId,
    count: usize,
}

impl ReceiveUIInput {
    fn value(form: &Form, id: ControlId) -> String {
        form.hierarchy(id).map(|h| h.value.clone()).unwrap_or_default()
    }

    fn select(form: &mut Form, id: ControlId, value: &str) {
        if let Some(h) = form.hierarchy_mut(id) {
            h.select(value);
        }
    }

    fn refresh(&self, form: &mut Form) {
        for (i, &(picker, remove)) in self.rows.iter().enumerate() {
            form.set_visible(picker, i < self.count);
            form.set_section_disabled(remove, self.count <= 1);
        }
        form.set_visible(self.add, self.count < self.rows.len());
    }
}

impl Logic for ReceiveUIInput {
    fn build(form: &mut Form) -> Self {
        let mut items = Vec::with_capacity(INPUT_ROWS + 1);
        let mut rows = Vec::with_capacity(INPUT_ROWS);
        for _ in 0..INPUT_ROWS {
            let picker = form.add(Control::Hierarchy(Hierarchy::default()));
            let remove = form.add(Control::Asset(AssetButton { asset: "input_remove", tooltip: "wired.ui.input.remove" }));
            items.push(Block::List(List::row(vec![Block::Control(picker), Block::Control(remove)]).keyed(picker)));
            rows.push((picker, remove));
        }
        let add = form.add(Control::Button(Caption::key("wired.ui.input.add")));
        items.push(Block::Control(add));
        form.blocks.push(section(Caption::key("wired.ui.input.title"), Block::List(List::vertical(items))));
        Self { rows, add, count: 1 }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let options = hierarchy::from_paths(def.def.context.ui_input_paths.as_deref().unwrap_or_default());
        let values: Vec<&str> = if def.string().is_empty() { Vec::new() } else { def.string().split('\t').collect() };
        self.count = values.len().clamp(1, self.rows.len());
        for (i, &(picker, _)) in self.rows.iter().enumerate() {
            if let Some(h) = form.hierarchy_mut(picker) {
                h.value.clear();
                h.set_options(options.clone());
                h.select(values.get(i).copied().unwrap_or_default());
            }
        }
        self.refresh(form);
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        self.rows[..self.count].iter().map(|&(picker, _)| Self::value(form, picker)).collect::<Vec<_>>().join("\t")
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.add {
            if self.count < self.rows.len() {
                Self::select(form, self.rows[self.count].0, "");
                self.count += 1;
            }
        } else if let Some(index) = self.rows.iter().position(|&(_, remove)| remove == control)
            && self.count > 1
        {
            for i in index..self.count - 1 {
                let next = Self::value(form, self.rows[i + 1].0);
                Self::select(form, self.rows[i].0, &next);
            }
            self.count -= 1;
            Self::select(form, self.rows[self.count].0, "");
        }
        self.refresh(form);
        Request::None
    }

    fn validate(&self, form: &Form) -> Option<String> {
        let param = self.string_param(form);
        if param.is_empty() {
            return None;
        }
        let values: Vec<&str> = param.split('\t').collect();
        values.iter().enumerate().any(|(i, v)| v.is_empty() || values.iter().position(|o| o == v) != Some(i)).then(|| INVALID_SELECTION.into())
    }
}
