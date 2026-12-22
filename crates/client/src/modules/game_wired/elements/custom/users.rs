use super::super::super::input_sources::SourceBase;
use super::super::super::sources;
use super::super::super::controls::NumberInput;
use super::super::super::form::{Block, Caption, Control, ControlId, DropdownOption, Form, collapsible, section};
use super::{Def, Logic, dropdown, dropdown_value, furni_or_users, input, named_number, number, number_value, p, set_number, set_text, text, usage_info};

const PET_NAME_LENGTH: usize = 32;
const PET_NAME_TOOLTIP: &str = "wiredfurni.tooltip.pet.name";
const FROM_FX_FURNITURE: i32 = -1;
const NO_EFFECT: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamePet {
    name: ControlId,
}

impl Logic for RenamePet {
    fn build(form: &mut Form) -> Self {
        let name = input(form, PET_NAME_LENGTH, Some(PET_NAME_TOOLTIP));
        form.blocks.push(section(p("pet.name"), Block::Control(name)));
        Self { name }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_text(form, self.name, def.string());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        text(form, self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserWalkToFurni;

impl Logic for UserWalkToFurni {
    fn build(form: &mut Form) -> Self {
        form.blocks.push(usage_info(form, "wiredfurni.params.user_walk_to_furni.usage_info"));
        Self
    }

    fn edit_start(&mut self, _def: &Def, _form: &mut Form) {}

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveTowards {
    tiles: ControlId,
    user_source: bool,
}

impl Logic for MoveTowards {
    fn build(form: &mut Form) -> Self {
        form.blocks.push(usage_info(form, "wiredfurni.params.move_towards.usage_info"));
        let (tiles, row) = named_number(form, NumberInput::new(1, 1, 100, 45, 0, false), "wiredfurni.params.move_towards.tiles");
        let open = form.add(Control::Expand(false));
        form.blocks.push(collapsible(p("move_towards.distance"), row, open));
        Self { tiles, user_source: true }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.user_source = def.flag(0);
        set_number(form, self.tiles, def.int(1));
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.user_source)
    }

    fn set_merged_type(&mut self, _form: &mut Form, _id: usize, target: i32) {
        self.user_source = target == sources::USERS;
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(self.user_source), number_value(form, self.tiles)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetSandboxUserEffect {
    effect: ControlId,
}

impl Logic for SetSandboxUserEffect {
    fn build(form: &mut Form) -> Self {
        let effect = number(form, NumberInput::new(0, 0, i32::MAX, 45, 0, false));
        form.blocks.extend([
            usage_info(form, "wiredfurni.params.user_effect.sandbox_usage_info"),
            section(p("give_effect.id"), Block::Control(effect)),
        ]);
        Self { effect }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.effect, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.effect)]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectSelection {
    effect: ControlId,
}

impl EffectSelection {
    fn build(form: &mut Form, usage: Option<&str>) -> Self {
        let effect = dropdown(form, Vec::new());
        if let Some(key) = usage {
            form.blocks.push(usage_info(form, key));
        }
        form.blocks.push(section(p("user_effect.selection"), Block::Control(effect)));
        Self { effect }
    }

    fn edit_start(&self, def: &Def, form: &mut Form) {
        let mut options = Vec::new();
        for &id in &def.def.context.effect_ids {
            let caption = if id == NO_EFFECT { p("user_effect.none") } else { Caption::key(format!("fx_{id}")) };
            options.push(DropdownOption::new(id, caption));
            if id == NO_EFFECT {
                options.push(DropdownOption::new(FROM_FX_FURNITURE, p("user_effect.from_fx_furniture")));
            }
        }
        let selected = if def.flag(1) { FROM_FX_FURNITURE } else { def.int(0) };
        if let Some(d) = form.dropdown_mut(self.effect) {
            d.reinit(options, selected);
        }
    }

    fn uses_fx_furniture(&self, form: &Form) -> bool {
        dropdown_value(form, self.effect) == FROM_FX_FURNITURE
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let from_furni = self.uses_fx_furniture(form);
        vec![if from_furni { 0 } else { dropdown_value(form, self.effect) }, i32::from(from_furni)]
    }
}

macro_rules! effect_selection {
    ($name:ident, $usage:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(EffectSelection);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(EffectSelection::build(form, $usage))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.0.edit_start(def, form);
            }

                    fn source_disabled(&self, form: &Form, base: SourceBase, id: usize) -> bool {
                base == SourceBase::Furni && id == 0 && !self.0.uses_fx_furniture(form)
            }

    fn int_params(&self, form: &Form) -> Vec<i32> {
                self.0.int_params(form)
            }
        }
    };
}

effect_selection!(SetUserEffect, Some("wiredfurni.params.user_effect.usage_info"));
effect_selection!(UserEffectMatches, None);
