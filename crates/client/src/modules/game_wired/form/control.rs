use super::super::controls::{Delay, NumberInput, SliderSection, TextInput};
use super::super::fx_preview::FxPreview;
use super::super::input_sources::SourceControl;
use super::super::palette::Palette;
use super::super::sources::SourceTypes;
use super::super::trax::{PackGrid, SamplePad};
use super::super::value::ValueOrVariable;
use super::super::varpick::VariablePicker;
use super::blocks::{AssetButton, Block, Text, ToggleAsset};
use super::caption::Caption;
use super::choices::{Checks, Dropdown, Radio};
use super::{ControlId, Form};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Avatar {
    pub figure: String,
}

#[derive(Debug, Clone)]
pub enum Control {
    Radio(Radio),
    Checks(Checks),
    Input(TextInput),
    Slider(SliderSection),
    Delay(Delay),
    Dropdown(Dropdown),
    Number(NumberInput),
    Button(Caption),
    Container(Box<Block>),
    Asset(AssetButton),
    Toggle(ToggleAsset),
    Floor(Box<super::super::neighborhood::FloorDrawing>),
    Link(Caption),
    Expand(bool),
    Variable(Box<VariablePicker>),
    Value(Box<ValueOrVariable>),
    SourceType(SourceTypes),
    Source(Box<SourceControl>),
    Avatar(Avatar),
    Palette(Palette),
    Embed(Box<ui::layout::Node>),
    Hierarchy(super::super::hierarchy::Hierarchy),
    PackIcon(i32),
    Samples(SamplePad),
    Packs(PackGrid),
    FxPreview(Box<FxPreview>),
    Label(Text),
    Picture(&'static str),
    MessageToolbar(super::super::message_editor::Toolbar),
    MessagePreview(Option<(i32, i32)>),
    Rule(Box<super::super::contracts::RuleEditor>),
    ItemIcon,
    Anchor,
}

impl Form {
    pub fn control(&self, id: ControlId) -> Option<&Control> {
        self.controls.get(id.0)
    }

    pub fn control_mut(&mut self, id: ControlId) -> Option<&mut Control> {
        self.controls.get_mut(id.0)
    }

    pub fn radio(&self, id: ControlId) -> Option<&Radio> {
        match self.control(id) {
            Some(Control::Radio(r)) => Some(r),
            _ => None,
        }
    }

    pub fn radio_mut(&mut self, id: ControlId) -> Option<&mut Radio> {
        match self.control_mut(id) {
            Some(Control::Radio(r)) => Some(r),
            _ => None,
        }
    }

    pub fn checks(&self, id: ControlId) -> Option<&Checks> {
        match self.control(id) {
            Some(Control::Checks(c)) => Some(c),
            _ => None,
        }
    }

    pub fn checks_mut(&mut self, id: ControlId) -> Option<&mut Checks> {
        match self.control_mut(id) {
            Some(Control::Checks(c)) => Some(c),
            _ => None,
        }
    }

    pub fn input(&self, id: ControlId) -> Option<&TextInput> {
        match self.control(id) {
            Some(Control::Input(t)) => Some(t),
            _ => None,
        }
    }

    pub fn input_mut(&mut self, id: ControlId) -> Option<&mut TextInput> {
        match self.control_mut(id) {
            Some(Control::Input(t)) => Some(t),
            _ => None,
        }
    }

    pub fn slider(&self, id: ControlId) -> Option<&SliderSection> {
        match self.control(id) {
            Some(Control::Slider(s)) => Some(s),
            _ => None,
        }
    }

    pub fn slider_mut(&mut self, id: ControlId) -> Option<&mut SliderSection> {
        match self.control_mut(id) {
            Some(Control::Slider(s)) => Some(s),
            _ => None,
        }
    }

    pub fn delay(&self, id: ControlId) -> Option<&Delay> {
        match self.control(id) {
            Some(Control::Delay(d)) => Some(d),
            _ => None,
        }
    }

    pub fn dropdown(&self, id: ControlId) -> Option<&Dropdown> {
        match self.control(id) {
            Some(Control::Dropdown(d)) => Some(d),
            _ => None,
        }
    }

    pub fn dropdown_mut(&mut self, id: ControlId) -> Option<&mut Dropdown> {
        match self.control_mut(id) {
            Some(Control::Dropdown(d)) => Some(d),
            _ => None,
        }
    }

    pub fn number(&self, id: ControlId) -> Option<&NumberInput> {
        match self.control(id) {
            Some(Control::Number(n)) => Some(n),
            _ => None,
        }
    }

