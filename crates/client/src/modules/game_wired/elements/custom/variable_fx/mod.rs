mod audience;
mod ranges;
mod state;
#[cfg(test)]
mod tests;
mod visibility;
mod visualization;

use proto::messages::WiredVariable;

use self::audience::{AudiencePopup, PopupEvent};
use self::ranges::{AdvancedRange, ValueRange, whole_number};
use self::state::{EditorState, uses_range};
use self::visibility::VisibilitySettings;
use self::visualization::Visualization;
use super::super::super::form::{Block, Control, ControlId, Form, List, Text, collapsible};
use super::super::super::sources::{self, SourceTypes};
use super::super::super::variable_fx::ids::Category;
use super::{Def, Logic, Request, expanded_usage_info, number, number_value, p, set_number};
use crate::modules::game_wired::varpick::History;

const EMPTY_RANGE: &str = "wiredfurni.error.variable_fx.value_range";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableFx {
    state: EditorState,
    variables: Vec<WiredVariable>,
    sources: ControlId,
    visualization: Visualization,
    ranges: Option<(ValueRange, AdvancedRange)>,
    visibility: VisibilitySettings,
    popup: AudiencePopup,
    stack_order: ControlId,
}

impl VariableFx {
    fn build(form: &mut Form, category: Category) -> Self {
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        if category == Category::LevellingProgress {
            let info = expanded_usage_info(form, "wiredfurni.params.variablefx.levelling_progress.info");
            form.blocks.push(info);
        }
        let visualization = Visualization::build(form, category);
        let value_range = uses_range(category).then(|| ValueRange::build(form));
        let visibility = VisibilitySettings::build(form);
        let ranges = value_range.map(|range| (range, AdvancedRange::build(form)));
        let popup = AudiencePopup::build(form);
        let stack_order = number(form, whole_number(0));
        let info = Text::multiline(p("variablefx.stack_order.info")).colored(form.metrics().soft_text_color);
        let open = form.add(Control::Expand(false));
        let content = Block::List(List::vertical(vec![Block::Text(info), Block::Control(stack_order)]));
        form.blocks.push(collapsible(p("variablefx.stack_order"), content, open));
        Self { state: EditorState::new(category), variables: Vec::new(), sources, visualization, ranges, visibility, popup, stack_order }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.state = EditorState::read(self.state.category, def);
        self.variables = def.variables().to_vec();
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(vec![sources::FURNI, sources::USERS], self.state.source);
        }
        self.visualization.init(form, &self.state);
        self.visibility.show(form, &self.state, &self.variables);
        if let Some((range, advanced)) = &self.ranges {
            range.show(form, &self.state);
            advanced.show(form, &self.state, &self.variables);
        }
        set_number(form, self.stack_order, self.state.stack_order);
    }

    fn current(&self, form: &Form) -> EditorState {
        let mut state = self.state.clone();
        self.visualization.apply(form, &mut state);
        self.visibility.apply(form, &mut state);
        if let Some((range, advanced)) = &self.ranges {
            range.apply(form, &mut state);
            advanced.apply(form, &mut state);
        }
        state.stack_order = number_value(form, self.stack_order);
        state.sanitize();
        state
    }

    fn source_changed(&mut self, form: &mut Form) {
        self.state.source = form.source_types(self.sources).map_or(self.state.source, |t| t.selected);
        self.state.sanitize();
        self.visibility.show(form, &self.state, &self.variables);
        if let Some((_, advanced)) = &self.ranges {
            advanced.show(form, &self.state, &self.variables);
        }
    }

    fn visibility_changed(&mut self, form: &mut Form, control: ControlId) {
        if self.visibility.picks_variable(form, control) {
            self.popup.open(form, &self.variables, &self.state.audience);
        } else {
            self.visibility.apply(form, &mut self.state);
            self.state.sanitize();
        }
        self.visibility.show(form, &self.state, &self.variables);
    }

    fn popup_changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        let PopupEvent::Saved(audience) = self.popup.changed(form, control) else { return Request::None };
        self.state.audience = audience;
        self.state.sanitize();
        self.visibility.show(form, &self.state, &self.variables);
        Request::RememberVariable(self.popup.picker())
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if form.number(control).is_some_and(|n| n.invalid.is_some()) {
            return Request::None;
        }
        if control == self.sources {
            self.source_changed(form);
        } else if self.visualization.owns(control) {
            self.visualization.apply(form, &mut self.state);
            self.state.sanitize();
            self.visualization.show(form, &self.state);
            self.visualization.refresh_preview(form, &self.state);
        } else if self.visibility.owns(control) {
            self.visibility_changed(form, control);
        } else if let Some((range, advanced)) = &self.ranges {
            if range.owns(control) {
                range.apply(form, &mut self.state);
                self.state.sanitize();
                self.visualization.refresh_preview(form, &self.state);
            } else if advanced.owns(control) {
                advanced.retarget(form, control);
                advanced.apply(form, &mut self.state);
                self.state.sanitize();
            }
        }
        self.popup_changed(form, control)
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if self.visualization.is_preview(control) {
            self.visualization.apply(form, &mut self.state);
            self.state.sanitize();
            self.visualization.randomize_preview(form, &self.state);
            return Request::None;
        }
        self.popup_changed(form, control)
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let state = self.current(form);
        vec![state.override_min.variable, state.override_max.variable, state.audience.variable]
    }

    fn validate(&self, form: &Form) -> Option<String> {
        self.current(form).range_is_empty().then(|| EMPTY_RANGE.into())
    }

    fn finalize(&self, form: &mut Form, history: &mut History) {
        if let Some((_, advanced)) = &self.ranges {
            advanced.finalize(form, history);
        }
    }
}

macro_rules! fx_addon {
    ($name:ident, $category:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(VariableFx);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(VariableFx::build(form, $category))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.0.edit_start(def, form);
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                self.0.current(form).int_params()
            }

            fn string_param(&self, form: &Form) -> String {
                self.0.current(form).string_param()
            }

            fn variable_ids(&self, form: &Form) -> Vec<String> {
                self.0.variable_ids(form)
            }

            fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                self.0.changed(form, control)
            }

            fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
                self.0.pressed(form, control)
            }

            fn header_sources(&self) -> Option<ControlId> {
                Some(self.0.sources)
            }

            fn validate(&self, form: &Form) -> Option<String> {
                self.0.validate(form)
            }

            fn finalize(&mut self, form: &mut Form, history: &mut History) {
                self.0.finalize(form, history);
            }
        }
    };
}

fx_addon!(HealthPoints, Category::HealthPoints);
fx_addon!(ProgressBar, Category::ProgressBar);
fx_addon!(LevellingProgress, Category::LevellingProgress);
fx_addon!(StatusBar, Category::StatusBar);
fx_addon!(BossBar, Category::BossBar);
fx_addon!(NumberDisplay, Category::NumberDisplay);
