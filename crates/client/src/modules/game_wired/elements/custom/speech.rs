use super::super::super::form::{Block, Control, ControlId, Form, Text, keyed, section};
use super::super::super::palette::Palette;
use super::super::super::style::RED_TEXT_COLOR;
use super::{Def, Logic, p, usage_info};

const COLORS: [u32; 9] = [6600182, 6737322, 15975495, 11771355, 15699855, 15966817, 14518460, 5229523, 15067631];

fn color_of(id: i32) -> u32 {
    usize::try_from(id).ok().and_then(|i| COLORS.get(i)).copied().unwrap_or(COLORS[0])
}

fn id_of(color: u32) -> i32 {
    COLORS.iter().position(|c| *c == color).map_or(-1, |i| i as i32)
}

pub fn warning(form: &mut Form, key: &str) -> (ControlId, Block) {
    let anchor = form.add(Control::Anchor);
    let text = Text::multiline(super::super::super::form::Caption::key(key)).colored(RED_TEXT_COLOR);
    (anchor, keyed(section(p("general_box_warning"), Block::Text(text)), anchor))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetSpeechVisibility {
    warning: ControlId,
    colors: ControlId,
}

impl Logic for SetSpeechVisibility {
    fn build(form: &mut Form) -> Self {
        let (warning, warning_block) = warning(form, "wiredfurni.params.speech_visibility.warning");
        let colors = form.add(Control::Palette(Palette::new(COLORS.to_vec())));
        form.blocks.extend([
            warning_block,
            usage_info("wiredfurni.params.speech_visibility.usage_info"),
            section(p("speech_visibility.indicator_color"), Block::Control(colors)),
        ]);
        Self { warning, colors }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        form.set_visible(self.warning, def.def.context.speech_visibility != Some(true));
        if let Some(palette) = form.palette_mut(self.colors) {
            palette.set_color(color_of(def.int(0)));
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![form.palette(self.colors).map_or(0, |p| id_of(p.color))]
    }
}
