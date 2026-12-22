use super::super::super::controls::{NumberInput, TextInput};
use super::super::super::form::{Block, Caption, Control, ControlId, Form, List, Radio, RadioItem, Text, collapsible};
use super::super::super::level_up::{LevelSystem, LinearLevels};
use super::placeholders::{set_subvariable_mask, subvariable_creator, subvariable_mask};
use super::{Def, Logic, Request, named_number, number_value, p, radio_value, set_number, set_radio};

const MANUAL: i32 = 0;
const LINEAR: i32 = 1;
const EXPONENTIAL: i32 = 2;
const PREVIEW_LEVELS: [i32; 6] = [1, 2, 3, 5, 10, 20];
const PREVIEW_SPACING: i32 = 1;
const MAX_XP: f64 = 9_223_372_036_854_775_807.0;
const UNREACHABLE: &str = "Unreachable level";
const OUT_OF_BOUNDS: &str = "Out of bounds";
const LIMIT: i32 = 100_000;
const DEFAULT_XP: i32 = 100;
const DEFAULT_FACTOR: i32 = 20;
const DEFAULT_MAX_LEVEL: i32 = 50;
const XP_WIDTH: i32 = 35;
const LEVEL_WIDTH: i32 = 20;
const AREA_HEIGHT: i32 = 60;
const AREA_LENGTH: usize = 1000;
const AREA_RESTRICT: &str = "0123456789=\r";
const PREFIX: &str = "wiredfurni.params.levelup.";
const SUBVARIABLES: [(i32, &str); 8] = [
    (0, "current_level"),
    (1, "current_xp"),
    (2, "progress"),
    (3, "progress_percentage"),
    (4, "xp_required"),
    (5, "xp_remaining"),
    (6, "is_maxed"),
    (7, "max_level"),
];

fn levelup(name: &str) -> Caption {
    Caption::key(format!("{PREFIX}{name}"))
}

fn field(form: &mut Form, name: &str, (initial, min, width): (i32, i32, i32)) -> (ControlId, Block) {
    named_number(form, NumberInput::new(initial, min, LIMIT, width, 0, false), &format!("{PREFIX}{name}"))
}

fn mode(id: i32, under: Block) -> RadioItem {
    RadioItem { under: Some(under), ..RadioItem::text(id, levelup(&format!("mode.{id}"))) }
}

fn entry(yellow: u32, level: i32, xp: &str) -> Caption {
    let highlighted = |text: &str| format!("<font color=\"#{yellow:06x}\">{text}</font>");
    Caption::Params {
        key: format!("{PREFIX}preview.entry"),
        params: vec![("lvl", highlighted(&level.to_string())), ("xp", highlighted(xp))],
    }
}

