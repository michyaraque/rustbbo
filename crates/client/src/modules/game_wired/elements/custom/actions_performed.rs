use super::super::super::form::{Block, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, section};
use super::{Def, Logic, Request, checked, dropdown_value, p, set_checked};

const SIGN: i32 = 10;
const DANCE: i32 = 11;
const ACTIONS: [i32; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, SIGN, DANCE, 67];

fn dropdown(form: &mut Form, options: Vec<DropdownOption>) -> ControlId {
    let mut d = Dropdown::new(DropdownWidth::Flexible);
    d.reinit(options, -1);
    form.add(Control::Dropdown(d))
}

fn select(form: &mut Form, id: ControlId, value: i32) {
    if let Some(d) = form.dropdown_mut(id) {
        let options = std::mem::take(&mut d.options);
        d.reinit(options, value);
    }
}

fn sign_code(extra: &str) -> i32 {
    extra.trim().parse().unwrap_or(-1)
}

fn dance_code(extra: &str) -> i32 {
    extra.split(' ').nth(1).unwrap_or("0").trim().parse().unwrap_or(-1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Performed {
    action: ControlId,
    sign_filter: ControlId,
    sign: ControlId,
    dance_filter: ControlId,
    dance: ControlId,
}

impl Performed {
    fn build(form: &mut Form) -> Self {
        let action = dropdown(form, ACTIONS.iter().map(|&c| DropdownOption::new(c, p(&format!("action.{c}")))).collect());
        let sign = dropdown(form, (0..=17).map(|i| DropdownOption::new(i, p(&format!("action.sign.{i}")))).collect());
        let sign_filter = form.add(Control::Checks(Checks::new(vec![(0, p("sign_filter"))]).with_under(0, Block::Control(sign))));
        let dance = dropdown(form, (1..=4).map(|i| DropdownOption::new(i, p(&format!("action.dance.{i}")))).collect());
        let dance_filter = form.add(Control::Checks(Checks::new(vec![(0, p("dance_filter"))]).with_under(0, Block::Control(dance))));
        form.set_visible(sign_filter, false);
        form.set_visible(dance_filter, false);
        form.blocks.extend([
            section(p("action_selection"), Block::Control(action)),
            section(p("sign_selection"), Block::Control(sign_filter)),
            section(p("dance_selection"), Block::Control(dance_filter)),
        ]);
        Self { action, sign_filter, sign, dance_filter, dance }
    }

    fn update_extra(&self, form: &mut Form, extra: &str) {
        let action = dropdown_value(form, self.action);
        form.set_visible(self.sign_filter, action == SIGN);
        form.set_visible(self.dance_filter, action == DANCE);
        let (filter, list, code) = match action {
            SIGN => (self.sign_filter, self.sign, sign_code(extra)),
            DANCE => (self.dance_filter, self.dance, dance_code(extra)),
            _ => return,
        };
        set_checked(form, filter, 0, !extra.is_empty());
        select(form, list, if extra.is_empty() { -1 } else { code });
    }

    fn edit_start(&self, def: &Def, form: &mut Form) {
        select(form, self.action, def.int(0));
        self.update_extra(form, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let action = dropdown_value(form, self.action);
        vec![if ACTIONS.contains(&action) { action } else { 0 }]
    }

    fn string_param(&self, form: &Form) -> String {
        match dropdown_value(form, self.action) {
            SIGN if checked(form, self.sign_filter, 0) => {
                let code = dropdown_value(form, self.sign);
                if code == -1 { String::new() } else { code.to_string() }
            }
            DANCE if checked(form, self.dance_filter, 0) => {
                let code = dropdown_value(form, self.dance);
                if code == -1 { String::new() } else { format!("dance {code}") }
            }
            _ => String::new(),
        }
    }

    fn changed(&self, form: &mut Form, control: ControlId) {
        if control == self.action {
            self.update_extra(form, "");
        }
    }
}

macro_rules! performed {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(Performed);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(Performed::build(form))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.0.edit_start(def, form);
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                self.0.int_params(form)
            }

            fn string_param(&self, form: &Form) -> String {
                self.0.string_param(form)
            }

            fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                self.0.changed(form, control);
                Request::None
            }
        }
    };
}

performed!(PerformAction);
performed!(IsPerformingAction);
performed!(UsersPerformingAction);
