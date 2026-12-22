use proto::messages::LeaderboardColumn;

use super::super::codec::{self, MAX_COLUMNS, USERNAME, WIDTH_XL};
use super::fields::{count_options, default_label, type_options, width_options};
use super::{Addon, LAST_UPDATE, LEVEL, OTHER_TYPES, TEXT_CONNECTION, WIDTH_MEDIUM, key, set_text};
use crate::modules::game_wired::form::{DropdownOption, Form};

const SORTS: [(i32, &str); 6] =
    [(0, "highest_value"), (1, "lowest_value"), (2, "oldest_creation"), (3, "latest_creation"), (4, "oldest_update"), (5, "latest_update")];

impl Addon {
    pub(super) fn init_row(&mut self, form: &mut Form, row: usize, column: &LeaderboardColumn) {
        if let Some(d) = form.dropdown_mut(self.ids.types[row]) {
            d.reinit(type_options(row), column.kind);
            d.disabled = row == 0;
        }
        set_text(form, self.ids.labels[row], &column.label);
        if let Some(d) = form.dropdown_mut(self.ids.widths[row]) {
            d.reinit(width_options(), column.width);
        }
        self.last_types[row] = column.kind;
    }

    fn row_type(&self, form: &Form, row: usize) -> i32 {
        form.dropdown(self.ids.types[row]).map_or(-1, |d| d.selected)
    }

    pub(super) fn default_column(&self, form: &Form, row: usize) -> LeaderboardColumn {
        if row == 0 {
            return LeaderboardColumn { kind: USERNAME, label: default_label(USERNAME).into(), width: WIDTH_XL };
        }
        for kind in OTHER_TYPES {
            if !(0..row).any(|r| self.row_type(form, r) == kind) {
                return LeaderboardColumn { kind, label: default_label(kind).into(), width: codec::default_width(kind) };
            }
        }
        LeaderboardColumn { kind: LAST_UPDATE, label: default_label(LAST_UPDATE).into(), width: WIDTH_MEDIUM }
    }

    pub(super) fn refresh_options(&mut self, form: &mut Form) {
        for row in 0..MAX_COLUMNS {
            if let Some(d) = form.dropdown_mut(self.ids.types[row]) {
                let selected = d.selected;
                d.reinit(type_options(row), selected);
                d.disabled = row == 0;
            }
        }
        if let Some(d) = form.dropdown_mut(self.ids.count) {
            d.reinit(count_options(), self.column_count as i32);
        }
    }

    pub(super) fn column_info_visible(&self, form: &Form) -> bool {
        (0..self.column_count).any(|r| matches!(self.row_type(form, r), TEXT_CONNECTION | LEVEL))
    }

    pub(super) fn init_sort(&self, form: &mut Form, mode: i32) {
        let options = SORTS
            .iter()
            .filter(|(id, _)| *id > 1 || self.value_choices || *id == mode)
            .map(|&(id, name)| DropdownOption::new(id, key(&format!("sort.{name}"))))
            .collect();
        if let Some(d) = form.dropdown_mut(self.ids.sort) {
            d.reinit(options, mode);
        }
    }

    pub(super) fn columns(&self, form: &Form) -> Vec<LeaderboardColumn> {
        (0..self.column_count)
            .map(|r| LeaderboardColumn {
                kind: self.row_type(form, r),
                label: form.input(self.ids.labels[r]).map(|t| t.text.clone()).unwrap_or_default(),
                width: form.dropdown(self.ids.widths[r]).map_or(-1, |d| d.selected),
            })
            .collect()
    }

    pub(super) fn display_overrides(&self, form: &Form) -> Vec<(String, String)> {
        self.choices
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let text = form.input(self.ids.names[i]).map(|t| t.text.clone()).unwrap_or_default();
                (!text.is_empty() && text != c.suggestion).then(|| (c.variable_id.clone(), text))
            })
            .collect()
    }

    pub(super) fn row_changed(&mut self, form: &mut Form, row: usize, type_changed: bool) {
        if row >= self.column_count {
            return;
        }
        let kind = self.row_type(form, row);
        let previous = self.last_types[row];
        if type_changed {
            if let Some(t) = form.input_mut(self.ids.labels[row]).filter(|t| t.text == default_label(previous)) {
                t.set(default_label(kind));
            }
            if let Some(d) = form.dropdown_mut(self.ids.widths[row]).filter(|d| d.selected == codec::default_width(previous)) {
                d.selected = codec::default_width(kind);
            }
        }
        self.last_types[row] = kind;
        self.refresh_options(form);
        self.columns_changed(form);
    }

    pub(super) fn columns_changed(&mut self, form: &Form) {
        let columns = self.columns(form);
        if let Some(config) = self.config.as_mut() {
            config.columns = columns;
        }
    }
}
