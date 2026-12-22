use ui::window::Window;

use super::object_fields::{Field, ObjectFields, is_one_of};
use crate::engine::pick::Target;
use crate::host::{Ctx, Focus, State};
use crate::modules::game_furni::actions::model_of;

const PANEL: &str = "custom_variables";
const LIST: &str = "variable_list";
const NAME: &str = "name";
const VALUE: &str = "value";
const INPUTS: [&str; 8] = [
    "custom_variable_0",
    "custom_variable_1",
    "custom_variable_2",
    "custom_variable_3",
    "custom_variable_4",
    "custom_variable_5",
    "custom_variable_6",
    "custom_variable_7",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomVariables(ObjectFields);

pub fn is_field(focus: &Focus) -> bool {
    is_one_of(focus, &INPUTS)
}

fn fields(names: &[Box<str>], value_of: impl Fn(&str) -> Option<String>) -> Vec<Field> {
    let named = INPUTS.into_iter().zip(names);
    named.map(|(input, name)| Field { input, key: name.to_string(), value: value_of(name).unwrap_or_default() }).collect()
}

impl CustomVariables {
    pub fn of(state: &State, target: Target) -> Option<Self> {
        let Target::Furni(id) = target else { return None };
        let names = &model_of(state, id)?.custom_variables;
        if id <= 0 || names.is_empty() {
            return None;
        }
        let data = &state.furni.floor.get(&id)?.object.data.values;
        Some(Self(ObjectFields::new(id, fields(names, |name| data.get(name).map(str::to_string)))))
    }

    pub fn add_to(&self, window: &mut Window) {
        let Some(list) = window.node_mut(LIST) else { return };
        let Some(template) = list.children.pop() else { return };
        list.children.clear();
        for field in self.0.iter() {
            let mut row = template.clone();
            if let Some(name) = row.find_mut(NAME) {
                name.caption.clone_from(&field.key);
            }
            if let Some(input) = row.find_mut(VALUE) {
                input.name = field.input.into();
                input.caption.clone_from(&field.value);
            }
            list.children.push(row);
        }
        window.show(PANEL, true);
    }

    pub fn click(&self, ctx: &mut Ctx, path: &[String]) -> bool {
        self.0.click(ctx, path)
    }

    pub fn follow(&mut self, focus: Option<&Focus>, window: &mut Window) {
        self.0.follow(focus, window);
    }

    pub fn save(&self, ctx: &mut Ctx) {
        ctx.post(&self.0.message());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variable_of_the_furni_is_shown_and_sent_with_its_current_value() {
        let names = ["tilesLeft".into(), "tilesRight".into()];
        let shown = ObjectFields::new(4, fields(&names, |name| (name == "tilesLeft").then(|| "2".to_string())));
        let sent = shown.message();
        assert_eq!(sent.furni_id, 4);
        assert_eq!(sent.values, [("tilesLeft".to_string(), "2".to_string()), ("tilesRight".to_string(), String::new())]);
        assert_eq!(shown.iter().map(|field| field.input).collect::<Vec<_>>(), INPUTS[..2]);
    }
}
