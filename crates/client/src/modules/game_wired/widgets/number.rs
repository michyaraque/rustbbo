use crate::content::localization::Params;
use ui::layout::Node;

use super::super::controls::{Invalid, NumberInput};
use super::super::form::{Caption, ControlId};
use super::super::hit::Hit;
use super::super::layout::{Env, Layouter, at};

const NUMBER_WIDTH: i32 = 40;

impl<'a, E: Env> Layouter<'a, E> {
    pub(in crate::modules::game_wired) fn number_width(&self, width: i32) -> i32 {
        let anchor = self.style.text_input();
        width + anchor.rect.w - anchor.find("field").map_or(0, |f| f.rect.w)
    }

    pub(in crate::modules::game_wired) fn number(&mut self, id: ControlId, n: &NumberInput) -> Node {
        self.number_field(id, n, NUMBER_WIDTH.max(n.width))
    }

    pub(super) fn number_field(&mut self, id: ControlId, n: &NumberInput, width: i32) -> Node {
        let mut anchor = self.style.text_input();
        let margin = anchor.rect.w - anchor.find("field").map_or(0, |f| f.rect.w);
        let h = anchor.rect.h;
        anchor.resize(width + margin, h);
        let focused = self.focus == Some(id);
        let tooltip = n.tooltip.as_ref().map(|k| self.localize(&Caption::key(k.clone())));
        if let Some(field) = anchor.find_mut("field") {
            field.name = Hit::Number(id).name().into();
            field.caption = n.text.clone();
            if let Some(tip) = &tooltip {
                field.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tip.as_str().into());
            }
            if focused {
                field.vars.insert("caret".into(), "true".into());
            }
        }
        if let Some(invalid) = &n.invalid {
            let message = self.invalid_message(invalid);
            self.show_error(&mut anchor, message);
        }
        at(anchor, 0, 0)
    }

    pub(super) fn show_error(&mut self, anchor: &mut Node, message: String) {
        anchor.color = Some(self.style.m.invalid_input_background_color);
        if let Some(text) = anchor.find_mut("error_text") {
            text.caption = message;
        }
        if let Some(warning) = anchor.find_mut("warning_display") {
            warning.visible = true;
            let (x, y) = (warning.rect.x, warning.rect.y);
            self.env.fit(warning);
            warning.rect.x = x;
            warning.rect.y = y;
        }
    }

    fn invalid_message(&self, invalid: &Invalid) -> String {
        let get = |key: &str, fallback: &str| self.env.text(key).unwrap_or_else(|| fallback.to_string());
        match invalid {
            Invalid::Number => get("wiredfurni.params.number_input.invalid", "Number is invalid"),
            Invalid::Range { min: Some(min), max: Some(max) } => {
                get("wiredfurni.params.number_input.between", "Number needs to be between %min% and %max%")
                    .fill_param("min", min)
                    .fill_param("max", max)
            }
            Invalid::Range { min: Some(min), max: None } => {
                get("wiredfurni.params.number_input.min", "Number needs to be %min% or higher").fill_param("min", min)
            }
            Invalid::Range { min: None, max: Some(max) } => {
                get("wiredfurni.params.number_input.max", "Number needs to be %max% or lower").fill_param("max", max)
            }
            Invalid::Range { min: None, max: None } => get("wiredfurni.params.number_input.invalid", "Number is invalid"),
        }
    }
}
