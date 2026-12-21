use proto::messages::{LeaderboardColumn, LeaderboardContext, LeaderboardLocation, WiredDefinition, WiredVariable};
use ui::layout::Node;

use super::codec::{
    self, Encoded, MAX_COLUMN_LABEL_LENGTH, MAX_COLUMNS, MAX_DESCRIPTION_LENGTH, MAX_OFFSET_X, MAX_OVERRIDE_LENGTH, MAX_SELECTABLE_CHOICES,
    MAX_TITLE_LENGTH, MIN_COLUMN_LABEL_LENGTH, MIN_OFFSET_X, MIN_TITLE_LENGTH, SORT_HIGHEST_VALUE, USERNAME, VALUE, WIDTH_SMALL, WIDTH_XL,
};
use super::config::{Config, Filter, NULL_VARIABLE_ID, OPERAND_LITERAL, OPERAND_VARIABLE};
use super::names;
use crate::modules::game_wired::leaderboard_edit::{LeaderboardDraft, LeaderboardEdit};
use crate::modules::game_wired::controls::{NumberInput, TextInput};
use crate::modules::game_wired::form::{
    Block, Caption, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, List, Text, TextWidth, collapsible,
    section,
};
use crate::modules::game_wired::value::{OPTION_LITERAL, OPTION_VARIABLE, ValueOrVariable};
use crate::modules::game_wired::variables::{NO_VARIABLE_ID, TARGET_GLOBAL, TARGET_USER};
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

const P: &str = "wiredfurni.params.variable_leaderboard.";
const TEXT_CONNECTION: i32 = 5;
const LAST_UPDATE: i32 = 2;
const CREATION: i32 = 3;
const LEVEL: i32 = 4;
const WIDTH_MEDIUM: i32 = 1;
const WIDTH_LARGE: i32 = 2;
const OTHER_TYPES: [i32; 5] = [VALUE, TEXT_CONNECTION, LAST_UPDATE, CREATION, LEVEL];
const WIDTH_DROPDOWN: i32 = 82;
const ENTRIES_LABEL_MIN: i32 = 80;
const LOCATION_FIELD: i32 = 32;
const LOCATION_SPACING: i32 = 4;
const GENERAL_SPACING: i32 = 2;
const PAGE_SIZES: [&str; 3] = ["10", "15", "20"];
const SORTS: [(i32, &str); 6] =
    [(0, "highest_value"), (1, "lowest_value"), (2, "oldest_creation"), (3, "latest_creation"), (4, "oldest_update"), (5, "latest_update")];
const ERROR: &str = "wiredfurni.error.variable_leaderboard.";

fn key(name: &str) -> Caption {
    Caption::key(format!("{P}{name}"))
}

fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn default_label(kind: i32) -> &'static str {
    match kind {
        USERNAME => "Username",
        VALUE => "Value",
        LAST_UPDATE => "Last update",
        CREATION => "Creation",
        LEVEL => "Level",
        TEXT_CONNECTION => "Text",
        _ => "Column",
    }
}

fn type_caption(kind: i32) -> Caption {
    match kind {
        USERNAME => key("column.username"),
        VALUE => key("column.value"),
        LAST_UPDATE => key("column.last_update"),
        CREATION => key("column.creation"),
        LEVEL => key("column.level"),
        TEXT_CONNECTION => key("column.text_connection"),
        other => Caption::Raw(other.to_string()),
    }
}

fn type_options(row: usize) -> Vec<DropdownOption> {
    let types: &[i32] = if row == 0 { &[USERNAME] } else { &OTHER_TYPES };
    types.iter().map(|&t| DropdownOption::new(t, type_caption(t))).collect()
}

fn width_options() -> Vec<DropdownOption> {
    [(WIDTH_SMALL, "small"), (WIDTH_MEDIUM, "medium"), (WIDTH_LARGE, "large"), (WIDTH_XL, "xl")]
        .into_iter()
        .map(|(id, name)| DropdownOption::new(id, key(&format!("column_width.{name}"))))
        .collect()
}