fn preview_xp(system: Option<&LevelSystem>, level: i32) -> String {
    match system.filter(|s| level <= s.max_level()).map(|s| s.xp_for_level(level)) {
        None => UNREACHABLE.into(),
        Some(xp) if xp > MAX_XP => OUT_OF_BOUNDS.into(),
        Some(xp) => (xp + 0.5).floor().to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableLevelUp {
    mode: ControlId,
    manual: ControlId,
    step: ControlId,
    linear_max: ControlId,
    first_xp: ControlId,
    factor: ControlId,
    exponential_max: ControlId,
    preview: [ControlId; PREVIEW_LEVELS.len()],
    subvariables: ControlId,
}

impl VariableLevelUp {
    fn manual_text(&self, form: &Form) -> String {
        form.input(self.manual).map(TextInput::area_text).unwrap_or_default()
    }

    fn system(&self, form: &Form) -> Option<LevelSystem> {
        match radio_value(form, self.mode) {
            LINEAR => Some(LevelSystem::Linear(LinearLevels {
                step: number_value(form, self.step),
                max_level: number_value(form, self.linear_max),
            })),
            EXPONENTIAL => Some(LevelSystem::Exponential {
                first_level_xp: number_value(form, self.first_xp),
                increase_percent: number_value(form, self.factor),
                max_level: number_value(form, self.exponential_max),
            }),
            _ => LevelSystem::parse(&self.manual_text(form)),
        }
    }

    fn refresh_preview(&self, form: &mut Form) {
        let system = self.system(form);
        let yellow = form.metrics().yellow_text_color;
        for (&id, level) in self.preview.iter().zip(PREVIEW_LEVELS) {
            form.set_label(id, entry(yellow, level, &preview_xp(system.as_ref(), level)));
        }
    }

    fn reset(&self, form: &mut Form) {
        if let Some(area) = form.input_mut(self.manual) {
            area.set("");
        }
        for (id, value) in [
            (self.linear_max, DEFAULT_MAX_LEVEL),
            (self.exponential_max, DEFAULT_MAX_LEVEL),
            (self.step, DEFAULT_XP),
            (self.first_xp, DEFAULT_XP),
            (self.factor, DEFAULT_FACTOR),
        ] {
            set_number(form, id, value);
        }
    }
}

impl Logic for VariableLevelUp {
    fn build(form: &mut Form) -> Self {
        let (step, step_row) = field(form, "step_size", (DEFAULT_XP, 1, XP_WIDTH));
        let (linear_max, linear_row) = field(form, "max_level", (DEFAULT_MAX_LEVEL, 2, LEVEL_WIDTH));
        let (first_xp, first_row) = field(form, "first_level_xp", (DEFAULT_XP, 1, XP_WIDTH));
        let (factor, factor_row) = field(form, "increase_factor", (DEFAULT_FACTOR, 1, XP_WIDTH));
        let (exponential_max, exponential_row) = field(form, "max_level", (DEFAULT_MAX_LEVEL, 2, LEVEL_WIDTH));
        let mut area = TextInput::new(AREA_LENGTH);
        area.area = Some(AREA_HEIGHT);
        area.placeholder = Some(format!("{PREFIX}interpolation_placeholder"));
        area.restrict = Some(AREA_RESTRICT);
        let manual = form.add(Control::Input(area));
        let modes = vec![
            mode(LINEAR, Block::List(List::vertical(vec![step_row, linear_row]))),
            mode(EXPONENTIAL, Block::List(List::vertical(vec![first_row, factor_row, exponential_row]))),
            mode(MANUAL, Block::Control(manual)),
        ];
        let mode = form.add(Control::Radio(Radio::grid(modes, 1)));
        let yellow = form.metrics().yellow_text_color;
        let preview = PREVIEW_LEVELS.map(|level| form.add(Control::Label(Text { html: true, ..Text::stretch(entry(yellow, level, "0")) })));
        let levels = List::vertical(preview.iter().map(|&id| Block::Control(id)).collect()).spaced(PREVIEW_SPACING);
        let subvariables = subvariable_creator(form, &format!("{PREFIX}subvariable."), &SUBVARIABLES);
        let expands = [true, false, true].map(|open| form.add(Control::Expand(open)));
        form.blocks.extend([
            collapsible(levelup("mode"), Block::Control(mode), expands[0]),
            collapsible(levelup("preview"), Block::List(levels), expands[1]),
            collapsible(p("create_subvariables"), Block::Control(subvariables), expands[2]),
        ]);
        Self { mode, manual, step, linear_max, first_xp, factor, exponential_max, preview, subvariables }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let mode = def.int(1);
        set_subvariable_mask(form, self.subvariables, def.int(0));
        set_radio(form, self.mode, mode);
        self.reset(form);
        match mode {
            MANUAL => {
                if let Some(area) = form.input_mut(self.manual) {
                    area.set_area(def.string());
                }
            }
            LINEAR => {
                set_number(form, self.step, def.int(2));
                set_number(form, self.linear_max, def.int(3));
            }
            EXPONENTIAL => {
                set_number(form, self.first_xp, def.int(2));
                set_number(form, self.factor, def.int(3));
                set_number(form, self.exponential_max, def.int(4));
            }
            _ => {}
        }
        self.refresh_preview(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mode = radio_value(form, self.mode);
        let mut params = vec![subvariable_mask(form, self.subvariables), mode];
        match mode {
            LINEAR => params.extend([self.step, self.linear_max].map(|id| number_value(form, id))),
            EXPONENTIAL => params.extend([self.first_xp, self.factor, self.exponential_max].map(|id| number_value(form, id))),
            _ => {}
        }
        params
    }

    fn string_param(&self, form: &Form) -> String {
        if radio_value(form, self.mode) == MANUAL { self.manual_text(form) } else { String::new() }
    }

    fn changed(&mut self, form: &mut Form, _control: ControlId) -> Request {
        self.refresh_preview(form);
        Request::None
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{Specifics, WiredKind};

    use super::super::super::tests::def;
    use super::super::super::{EditContext, Element, find};
    use super::*;

    fn open(ints: &[i32], text: &str) -> (Element, Form) {
        let mut form = Form::default();
        let mut element = find(WiredKind::Addon, 1001).unwrap().build(&mut form);
        element.edit_start(&def(1001, ints.to_vec(), text, Specifics::Addon), EditContext::default(), &mut form);
        (element, form)
    }

    fn shown(form: &Form) -> Vec<Caption> {
        form.controls.iter().filter_map(|c| if let Control::Label(t) = c { Some(t.caption.clone()) } else { None }).collect()
    }

    fn entries(xps: [&str; 6]) -> Vec<Caption> {
        let yellow = Form::default().metrics().yellow_text_color;
        PREVIEW_LEVELS.iter().zip(xps).map(|(&level, xp)| entry(yellow, level, xp)).collect()
    }

    #[test]
    fn every_mode_reads_back_its_own_settings() {
        let cases: [(&[i32], &str); 3] = [(&[0b1010_0101, 1, 250, 12], ""), (&[3, 2, 80, 35, 40], ""), (&[0, 0], "5=100\n10=500")];
        for (ints, text) in cases {
            let (element, form) = open(ints, text);
            assert_eq!((element.int_params(&form), element.string_param(&form)), (ints.to_vec(), text.to_string()));
        }
    }

    #[test]
    fn the_preview_lists_the_xp_of_reachable_levels() {
        let (_, form) = open(&[0, 1, 100, 10], "");
        assert_eq!(shown(&form), entries(["0", "100", "200", "400", "900", UNREACHABLE]));
        let (_, form) = open(&[0, 0], "5=100\n4=50");
        assert_eq!(shown(&form), entries([UNREACHABLE; 6]));
        let (_, form) = open(&[0, 0], "20=99999999999999999999");
        assert_eq!(shown(&form)[5], entries(["", "", "", "", "", OUT_OF_BOUNDS])[5]);
    }

    #[test]
    fn typing_updates_the_preview() {
        let (mut element, mut form) = open(&[0, 1, 100, 10], "");
        let step = ControlId(form.controls.iter().position(|c| matches!(c, Control::Number(_))).unwrap());
        form.number_mut(step).unwrap().edit("30");
        element.changed(&mut form, Some(step));
        assert_eq!(shown(&form), entries(["0", "30", "60", "120", "270", UNREACHABLE]));
    }
}
