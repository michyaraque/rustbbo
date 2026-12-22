use super::super::super::input_sources::SourceBase;
use super::super::super::form::{Block, Control, ControlId, DetachedId, Form, List, Radio, RadioItem, Section, Text, section};
use super::super::super::trax::{PackGrid, SamplePad, first_pack};
use super::super::super::value::{Init, OPTION_LITERAL};
use super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::{Def, Logic, Request, p, radio, radio_value, set_radio};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::History;

const CONFIGURED_PACK: i32 = 0;
const CUSTOM_PACK: i32 = 1;
const EVERYONE: i32 = 0;
const CUSTOM_AUDIENCE: i32 = 1;
const PICKER_WIDTH: i32 = 360;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayTraxSound {
    pack: i32,
    icon: ControlId,
    pick_pack: ControlId,
    sample: ControlId,
    pad: ControlId,
    use_sample: ControlId,
    grid: ControlId,
    picker: DetachedId,
    pack_source: ControlId,
    audience: ControlId,
}

impl PlayTraxSound {
    fn set_pack(&mut self, form: &mut Form, pack: i32) {
        self.pack = pack;
        if let Some(Control::PackIcon(icon)) = form.control_mut(self.icon) {
            *icon = pack;
        }
        if let Some(Control::Samples(pad)) = form.control_mut(self.pad) {
            *pad = SamplePad::new(pack);
        }
        form.set_section_disabled(self.use_sample, true);
        form.show_detached(self.picker, false);
    }

    fn pad(&self, form: &Form) -> SamplePad {
        match form.control(self.pad) {
            Some(Control::Samples(pad)) => *pad,
            _ => SamplePad::new(self.pack),
        }
    }
}

impl Logic for PlayTraxSound {
    fn build(form: &mut Form) -> Self {
        let pack = first_pack();
        let icon = form.add(Control::PackIcon(pack));
        let pick_pack = form.add(Control::Button(p("trax_sound.pick_pack")));
        let (sample, sample_block) = value_section(form, None, (1, sound::trax::packs::SAMPLES_PER_PACK), false, (1, 1));
        let pad = form.add(Control::Samples(SamplePad::new(pack)));
        let use_sample = form.add(Control::Button(p("trax_sound.use_sample")));
        let grid = form.add(Control::Packs(PackGrid::default()));
        let picker = form.detach(p("trax_sound.picker_title"), PICKER_WIDTH, vec![Block::Control(grid)]);
        let content = List::vertical(vec![
            Block::List(List::row(vec![Block::Control(icon), Block::Control(pick_pack)])),
            Block::Text(Text { bold: true, ..Text::multiline(p("trax_sound.sample")) }),
            sample_block,
            Block::List(List::row(vec![Block::Control(pad), Block::Control(use_sample)])),
        ]);
        let margin = form.metrics().section_spacing;
        let padded = List::vertical(vec![Block::Gap(margin), Block::List(content), Block::Gap(margin)]).spaced(0);
        if let Block::Section(sample_section) = section(p("trax_sound.sample"), Block::List(padded)) {
            form.blocks.push(Block::Section(Section { header: false, ..sample_section }));
        }
        let required = Text::multiline(p("trax_sound.pack_required")).colored(form.metrics().soft_text_color);
        let sources = vec![
            RadioItem { under: Some(Block::Text(required)), ..RadioItem::text(CONFIGURED_PACK, p("trax_sound.configured")) },
            RadioItem::text(CUSTOM_PACK, p("trax_sound.custom_pack")),
        ];
        let pack_source = form.grid_section(p("trax_sound.pack_source"), Radio::grid(sources, 1));
        let audience =
            radio(form, &[(EVERYONE, p("trax_sound.everyone")), (CUSTOM_AUDIENCE, p("trax_sound.custom_audience"))], 1);
        form.section(p("trax_sound.audience"), Block::Control(audience));
        Self { pack, icon, pick_pack, sample, pad, use_sample, grid, picker, pack_source, audience }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        if let Some(Control::Packs(grid)) = form.control_mut(self.grid) {
            grid.packs = def.context.sound_packs.iter().cloned().collect();
        }
        self.set_pack(form, def.int(0));
        let option = def.int(1);
        let variable_id = if option == OPTION_LITERAL { NO_VARIABLE_ID } else { def.variable(0) };
        let init = Init { variable_id, target: def.int(3), option, literal: def.int(2), primary: None, same_holder: false };
        init_value(def, form, self.sample, &GLOBAL_AND_CONTEXT, init);
        set_radio(form, self.pack_source, def.int(4));
        set_radio(form, self.audience, def.int(5));
    }

    fn source_disabled(&self, form: &Form, base: SourceBase, _id: usize) -> bool {
        match base {
            SourceBase::Furni => radio_value(form, self.pack_source) == CONFIGURED_PACK,
            SourceBase::Users => radio_value(form, self.audience) == EVERYONE,
            SourceBase::Merged => false,
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.sample);
        vec![self.pack, option, number, target, radio_value(form, self.pack_source), radio_value(form, self.audience)]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let literal = value_of(form, self.sample).0 == OPTION_LITERAL;
        vec![if literal { NO_VARIABLE_ID.to_string() } else { value_id(form, self.sample) }]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.pad {
            form.set_section_disabled(self.use_sample, false);
            return Request::PreviewSample(self.pad(form).sample());
        }
        if control == self.grid
            && let Some(Control::Packs(grid)) = form.control_mut(control)
            && let Some(pack) = grid.picked.take()
        {
            self.set_pack(form, pack);
            return Request::StopSamplePreview;
        }
        Request::None
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.pick_pack {
            form.show_detached(self.picker, true);
        } else if control == self.use_sample {
            let selected = self.pad(form).selected;
            if selected != 0 {
                if let Some(value) = form.value_mut(self.sample) {
                    value.typed(&selected.to_string());
                }
                set_radio(form, self.pack_source, CONFIGURED_PACK);
            }
        }
        Request::None
    }

    fn closed(&self) -> Request {
        Request::StopSamplePreview
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.sample, history);
    }
}
