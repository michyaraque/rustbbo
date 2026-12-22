use super::super::{Def, Logic, checked, checks, set_checked};
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, collapsible, section};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredUIOption {
    option: ControlId,
}

impl WiredUIOption {
    fn build(form: &mut Form, caption: &str, title: &str, collapsed: bool) -> Self {
        let option = checks(form, vec![(0, Caption::key(caption))]);
        let block = if collapsed {
            let open = form.add(Control::Expand(false));
            collapsible(Caption::key(title), Block::Control(option), open)
        } else {
            section(Caption::key(title), Block::Control(option))
        };
        form.blocks.push(block);
        Self { option }
    }
}

macro_rules! wired_ui_option {
    ($name:ident, $caption:expr, $title:expr, $collapsed:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(WiredUIOption);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(WiredUIOption::build(form, $caption, $title, $collapsed))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                set_checked(form, self.0.option, 0, def.int(0) != 0);
            }

            fn int_params(&self, form: &Form) -> Vec<i32> {
                vec![i32::from(checked(form, self.0.option, 0))]
            }
        }
    };
}

wired_ui_option!(OpenWiredUI, "wiredfurni.params.open_ui.option", "wired.ui.replacement", false);
wired_ui_option!(CloseWiredUI, "wiredfurni.params.close_ui.option", "wired.ui.window_id", true);
