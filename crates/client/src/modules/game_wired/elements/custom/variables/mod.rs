mod changes;
mod presence;
mod selectors;
mod targeted_picker;
mod values;

use proto::messages::WiredVariable;
use ui::layout::Node;

use super::{Def, p, radio};
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, section};
use crate::modules::game_wired::sources;
use crate::modules::game_wired::value::{Init, OPTION_LITERAL, ValueOrVariable};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

pub use self::changes::{VariableAge, VariableUpdate};
pub use self::presence::{GiveVariable, HasVariable, RemoveVariable};
pub use self::selectors::{FurniVariableFilter, FurniWithVariable, UserVariableFilter, UsersWithVariable};
pub use self::values::{ChangeVariable, VariableValue};
pub(super) use self::values::{NO_OPERAND, operations};

const VARIABLE_SELECTION: &str = "wiredfurni.params.variables.variable_selection";
pub(super) const GLOBAL_AND_CONTEXT: [i32; 2] = [sources::GLOBAL, sources::CONTEXT];
const COMPARISONS: [(i32, &str); 6] = [(2, ">"), (5, "\u{2265}"), (1, "="), (3, "\u{2264}"), (0, "<"), (4, "\u{2260}")];

pub(super) fn long(params: &mut Vec<i32>, value: i32) {
    params.push(if value < 0 { -1 } else { 0 });
    params.push(value);
}

pub(super) fn picker(form: &mut Form) -> ControlId {
    form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())))
}

pub(super) fn comparison(form: &mut Form) -> ControlId {
    let options: Vec<(i32, Caption)> = COMPARISONS.iter().map(|&(id, c)| (id, Caption::Raw(c.into()))).collect();
    radio(form, &options, COMPARISONS.len())
}

pub(super) fn value_section(
    form: &mut Form,
    title: Option<&str>,
    range: (i32, i32),
    same_holder: bool,
    source: (usize, usize),
) -> (ControlId, Block) {
    let value = ValueOrVariable::new(range.0, range.1, PickFilter::Any).with_targets(Vec::new(), same_holder).with_source(source);
    let id = form.add(Control::Value(Box::new(value)));
    let block = match title {
        Some(t) => section(p(t), Block::Control(id)),
        None => Block::Control(id),
    };
    (id, block)
}

fn selected(form: &mut Form, id: ControlId) -> Option<WiredVariable> {
    form.variable_mut(id).and_then(VariablePicker::selected)
}

pub(super) fn picked_id(form: &Form, id: ControlId) -> String {
    form.variable(id).map_or_else(|| NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)
}

pub(super) fn value_id(form: &Form, id: ControlId) -> String {
    form.value(id).map_or_else(|| NO_VARIABLE_ID.to_string(), ValueOrVariable::selected_id)
}

pub(super) fn value_of(form: &Form, id: ControlId) -> (i32, i32, i32, bool) {
    form.value(id).map_or((OPTION_LITERAL, 0, 0, false), |v| (v.option(), v.number_value(), v.target(), v.reference_on_target()))
}

pub(super) fn finalize_picker(form: &mut Form, id: ControlId, history: &mut History) {
    if let Some(p) = form.variable_mut(id) {
        p.finalize(history);
    }
}

pub(super) fn finalize_value(form: &mut Form, id: ControlId, history: &mut History) {
    if let Some(v) = form.value_mut(id) {
        v.finalize_selection(history);
    }
}

pub(super) fn init_value(def: &Def, form: &mut Form, id: ControlId, custom: &[i32], init: Init) {
    let configured = sources::merged_options(custom, def.context.context_visible, sources::FURNI);
    if let Some(v) = form.value_mut(id) {
        v.set_configured(configured);
        v.init_with(def.variables(), init);
    }
}