    pub fn number_mut(&mut self, id: ControlId) -> Option<&mut NumberInput> {
        match self.control_mut(id) {
            Some(Control::Number(n)) => Some(n),
            _ => None,
        }
    }

    pub fn variable(&self, id: ControlId) -> Option<&VariablePicker> {
        match self.control(id) {
            Some(Control::Variable(p)) => Some(p),
            _ => None,
        }
    }

    pub fn variable_mut(&mut self, id: ControlId) -> Option<&mut VariablePicker> {
        match self.control_mut(id) {
            Some(Control::Variable(p)) => Some(p),
            _ => None,
        }
    }

    pub fn value(&self, id: ControlId) -> Option<&ValueOrVariable> {
        match self.control(id) {
            Some(Control::Value(v)) => Some(v),
            _ => None,
        }
    }

    pub fn avatar(&self, id: ControlId) -> Option<&Avatar> {
        match self.control(id) {
            Some(Control::Avatar(a)) => Some(a),
            _ => None,
        }
    }

    pub fn hierarchy(&self, id: ControlId) -> Option<&super::super::hierarchy::Hierarchy> {
        match self.control(id) {
            Some(Control::Hierarchy(h)) => Some(h),
            _ => None,
        }
    }

    pub fn hierarchy_mut(&mut self, id: ControlId) -> Option<&mut super::super::hierarchy::Hierarchy> {
        match self.control_mut(id) {
            Some(Control::Hierarchy(h)) => Some(h),
            _ => None,
        }
    }

    pub fn fx_preview_mut(&mut self, id: ControlId) -> Option<&mut FxPreview> {
        match self.control_mut(id) {
            Some(Control::FxPreview(p)) => Some(p),
            _ => None,
        }
    }

    pub fn fx_previews_mut(&mut self) -> impl Iterator<Item = &mut FxPreview> {
        self.controls.iter_mut().filter_map(|c| match c {
            Control::FxPreview(p) => Some(p.as_mut()),
            _ => None,
        })
    }

    pub fn set_label(&mut self, id: ControlId, caption: Caption) {
        if let Some(Control::Label(text)) = self.control_mut(id) {
            text.caption = caption;
        }
    }

    pub fn set_picture(&mut self, id: ControlId, asset: &'static str) {
        if let Some(Control::Picture(shown)) = self.control_mut(id) {
            *shown = asset;
        }
    }

    pub fn palette(&self, id: ControlId) -> Option<&Palette> {
        match self.control(id) {
            Some(Control::Palette(p)) => Some(p),
            _ => None,
        }
    }

    pub fn palette_mut(&mut self, id: ControlId) -> Option<&mut Palette> {
        match self.control_mut(id) {
            Some(Control::Palette(p)) => Some(p),
            _ => None,
        }
    }

    pub fn avatar_mut(&mut self, id: ControlId) -> Option<&mut Avatar> {
        match self.control_mut(id) {
            Some(Control::Avatar(a)) => Some(a),
            _ => None,
        }
    }

    pub fn value_mut(&mut self, id: ControlId) -> Option<&mut ValueOrVariable> {
        match self.control_mut(id) {
            Some(Control::Value(v)) => Some(v),
            _ => None,
        }
    }

    pub fn pickers_mut(&mut self) -> impl Iterator<Item = &mut VariablePicker> {
        self.controls.iter_mut().filter_map(|c| match c {
            Control::Variable(p) => Some(p.as_mut()),
            Control::Value(v) => Some(&mut v.picker),
            _ => None,
        })
    }

    pub fn source_types(&self, id: ControlId) -> Option<&SourceTypes> {
        match self.control(id) {
            Some(Control::SourceType(t)) => Some(t),
            _ => None,
        }
    }

    pub fn source_types_mut(&mut self, id: ControlId) -> Option<&mut SourceTypes> {
        match self.control_mut(id) {
            Some(Control::SourceType(t)) => Some(t),
            _ => None,
        }
    }

    pub fn source(&self, id: ControlId) -> Option<&SourceControl> {
        match self.control(id) {
            Some(Control::Source(s)) => Some(s),
            _ => None,
        }
    }

    pub fn source_controls(&self) -> impl Iterator<Item = &SourceControl> {
        self.controls.iter().filter_map(|c| match c {
            Control::Source(s) => Some(s.as_ref()),
            _ => None,
        })
    }

    pub fn expanded(&self, id: ControlId) -> bool {
        matches!(self.control(id), Some(Control::Expand(true)))
    }

    pub fn delay_mut(&mut self, id: ControlId) -> Option<&mut Delay> {
        match self.control_mut(id) {
            Some(Control::Delay(d)) => Some(d),
            _ => None,
        }
    }
}
