use proto::messages::ContextMenuEntry;

use super::super::super::form::{Block, Caption, Control, ControlId, DropdownOption, Form, collapsible, section};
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
