use proto::messages::{QuantifierType, Specifics, WiredDefinition};

use super::elements::Element;
use super::elements::advanced::{Advanced, Merged, TypePicker};
use super::form::{self, Block, Caption, Control, ControlId, Form, HeaderOption, Radio, RadioItem, Section, TitleSource};
use super::input_sources::{MergedSource, Picks, SourceBase, SourceControl, has_advanced_sources};
use super::sources::{self, FURNI, SourceTypes, USERS};

const QUANTIFIER_TITLE: &str = "quantifier_selection";

#[derive(Debug, Clone, Default)]
pub struct AdvancedSections {
    expand: Option<ControlId>,
    always: bool,
    quantifier: Option<ControlId>,
    sources: Vec<ControlId>,
}

fn quantifier_group(quantifier: QuantifierType) -> &'static str {
    match quantifier {
        QuantifierType::Furni => "furni",
        QuantifierType::Users => "users",
        QuantifierType::Variables => "variables",
        QuantifierType::None | QuantifierType::Other(_) => "",
    }
}

fn quantifier_radio(quantifier: QuantifierType, invert: bool, code: i32) -> Radio {
    let (group, sign) = (quantifier_group(quantifier), if invert { ".neg" } else { "" });
    let option = |id: i32| RadioItem::text(id, Caption::params(format!("quantifier.{group}{sign}.{id}")));
    let mut radio = Radio::grid(vec![option(0), option(1)], 1);
    radio.select(code);
    radio
}

fn is_claimed(form: &Form, merged: &Merged) -> bool {
    form.controls.iter().any(|c| match c {
        Control::Value(v) => v.source.as_ref().is_some_and(|s| s.is_pair(merged.furni, merged.users)),
        Control::Source(s) => s.base == SourceBase::Merged && s.source.is_pair(merged.furni, merged.users),
        _ => false,
    })
}

impl AdvancedSections {
    pub fn build(def: &WiredDefinition, advanced: &Advanced, form: &mut Form) -> Self {
        let mut sections = Self { always: advanced.always, ..Self::default() };
        if !def.advanced_mode {
            return sections;
        }
        let mut items = Vec::new();
        if let Specifics::Condition { quantifier_code, quantifier_type, invert } = def.specifics
            && quantifier_type != QuantifierType::None
        {
            let id = form.add(Control::Radio(quantifier_radio(quantifier_type, invert, quantifier_code)));
            items.push(form::section(Caption::params(QUANTIFIER_TITLE), Block::Control(id)));
            sections.quantifier = Some(id);
        }
        if has_advanced_sources(def) {
            sections.add_sources(def, advanced, form, &mut items);
        }
        if !items.is_empty() {
            let expand = form.add(Control::Expand(advanced.always));
            sections.expand = Some(expand);
            form.blocks.push(Block::Advanced(form::Advanced { expand, always: advanced.always, items }));
        }
        sections
    }

    fn add_sources(&mut self, def: &WiredDefinition, advanced: &Advanced, form: &mut Form, items: &mut Vec<Block>) {
        let merged = advanced.merged;
        for index in (0..def.input_sources.allowed_furni.len()).filter(|i| merged.iter().all(|m| m.furni != Some(*i))) {
            let source = MergedSource::pair(Some(index), None);
            items.push(self.source_section(form, SourceBase::Furni, index, source, advanced.furni.caption(index), None));
        }
        for index in (0..def.input_sources.allowed_users.len()).filter(|i| merged.iter().all(|m| m.users != Some(*i))) {
            let source = MergedSource::pair(None, Some(index));
            items.push(self.source_section(form, SourceBase::Users, index, source, advanced.users.caption(index), None));
        }
        for (id, m) in merged.iter().enumerate().filter(|(_, m)| !is_claimed(form, m)).collect::<Vec<_>>() {
            let selector = (m.picker == TypePicker::Header).then(|| form.add(Control::SourceType(SourceTypes::default())));
            let source = MergedSource::pair(m.furni, m.users);
            items.push(self.source_section(form, SourceBase::Merged, id, source, Caption::params(m.title), selector));
        }
    }

