mod columns;
mod fields;
mod filter;
mod location;
mod sections;
#[cfg(test)]
mod tests;

use proto::messages::{LeaderboardContext, LeaderboardLocation, WiredDefinition, WiredVariable};

use super::codec::{
    self, Encoded, MAX_COLUMNS, MAX_SELECTABLE_CHOICES, MIN_COLUMN_LABEL_LENGTH, MIN_TITLE_LENGTH, SORT_HIGHEST_VALUE, VALUE,
};
use super::config::{Config, NULL_VARIABLE_ID, OPERAND_VARIABLE};
use super::names;
use crate::modules::game_wired::form::{Caption, ControlId, DropdownOption, Form};
use crate::modules::game_wired::leaderboard_edit::{LeaderboardDraft, LeaderboardEdit};
use crate::modules::game_wired::value::OPTION_VARIABLE;
use crate::modules::game_wired::varpick::History;

const P: &str = "wiredfurni.params.variable_leaderboard.";
const TEXT_CONNECTION: i32 = 5;
const LAST_UPDATE: i32 = 2;
const CREATION: i32 = 3;
const LEVEL: i32 = 4;
const WIDTH_MEDIUM: i32 = 1;
const OTHER_TYPES: [i32; 5] = [VALUE, TEXT_CONNECTION, LAST_UPDATE, CREATION, LEVEL];
const ENTRIES_LABEL_MIN: i32 = 80;
const PAGE_SIZES: [&str; 3] = ["10", "15", "20"];
const ERROR: &str = "wiredfurni.error.variable_leaderboard.";

fn key(name: &str) -> Caption {
    Caption::key(format!("{P}{name}"))
}

fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Ids {
    title: ControlId,
    description: ControlId,
    sort: ControlId,
    page_size: ControlId,
    count: ControlId,
    types: [ControlId; MAX_COLUMNS],
    labels: [ControlId; MAX_COLUMNS],
    widths: [ControlId; MAX_COLUMNS],
    multi: ControlId,
    suggest: ControlId,
    names: [ControlId; MAX_SELECTABLE_CHOICES],
    filter_expand: ControlId,
    filter: ControlId,
    filter_variable: ControlId,
    compare: ControlId,
    operand: ControlId,
    tile_x: ControlId,
    tile_y: ControlId,
    offset_x: ControlId,
    altitude: ControlId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice {
    variable_id: String,
    technical: String,
    suggestion: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addon {
    ids: Ids,
    first_block: usize,
    block_count: usize,
    config: Option<Config>,
    invalid: bool,
    context: Option<LeaderboardContext>,
    variables: Option<Vec<WiredVariable>>,
    value_choices: bool,
    no_persistent_user: bool,
    too_many_choices: bool,
    column_count: usize,
    last_types: [i32; MAX_COLUMNS],
    choices: Vec<Choice>,
    location_active: bool,
    revision: u64,
}

impl Addon {
    pub fn edit_start(&mut self, def: &WiredDefinition, variables: Option<&[WiredVariable]>, form: &mut Form) {
        self.context = def.context.leaderboard.clone();
        self.variables = variables.map(<[WiredVariable]>::to_vec);
        self.invalid = false;
        self.config = match codec::decode(&def.int_params, &def.variable_ids, &def.string_param) {
            Ok(mut config) => {
                if let Some(context) = self.context.as_ref().filter(|_| def.string_param.is_empty()) {
                    config.location = LeaderboardLocation { tile_x: context.tile.0, tile_y: context.tile.1, offset_x: 0, altitude: 0 };
                }
                Some(config)
            }
            Err(_) => {
                self.invalid = true;
                None
            }
        };
        self.update_capabilities();
        self.initialize(form);
        self.rebuild(form);
    }

    fn update_capabilities(&mut self) {
        let persistent: Vec<_> = self.context.iter().flat_map(|c| c.choices.iter()).filter(|c| c.persistent).collect();
        self.value_choices = persistent.iter().any(|c| c.has_value);
        self.no_persistent_user = self.context.is_some() && persistent.is_empty();
        self.too_many_choices = self.context.as_ref().is_some_and(|c| c.total_candidate_count > MAX_SELECTABLE_CHOICES as i32);
    }

    fn initialize(&mut self, form: &mut Form) {
        let config = self.config.clone().unwrap_or_else(codec::fallback);
        set_text(form, self.ids.title, &config.title);
        set_text(form, self.ids.description, &config.description);
        self.column_count = config.columns.len();
        for row in 0..MAX_COLUMNS {
            let column = config.columns.get(row).cloned().unwrap_or_else(|| self.default_column(form, row));
            self.init_row(form, row, &column);
        }
        self.refresh_options(form);
        self.init_sort(form, config.sort_mode);
        if let Some(d) = form.dropdown_mut(self.ids.page_size) {
            let options = PAGE_SIZES.iter().enumerate().map(|(i, n)| DropdownOption::new(i as i32, Caption::Raw(n.to_string()))).collect();
            d.reinit(options, config.page_size_option);
        }
        self.init_filter(form, &config.filter);
        self.choices = self
            .context
            .iter()
            .flat_map(|c| c.choices.iter())
            .take(MAX_SELECTABLE_CHOICES)
            .map(|c| Choice {
                variable_id: c.variable_id.clone(),
                technical: c.technical_name.clone(),
                suggestion: names::suggest(&c.technical_name),
            })
            .collect();
        for (i, choice) in self.choices.iter().enumerate() {
            let shown = config.display_override(&choice.variable_id).filter(|n| !n.is_empty()).unwrap_or(&choice.suggestion).to_string();
            set_text(form, self.ids.names[i], &shown);
        }
        let overrides = self.display_overrides(form);
        if let Some(config) = self.config.as_mut() {
            config.set_display_overrides(overrides);
        }
        self.location_active = self.context.is_some() && !self.invalid && self.config.is_some();
        self.set_location_fields(form, config.location);
    }

    pub fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if !checked(form, self.ids.filter) {
            return;
        }
        if let Some(p) = form.variable_mut(self.ids.filter_variable) {
            p.finalize(history);
        }
        if checked(form, self.ids.compare)
            && let Some(v) = form.value_mut(self.ids.operand).filter(|v| v.option() == OPTION_VARIABLE)
        {
            v.finalize_selection(history);
        }
    }

    pub fn changed(&mut self, form: &mut Form, control: Option<ControlId>) {
        let Some(id) = control else { return };
        let ids = self.ids.clone();
        if id == ids.title || id == ids.description {
            let title = form.input(ids.title).map(|t| t.text.clone()).unwrap_or_default();
            let description = form.input(ids.description).map(|t| t.text.clone()).unwrap_or_default();
            if let Some(config) = self.config.as_mut() {
                config.title = title;
                config.description = description;
            }
        } else if id == ids.sort {
            let mode = form.dropdown(id).map_or(SORT_HIGHEST_VALUE, |d| d.selected);
            if let Some(config) = self.config.as_mut() {
                config.sort_mode = mode;
                self.init_sort(form, mode);
            }
        } else if id == ids.page_size {
            let option = form.dropdown(id).map_or(0, |d| d.selected);
            if let Some(config) = self.config.as_mut() {
                config.page_size_option = option;
            }
        } else if id == ids.count {
            let count = form.dropdown(id).map_or(self.column_count as i32, |d| d.selected).clamp(1, MAX_COLUMNS as i32) as usize;
            if count != self.column_count {
                for row in self.column_count.min(count)..self.column_count.max(count) {
                    let column = self.default_column(form, row);
                    self.init_row(form, row, &column);
                }
                self.column_count = count;
                self.refresh_options(form);
                self.columns_changed(form);
            }
        } else if let Some(row) = ids.types.iter().position(|&t| t == id) {
            self.row_changed(form, row, true);
        } else if let Some(row) = ids.labels.iter().chain(ids.widths.iter()).position(|&t| t == id) {
            self.row_changed(form, row % MAX_COLUMNS, false);
        } else if ids.names.contains(&id) {
            let overrides = self.display_overrides(form);
            if let Some(config) = self.config.as_mut() {
                config.set_display_overrides(overrides);
            }
        } else if id == ids.filter_variable {
            let selected = self.filter_selection(form);
            if checked(form, ids.compare) && selected.as_ref().is_none_or(|v| !v.has_value) {
                set_check(form, ids.compare, false);
            }
            self.sync_filter(form, Some(selected.map_or_else(|| NULL_VARIABLE_ID.to_string(), |v| v.id)));
            self.refresh_filter_state(form);
        } else if id == ids.filter || id == ids.compare {
            self.sync_filter(form, None);
            self.refresh_filter_state(form);
        } else if id == ids.operand {
            self.sync_filter(form, None);
        } else if [ids.tile_x, ids.tile_y, ids.offset_x, ids.altitude].contains(&id) && self.location_active {
            let location = self.location_fields(form);
            if let Some(config) = self.config.as_mut() {
                config.location = location;
            }
        }
        self.rebuild(form);
    }

    pub fn pressed(&mut self, form: &mut Form, control: ControlId) {
        if control != self.ids.suggest {
            return;
        }
        for (i, choice) in self.choices.iter().enumerate() {
            set_text(form, self.ids.names[i], &choice.suggestion);
        }
        let overrides = self.display_overrides(form);
        if let Some(config) = self.config.as_mut() {
            config.set_display_overrides(overrides);
        }
        self.rebuild(form);
    }

    fn encoded(&self) -> Option<Encoded> {
        if self.invalid || self.context.is_none() {
            return None;
        }
        codec::encode(self.config.as_ref()?).ok()
    }

    pub fn int_params(&self) -> Vec<i32> {
        self.encoded().map(|e| e.int_params).unwrap_or_default()
    }

    pub fn variable_ids(&self) -> Vec<String> {
        self.encoded().map(|e| e.variable_ids).unwrap_or_default()
    }

    pub fn string_param(&self) -> String {
        self.encoded().map(|e| e.string_param).unwrap_or_default()
    }

    pub fn validate(&self) -> Option<String> {
        let error = |name: &str| Some(format!("{ERROR}{name}"));
        let Some(config) = self.config.as_ref().filter(|_| !self.invalid) else { return error("invalid_configuration") };
        if self.context.is_none() {
            return error("missing_context");
        }
        if length(&config.title) < MIN_TITLE_LENGTH {
            return error("title_required");
        }
        if config.columns.iter().any(|c| length(&c.label) < MIN_COLUMN_LABEL_LENGTH) {
            return error("column_name_length");
        }
        if config.filter.enabled && is_null(&config.filter.variable_id) {
            return error("filter_required");
        }
        if config.filter.comparison && config.filter.operand == OPERAND_VARIABLE && is_null(&config.filter.operand_variable_id) {
            return error("global_operand_required");
        }
        codec::encode(config).err().and_then(|_| error("invalid_configuration"))
    }

    fn warning(&self) -> Option<&'static str> {
        if self.invalid {
            Some("warning.invalid_configuration")
        } else if self.context.is_none() {
            Some("warning.missing_context")
        } else if self.no_persistent_user {
            Some("warning.no_persistent_user")
        } else if self.too_many_choices {
            Some("warning.too_many_choices")
        } else {
            None
        }
    }

    pub fn edit_revision(&self) -> Option<u64> {
        (self.location_active && self.config.is_some() && self.context.is_some()).then_some(self.revision)
    }

    pub fn edit(&self) -> Option<LeaderboardEdit> {
        let config = self.config.as_ref().filter(|_| self.location_active)?;
        let context = self.context.as_ref()?;
        let choices = context
            .choices
            .iter()
            .map(|c| {
                let name = config.display_override(&c.variable_id).map_or_else(|| names::suggest(&c.technical_name), str::to_string);
                (c.variable_id.clone(), name)
            })
            .collect();
        let draft = LeaderboardDraft {
            title: config.title.clone(),
            description: config.description.clone(),
            columns: config.columns.clone(),
            sort_mode: config.sort_mode,
            page_size_option: config.page_size_option,
            location: config.location,
            choices,
        };
        Some(LeaderboardEdit { overlay_id: context.overlay_instance_id, revision: self.revision, draft, dragged: None })
    }
}

fn checked(form: &Form, id: ControlId) -> bool {
    form.checks(id).is_some_and(|c| c.get(0))
}

fn set_check(form: &mut Form, id: ControlId, on: bool) {
    if let Some(c) = form.checks_mut(id) {
        c.set(0, on);
    }
}

fn is_null(id: &str) -> bool {
    id.is_empty() || codec::is_null_variable_id(id)
}

fn set_text(form: &mut Form, id: ControlId, text: &str) {
    if let Some(t) = form.input_mut(id) {
        t.set(text);
    }
}