fn count_options() -> Vec<DropdownOption> {
    (1..=MAX_COLUMNS as i32).map(|n| DropdownOption::new(n, Caption::Raw(n.to_string()))).collect()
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
    pub fn build(form: &mut Form) -> Self {
        let mut input = |max: usize, placeholder: Option<String>, show_limit: bool| {
            let mut t = TextInput::new(max);
            t.placeholder = placeholder;
            t.show_limit = show_limit;
            form.add(Control::Input(t))
        };
        let title = input(MAX_TITLE_LENGTH, None, true);
        let description = input(MAX_DESCRIPTION_LENGTH, None, true);
        let label_placeholder = Some(format!("{P}column_name"));
        let labels = std::array::from_fn(|_| input(MAX_COLUMN_LABEL_LENGTH, label_placeholder.clone(), false));
        let names = std::array::from_fn(|_| input(MAX_OVERRIDE_LENGTH, None, true));
        let mut dropdown = |width: DropdownWidth| form.add(Control::Dropdown(Dropdown::new(width)));
        let sort = dropdown(DropdownWidth::Flexible);
        let page_size = dropdown(DropdownWidth::OfText(key("entries_per_page"), ENTRIES_LABEL_MIN));
        let count = dropdown(DropdownWidth::Flexible);
        let types = std::array::from_fn(|_| dropdown(DropdownWidth::Flexible));
        let widths = std::array::from_fn(|_| dropdown(DropdownWidth::Fixed(WIDTH_DROPDOWN)));
        let multi = form.add(Control::Expand(false));
        let suggest = form.add(Control::Button(key("suggest")));
        let mut number = |min: i32, max: i32| form.add(Control::Number(NumberInput::new(0, min, max, LOCATION_FIELD, 0, false)));
        let tile_x = number(i32::MIN, i32::MAX);
        let tile_y = number(i32::MIN, i32::MAX);
        let offset_x = number(MIN_OFFSET_X, MAX_OFFSET_X);
        let altitude = number(i32::MIN, i32::MAX);
        let filter_variable = form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())));
        let operand = form.add(Control::Value(Box::new(ValueOrVariable::new(i32::MIN, i32::MAX, PickFilter::Any).with_targets(vec![TARGET_GLOBAL], false).with_source((0, 0)))));
        let Block::Section(mut operand_section) = section(key("filter.operand"), Block::Control(operand)) else { unreachable!() };
        operand_section.header = false;
        operand_section.splitter = false;
        let compare =
            form.add(Control::Checks(Checks::new(vec![(0, key("filter.compare"))]).with_under(0, Block::Section(operand_section))));
        let inner = List::vertical(vec![section(key("filter.variable"), Block::Control(filter_variable)), Block::Control(compare)]);
        let filter = form.add(Control::Checks(Checks::new(vec![(0, key("filter.enabled"))]).with_under(0, Block::List(inner))));
        let filter_expand = form.add(Control::Expand(false));
        let ids = Ids {
            title,
            description,
            sort,
            page_size,
            count,
            types,
            labels,
            widths,
            multi,
            suggest,
            names,
            filter_expand,
            filter,
            filter_variable,
            compare,
            operand,
            tile_x,
            tile_y,
            offset_x,
            altitude,
        };
        let mut addon = Self {
            ids,
            first_block: form.blocks.len(),
            block_count: 0,
            config: None,
            invalid: false,
            context: None,
            variables: None,
            value_choices: false,
            no_persistent_user: false,
            too_many_choices: false,
            column_count: 2,
            last_types: [codec::UNUSED; MAX_COLUMNS],
            choices: Vec::new(),
            location_active: false,
            revision: 0,
        };
        let blocks = addon.blocks(form);
        addon.block_count = blocks.len();
        form.blocks.extend(blocks);
        addon
    }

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

    fn init_filter(&mut self, form: &mut Form, filter: &Filter) {
        set_check(form, self.ids.filter, filter.enabled);
        set_check(form, self.ids.compare, filter.comparison);
        let literal = self.literal_for_form(&filter.literal);
        let all = self.variables.as_deref().unwrap_or(&[]);
        if let Some(p) = form.variable_mut(self.ids.filter_variable) {
            p.init(all, PickFilter::LeaderboardFilter, &filter.variable_id, TARGET_USER);
        }
        let option = if filter.operand == OPERAND_VARIABLE { OPTION_VARIABLE } else { OPTION_LITERAL };
        if let Some(v) = form.value_mut(self.ids.operand) {
            v.init(all, &filter.operand_variable_id, TARGET_GLOBAL, option, literal);
        }
        self.refresh_filter_state(form);
    }

    fn literal_for_form(&mut self, literal: &str) -> i32 {
        if literal.is_empty() {
            return 0;
        }
        let n = literal.trim().parse::<f64>().unwrap_or(f64::NAN);
        if n < f64::from(i32::MIN) || n > f64::from(i32::MAX) {
            self.invalid = true;
            return 0;
        }
        if n.is_finite() { n.trunc() as i32 } else { 0 }
    }

    fn has_eligible_filter_variable(&self) -> bool {
        self.variables.iter().flatten().any(|v| v.target == TARGET_USER && PickFilter::LeaderboardFilter.accepts(v))
    }

    fn filter_selection(&self, form: &mut Form) -> Option<WiredVariable> {
        form.variable_mut(self.ids.filter_variable).and_then(VariablePicker::selected)
    }

    fn refresh_filter_state(&mut self, form: &mut Form) {
        let enabled = checked(form, self.ids.filter);
        let eligible = self.has_eligible_filter_variable();
        let has_value = self.filter_selection(form).is_some_and(|v| v.has_value);
        let compare = checked(form, self.ids.compare);
        if let Some(c) = form.checks_mut(self.ids.filter) {
            c.set_disabled(0, !enabled && !eligible);
        }
        if let Some(c) = form.checks_mut(self.ids.compare) {
            c.set_disabled(0, !enabled || (!compare && !has_value));
        }
    }

    fn sync_filter(&mut self, form: &mut Form, explicit: Option<String>) {
        let selected = self.filter_selection(form);
        let operand = form.value_mut(self.ids.operand).map(|v| (v.option(), v.picker.selected(), v.number_value()));
        let (enabled, compare) = (checked(form, self.ids.filter), checked(form, self.ids.compare));
        let Some(config) = self.config.as_mut() else { return };
        if !enabled {
            config.filter = Filter::disabled();
            return;
        }
        let variable_id = canonical(explicit.unwrap_or_else(|| {
            let id = selected.map_or_else(|| NO_VARIABLE_ID.to_string(), |v| v.id);
            if is_null(&id) && !is_null(&config.filter.variable_id) { config.filter.variable_id.clone() } else { id }
        }));
        let mut filter = Filter { enabled: true, variable_id, ..Filter::disabled() };
        if compare && let Some((option, variable, literal)) = operand {
            filter.comparison = true;
            if option == OPTION_VARIABLE {
                filter.operand = OPERAND_VARIABLE;
                filter.operand_variable_id = canonical(variable.map_or_else(|| NO_VARIABLE_ID.to_string(), |v| v.id));
            } else {
                filter.operand = OPERAND_LITERAL;
                filter.literal = literal.to_string();
            }
        }
        config.filter = filter;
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

    fn init_row(&mut self, form: &mut Form, row: usize, column: &LeaderboardColumn) {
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

    fn default_column(&self, form: &Form, row: usize) -> LeaderboardColumn {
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

    fn refresh_options(&mut self, form: &mut Form) {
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

    fn column_info_visible(&self, form: &Form) -> bool {
        (0..self.column_count).any(|r| matches!(self.row_type(form, r), TEXT_CONNECTION | LEVEL))
    }

    fn init_sort(&self, form: &mut Form, mode: i32) {
        let options = SORTS
            .iter()
            .filter(|(id, _)| *id > 1 || self.value_choices || *id == mode)
            .map(|&(id, name)| DropdownOption::new(id, key(&format!("sort.{name}"))))
            .collect();
        if let Some(d) = form.dropdown_mut(self.ids.sort) {
            d.reinit(options, mode);
        }
    }

    fn columns(&self, form: &Form) -> Vec<LeaderboardColumn> {
        (0..self.column_count)
            .map(|r| LeaderboardColumn {
                kind: self.row_type(form, r),
                label: form.input(self.ids.labels[r]).map(|t| t.text.clone()).unwrap_or_default(),
                width: form.dropdown(self.ids.widths[r]).map_or(-1, |d| d.selected),
            })
            .collect()
    }

    fn display_overrides(&self, form: &Form) -> Vec<(String, String)> {
        self.choices
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let text = form.input(self.ids.names[i]).map(|t| t.text.clone()).unwrap_or_default();
                (!text.is_empty() && text != c.suggestion).then(|| (c.variable_id.clone(), text))
            })
            .collect()
    }

    fn set_location_fields(&self, form: &mut Form, location: LeaderboardLocation) {
        for (id, value) in [
            (self.ids.tile_x, location.tile_x),
            (self.ids.tile_y, location.tile_y),
            (self.ids.offset_x, location.offset_x),
            (self.ids.altitude, location.altitude),
        ] {
            if let Some(n) = form.number_mut(id) {
                n.set_value(value);
            }
        }
    }

    fn location_fields(&self, form: &Form) -> LeaderboardLocation {
        let v = |id| form.number(id).map_or(0, |n| n.value);
        LeaderboardLocation {
            tile_x: v(self.ids.tile_x),
            tile_y: v(self.ids.tile_y),
            offset_x: v(self.ids.offset_x),
            altitude: v(self.ids.altitude),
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

    fn row_changed(&mut self, form: &mut Form, row: usize, type_changed: bool) {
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

    fn columns_changed(&mut self, form: &Form) {
        let columns = self.columns(form);
        if let Some(config) = self.config.as_mut() {
            config.columns = columns;
        }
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
        if config.filter.comparison
            && config.filter.operand == OPERAND_VARIABLE
            && is_null(&config.filter.operand_variable_id)
        {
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

    pub fn set_location(&mut self, form: &mut Form, location: LeaderboardLocation) {
        if !self.location_active {
            return;
        }
        if let Some(config) = self.config.as_mut() {
            config.location = location;
        }
        self.set_location_fields(form, location);
        self.rebuild(form);
    }

    fn rebuild(&mut self, form: &mut Form) {
        self.revision += 1;
        let blocks = self.blocks(form);
        let end = (self.first_block + self.block_count).min(form.blocks.len());
        form.blocks.splice(self.first_block..end, blocks);
    }

    fn blocks(&self, form: &Form) -> Vec<Block> {
        vec![
            self.general(form),
            self.columns_section(form),
            self.multi_section(form),
            collapsible(key("section.filter"), Block::Control(self.ids.filter), self.ids.filter_expand),
            self.location_section(form),
        ]
    }

    fn general(&self, form: &Form) -> Block {
        let labels = vec![key("title"), key("description")];
        let label = |caption: Caption| Block::Text(Text { width: TextWidth::Widest(labels.clone()), ..Text::stretch(caption) });
        let mut items = Vec::new();
        if let Some(warning) = self.warning() {
            items.push(Block::Text(Text::multiline(key(warning)).colored(form.metrics().red_text_color)));
        }
        items.push(Block::List(List::row(vec![label(key("title")), Block::Control(self.ids.title)])));
        items.push(Block::List(List::row(vec![label(key("description")), Block::Control(self.ids.description)])));
        let entries = Text { width: TextWidth::AtLeast(ENTRIES_LABEL_MIN), ..Text::stretch(key("entries_per_page")) };
        let headings = List::line(vec![Block::Text(Text::overflow(key("section.sorting"))), Block::Text(entries)]);
        let pickers = List::row(vec![Block::Control(self.ids.sort), Block::Control(self.ids.page_size)]);
        items.push(Block::List(List::vertical(vec![Block::List(headings), Block::List(pickers)]).spaced(GENERAL_SPACING)));
        section(key("section.general"), Block::List(List::vertical(items)))
    }

    fn columns_section(&self, form: &Form) -> Block {
        let count = List::row(vec![Block::Text(Text::stretch(key("columns.count"))), Block::Control(self.ids.count)]);
        let mut items = vec![Block::List(count)];
        if !self.value_choices {
            items.push(Block::Text(Text::multiline(key("value_unavailable")).colored(form.metrics().soft_text_color)));
        }
        for row in 0..self.column_count {
            let cells =
                vec![Block::Control(self.ids.types[row]), Block::Control(self.ids.labels[row]), Block::Control(self.ids.widths[row])];
            items.push(Block::List(List::row(cells)));
        }
        if self.column_info_visible(form) {
            items.push(Block::Text(Text::multiline(key("column_type_info")).colored(form.metrics().soft_text_color)));
        }
        section(key("section.columns"), Block::List(List::vertical(items)))
    }

    fn multi_section(&self, form: &Form) -> Block {
        let labels: Vec<Caption> = self.choices.iter().map(|c| Caption::Raw(format!("{} =", c.technical))).collect();
        let mut items =
            vec![Block::Text(Text::multiline(key("multi_variable_info")).colored(form.metrics().soft_text_color)), Block::Control(self.ids.suggest)];
        for (i, label) in labels.iter().enumerate() {
            let text = Text { width: TextWidth::Widest(labels.clone()), ..Text::stretch(label.clone()) };
            items.push(Block::List(List::row(vec![Block::Text(text), Block::Control(self.ids.names[i])])));
        }
        collapsible(key("section.multi_variable"), Block::List(List::vertical(items)), self.ids.multi)
    }

    fn location_section(&self, form: &Form) -> Block {
        let published = self.context.as_ref().is_some_and(|c| c.overlay_instance_id > 0);
        let status = match (self.location_active, published) {
            (true, true) => "location.drag_published",
            (true, false) => "location.drag_status",
            (false, _) => "location.unavailable",
        };
        let dash = || Block::Text(Text::stretch(Caption::Raw("-".into())));
        let fields = List::row(vec![
            Block::Text(Text::stretch(key("location.tile"))),
            Block::Control(self.ids.tile_x),
            dash(),
            Block::Control(self.ids.tile_y),
            Block::Spacer,
            Block::Text(Text::stretch(key("location.offset"))),
            Block::Control(self.ids.offset_x),
            dash(),
            Block::Control(self.ids.altitude),
        ])
        .spaced(LOCATION_SPACING);
        let mut content = List::vertical(vec![Block::Text(Text::multiline(key(status)).colored(form.metrics().soft_text_color)), Block::List(fields)]);
        content.disabled = !self.location_active;
        section(key("section.location"), Block::List(content))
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

fn canonical(id: String) -> String {
    if is_null(&id) { NULL_VARIABLE_ID.to_string() } else { id }
}

fn set_text(form: &mut Form, id: ControlId, text: &str) {
    if let Some(t) = form.input_mut(id) {
        t.set(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{LeaderboardChoice, WiredContext};

    fn context() -> LeaderboardContext {
        let choice = |id: &str, name: &str| LeaderboardChoice {
            variable_id: id.into(),
            technical_name: name.into(),
            persistent: true,
            has_value: true,
            applicable_level_up_count: 0,
        };
        LeaderboardContext {
            overlay_instance_id: 0,
            tile: (6, 8),
            total_candidate_count: 2,
            choices: vec![choice("11", "total_points"), choice("12", "coins")],
        }
    }

    fn def(context: Option<LeaderboardContext>) -> WiredDefinition {
        let mut def = crate::modules::game_wired::elements::tests::addon_def(1005);
        def.context = WiredContext { leaderboard: context, ..WiredContext::default() };
        def
    }

    fn open(context: Option<LeaderboardContext>) -> (Addon, Form) {
        let mut form = Form::default();
        let mut addon = Addon::build(&mut form);
        addon.edit_start(&def(context), None, &mut form);
        (addon, form)
    }

    #[test]
    fn an_unpublished_box_starts_at_its_tile_with_default_columns_and_suggested_names() {
        let (addon, form) = open(Some(context()));
        let config = addon.config.as_ref().unwrap();
        assert_eq!((config.location.tile_x, config.location.tile_y), (6, 8));
        assert_eq!(addon.columns(&form).iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), vec!["Username", "Value"]);
        assert_eq!(form.input(addon.ids.names[0]).map(|t| t.text.as_str()), Some("Total Points"));
        assert_eq!(addon.validate(), Some("wiredfurni.error.variable_leaderboard.title_required".into()));
        assert!(addon.int_params().is_empty());
    }

    #[test]
    fn editing_the_form_produces_a_saveable_configuration() {
        let (mut addon, mut form) = open(Some(context()));
        set_text(&mut form, addon.ids.title, "Top builders");
        addon.changed(&mut form, Some(addon.ids.title));
        form.dropdown_mut(addon.ids.count).unwrap().selected = 3;
        addon.changed(&mut form, Some(addon.ids.count));
        assert_eq!(addon.columns(&form).iter().map(|c| c.kind).collect::<Vec<_>>(), vec![USERNAME, VALUE, TEXT_CONNECTION]);
        form.dropdown_mut(addon.ids.types[2]).unwrap().selected = LAST_UPDATE;
        addon.changed(&mut form, Some(addon.ids.types[2]));
        assert_eq!(form.input(addon.ids.labels[2]).map(|t| t.text.as_str()), Some("Last update"));
        assert_eq!(form.dropdown(addon.ids.widths[2]).map(|d| d.selected), Some(WIDTH_MEDIUM));
        set_text(&mut form, addon.ids.names[1], "Gold");
        addon.changed(&mut form, Some(addon.ids.names[1]));
        assert_eq!(addon.validate(), None);
        let decoded = codec::decode(&addon.int_params(), &addon.variable_ids(), &addon.string_param()).unwrap();
        assert_eq!(decoded.title, "Top builders");
        assert_eq!(decoded.display_override("12"), Some("Gold"));
        assert_eq!(decoded.display_override("11"), None);
        assert_eq!(decoded.location.tile_x, 6);
    }

    #[test]
    fn without_a_context_the_box_cannot_be_saved() {
        let (addon, _) = open(None);
        assert_eq!(addon.validate(), Some("wiredfurni.error.variable_leaderboard.missing_context".into()));
        assert_eq!(addon.warning(), Some("warning.missing_context"));
        assert!(!addon.location_active);
    }

    fn variables() -> Vec<WiredVariable> {
        let v = |id: &str, name: &str, target: i32| WiredVariable {
            id: id.into(),
            name: name.into(),
            target,
            availability: 10,
            has_value: true,
            ..WiredVariable::default()
        };
        vec![v("31", "points", TARGET_USER), v("32", "round", TARGET_GLOBAL)]
    }

    fn open_with_variables() -> (Addon, Form) {
        let mut form = Form::default();
        let mut addon = Addon::build(&mut form);
        let all = variables();
        addon.edit_start(&def(Some(context())), Some(&all), &mut form);
        set_text(&mut form, addon.ids.title, "Top");
        addon.changed(&mut form, Some(addon.ids.title));
        (addon, form)
    }

    #[test]
    fn the_filter_compares_a_user_variable_with_a_global_one() {
        let (mut addon, mut form) = open_with_variables();
        assert!(!form.checks(addon.ids.filter).unwrap().is_disabled(0));
        assert!(form.checks(addon.ids.compare).unwrap().is_disabled(0));
        set_check(&mut form, addon.ids.filter, true);
        addon.changed(&mut form, Some(addon.ids.filter));
        assert_eq!(addon.validate(), Some("wiredfurni.error.variable_leaderboard.filter_required".into()));
        form.variable_mut(addon.ids.filter_variable).unwrap().typed("points");
        addon.changed(&mut form, Some(addon.ids.filter_variable));
        assert!(!form.checks(addon.ids.compare).unwrap().is_disabled(0));
        set_check(&mut form, addon.ids.compare, true);
        addon.changed(&mut form, Some(addon.ids.compare));
        form.value_mut(addon.ids.operand).unwrap().typed("round");
        addon.changed(&mut form, Some(addon.ids.operand));
        assert_eq!(addon.validate(), None);
        let decoded = codec::decode(&addon.int_params(), &addon.variable_ids(), &addon.string_param()).unwrap();
        assert_eq!(
            (decoded.filter.variable_id.as_str(), decoded.filter.operand, decoded.filter.operand_variable_id.as_str()),
            ("31", OPERAND_VARIABLE, "32")
        );
        form.value_mut(addon.ids.operand).unwrap().typed("0x10");
        addon.changed(&mut form, Some(addon.ids.operand));
        let decoded = codec::decode(&addon.int_params(), &addon.variable_ids(), &addon.string_param()).unwrap();
        assert_eq!((decoded.filter.operand, decoded.filter.literal.as_str()), (OPERAND_LITERAL, "16"));
    }

    #[test]
    fn the_operand_only_validates_while_its_section_is_open_and_enabled() {
        let (mut addon, mut form) = open_with_variables();
        set_check(&mut form, addon.ids.filter, true);
        form.variable_mut(addon.ids.filter_variable).unwrap().typed("points");
        addon.changed(&mut form, Some(addon.ids.filter_variable));
        set_check(&mut form, addon.ids.compare, true);
        addon.changed(&mut form, Some(addon.ids.compare));
        form.value_mut(addon.ids.operand).unwrap().typed("nothing");
        assert!(!form.enabled_controls().contains(&addon.ids.operand));
        if let Some(Control::Expand(open)) = form.control_mut(addon.ids.filter_expand) {
            *open = true;
        }
        assert!(form.enabled_controls().contains(&addon.ids.operand));
        set_check(&mut form, addon.ids.filter, false);
        addon.changed(&mut form, Some(addon.ids.filter));
        assert!(!form.enabled_controls().contains(&addon.ids.operand));
        assert!(addon.config.as_ref().is_some_and(|c| !c.filter.enabled));
    }

    #[test]
    fn the_suggest_button_restores_every_suggestion() {
        let (mut addon, mut form) = open(Some(context()));
        set_text(&mut form, addon.ids.names[0], "Points!");
        addon.changed(&mut form, Some(addon.ids.names[0]));
        addon.pressed(&mut form, addon.ids.suggest);
        assert_eq!(form.input(addon.ids.names[0]).map(|t| t.text.as_str()), Some("Total Points"));
        assert_eq!(addon.config.as_ref().unwrap().display_override_count(), 0);
    }
}