    fn source_section(
        &mut self,
        form: &mut Form,
        base: SourceBase,
        id: usize,
        source: MergedSource,
        title: Caption,
        selector: Option<ControlId>,
    ) -> Block {
        let control = form.add(Control::Source(Box::new(SourceControl { base, id, source, selector, disabled: false })));
        self.sources.push(control);
        let mut right = vec![HeaderOption::Picks(control)];
        right.extend(selector.map(HeaderOption::SourceType));
        Block::Section(Section {
            title: TitleSource::Fixed(title),
            header: true,
            splitter: true,
            title_y_offset: 0,
            left: None,
            right,
            child: Box::new(Block::Control(control)),
            expand: None,
            key: None,
        })
    }

    pub fn quantifier(&self, form: &Form) -> i32 {
        self.quantifier.and_then(|id| form.radio(id)).map_or(0, |r| r.selected)
    }

    pub fn start(&self, def: &mut WiredDefinition, element: &Element, form: &mut Form, picks: Picks) {
        for i in 0..form.controls.len() {
            let target = target_of(element, form, ControlId(i));
            if let (Some(source), Some(target)) = (source_mut(form, ControlId(i)), target) {
                source.start(target);
            }
        }
        refresh(def, element, form, picks);
        let changed = self.sources.iter().any(|&id| form.source(id).is_some_and(|s| s.source.uses_non_default(def)));
        let open = self.always || changed || self.quantifier(form) != 0;
        if let Some(Control::Expand(expanded)) = self.expand.and_then(|id| form.control_mut(id)) {
            *expanded = open;
        }
    }
}

fn target_of(element: &Element, form: &Form, id: ControlId) -> Option<i32> {
    match form.control(id)? {
        Control::Value(value) => Some(value.target()),
        Control::Source(source) => Some(match source.base {
            SourceBase::Furni => FURNI,
            SourceBase::Users => USERS,
            SourceBase::Merged => element.merged_type(form, source.id),
        }),
        _ => None,
    }
}

fn source_mut(form: &mut Form, id: ControlId) -> Option<&mut MergedSource> {
    match form.control_mut(id)? {
        Control::Value(value) => value.source.as_mut(),
        Control::Source(source) => Some(&mut source.source),
        _ => None,
    }
}

pub fn refresh(def: &mut WiredDefinition, element: &Element, form: &mut Form, picks: Picks) {
    element.adjust_sources(form, def);
    if !has_advanced_sources(def) {
        return;
    }
    for i in 0..form.controls.len() {
        let id = ControlId(i);
        let Some(target) = target_of(element, form, id) else { continue };
        if let Some(source) = source_mut(form, id) {
            source.retarget(def, target);
            source.refresh(def, picks);
        }
        let Some((base, merged, selector)) = form.source(id).map(|s| (s.base, s.id, s.selector)) else { continue };
        let disabled = element.source_disabled(form, base, merged);
        if let Some(Control::Source(source)) = form.control_mut(id) {
            source.disabled = disabled;
        }
        if let Some(types) = selector.and_then(|s| form.source_types_mut(s))
            && (types.options.is_empty() || types.selected != target)
        {
            types.reinit(sources::merged_options(&[], false, target), target);
        }
    }
}

pub fn retyped(element: &mut Element, form: &mut Form, selector: ControlId) {
    let Some(id) = form.source_controls().find(|s| s.selector == Some(selector)).map(|s| s.id) else { return };
    let Some(target) = form.source_types(selector).map(|t| t.selected) else { return };
    element.set_merged_type(form, id, target);
}

pub fn step(def: &mut WiredDefinition, form: &mut Form, id: ControlId, forward: bool) {
    if form.source(id).is_some_and(|s| s.disabled) {
        return;
    }
    if let Some(source) = source_mut(form, id) {
        source.step(def, forward);
    }
}

pub fn pick(form: &mut Form, id: ControlId) {
    let view = match form.control(id) {
        Some(Control::Source(s)) if !s.disabled => s.source.view.as_ref(),
        Some(Control::Value(v)) if !v.reference_on_target() => v.source.as_ref().and_then(|s| s.view.as_ref()),
        _ => None,
    };
    if let Some(slot) = view.and_then(|v| v.pick) {
        form.picks.active = slot;
    }
}

#[cfg(test)]
mod tests;
