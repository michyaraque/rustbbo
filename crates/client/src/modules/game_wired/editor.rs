use std::sync::Arc;

use proto::messages::{Specifics, UpdateExtra, WiredDefinition, WiredKind, WiredUpdate, WiredVariable};

use super::advanced_sections::{self, AdvancedSections};
use super::elements::advanced::Advanced;
use super::elements::{self, Element, Spec};
use super::form::{Block, Caption, ControlId, Form, HeaderButton, Ink, Section, Text, TitleSource, section};
use super::highlight::Picks;
use super::input_sources::{self, PickSlot};
use super::style::StyleKind;
use super::trax::SoundPack;

pub const PICK_FURNIS_CAPTION: &str = "wiredfurni.pickfurnis.caption";
const PICK_FURNIS_DESC: &str = "wiredfurni.pickfurnis.desc";
const WRITE_TO_LOGS: i32 = 49;
const WEB_API: i32 = 2002;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Danger,
    NonOwner,
    Element(&'static str, &'static str),
}

impl Confirmation {
    pub fn keys(self) -> (&'static str, &'static str) {
        match self {
            Self::Danger => ("${wiredfurni.danger.1.change.confirm.title}", "${wiredfurni.danger.1.change.confirm.body}"),
            Self::NonOwner => ("${wiredfurni.nonowner.change.confirm.title}", "${wiredfurni.nonowner.change.confirm.body}"),
            Self::Element(title, body) => (title, body),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveStep {
    Confirm(Confirmation),
    Invalid(Caption),
    Send(WiredUpdate),
}

#[derive(Debug, Clone, Default)]
pub struct Setup {
    pub variables: Option<Vec<WiredVariable>>,
    pub context_visible: bool,
    pub can_write: bool,
    pub guilds: Vec<proto::messages::GroupEntry>,
    pub menu_enabled: bool,
    pub timezones: String,
    pub last_timezone: String,
    pub achievements: Vec<String>,
    pub darken_levels: String,
    pub sound_packs: Arc<[SoundPack]>,
    pub neighborhood: super::neighborhood::Size,
    pub style: StyleKind,
}

pub struct Editor {
    pub def: WiredDefinition,
    pub setup: Setup,
    pub name: String,
    pub spec: &'static Spec,
    pub element: Element,
    pub form: Form,
    selector_options: Option<ControlId>,
    delay: Option<ControlId>,
    picks: Vec<i32>,
    picks2: Vec<i32>,
    advanced: AdvancedSections,
    dual: bool,
}

fn holder_key(kind: WiredKind) -> &'static str {
    match kind {
        WiredKind::Trigger => "trigger",
        WiredKind::Action => "action",
        WiredKind::Condition => "condition",
        WiredKind::Addon => "addon",
        WiredKind::Selector => "selector",
        WiredKind::Variable => "variable",
    }
}

impl Editor {
    pub fn open(def: WiredDefinition, name: String, can_write: bool, setup: Setup) -> Option<Self> {
        let spec = elements::find(def.kind(), def.code)?;
        if !setup.style.has_header() {
            return None;
        }
        let mut form = Form::styled(setup.style);
        let button = spec.state_snapshot.then_some(HeaderButton::Snapshot);
        form.blocks.push(Block::Header { name: name.clone(), key: holder_key(def.kind()), button, sources: None });
        let element = spec.build(&mut form);
        if let Some(Block::Header { sources, .. }) = form.blocks.first_mut() {
            *sources = element.header_sources();
        }
        let selector_options = matches!(def.specifics, Specifics::Selector { .. }).then(|| {
            form.checks_section(
                Caption::params("selector_options_selector"),
                vec![(-1, Caption::params("selector_option.0")), (-1, Caption::params("selector_option.1"))],
            )
        });
        let mut editor = Self {
            dual: def.input_sources.dual_furni_picking(),
            picks: def.stuff_ids.clone(),
            picks2: def.stuff_ids2.clone(),
            def,
            setup,
            name,
            spec,
            element,
            form,
            selector_options,
            delay: None,
            advanced: AdvancedSections::default(),
        };
        if editor.selection_mode() && !editor.hide_pick_furni_instructions() {
            let mut text = Text::multiline(Caption::key(PICK_FURNIS_DESC));
            text.color = Some(Ink::Soft);
            editor.form.blocks.push(section(Caption::key(PICK_FURNIS_CAPTION), Block::Text(text)));
        }
        if editor.def.kind() == WiredKind::Action && spec.allow_delaying() {
            editor.delay = Some(editor.form.delay_section());
        }
        let advanced = Advanced::of(spec.kind, spec.code);
        editor.advanced = AdvancedSections::build(&editor.def, &advanced, &mut editor.form);
        editor.form.blocks.push(Block::Footer { save_disabled: !can_write });
        editor.edit_start();
        Some(editor)
    }

    fn edit_start(&mut self) {
        let def = self.def.clone();
        if let (Some(id), Specifics::Selector { filter, invert }) = (self.selector_options, def.specifics)
            && let Some(c) = self.form.checks_mut(id)
        {
            c.set(0, filter);
            c.set(1, invert);
        }
        self.refresh_picks();
        if let (Some(id), Specifics::Action { delay_in_pulses }) = (self.delay, def.specifics)
            && let Some(d) = self.form.delay_mut(id)
        {
            d.set_encoded(delay_in_pulses);
        }
        let context = elements::EditContext {
            variables: self.setup.variables.as_deref(),
            context_visible: self.setup.context_visible,
            can_write: self.setup.can_write,
            guilds: &self.setup.guilds,
            timezones: &self.setup.timezones,
            last_timezone: &self.setup.last_timezone,
            achievements: &self.setup.achievements,
            darken_levels: &self.setup.darken_levels,
            sound_packs: &self.setup.sound_packs,
            neighborhood: self.setup.neighborhood,
        };
        self.element.edit_start(&def, context, &mut self.form);
        let picks = self.source_picks();
        self.advanced.start(&mut self.def, &self.element, &mut self.form, picks);
        let button = if self.spec.kind == WiredKind::Variable && self.setup.menu_enabled {
            self.element.initial_variable_name(&def).filter(|n| !n.is_empty()).map(HeaderButton::VariableMenu)
        } else if (self.spec.kind, self.spec.code) == (WiredKind::Action, WRITE_TO_LOGS) {
            Some(HeaderButton::ViewLogs)
        } else if (self.spec.kind, self.spec.code) == (WiredKind::Addon, WEB_API) {
            Some(HeaderButton::ApiDocs)
        } else {
            self.spec.state_snapshot.then_some(HeaderButton::Snapshot)
        };
        if let Some(Block::Header { button: slot, .. }) = self.form.blocks.first_mut() {
            *slot = button;
        }
    }

    #[cfg(test)]
    pub(super) fn advanced(&self) -> &AdvancedSections {
        &self.advanced
    }

    fn source_picks(&self) -> input_sources::Picks {
        input_sources::Picks {
            first: self.picks.len(),
            second: self.picks2.len(),
            counted: self.dual || self.hide_pick_furni_instructions(),
            dual: self.dual,
        }
    }

    pub fn refresh_sources(&mut self) {
        let picks = self.source_picks();
        advanced_sections::refresh(&mut self.def, &self.element, &mut self.form, picks);
    }

    pub fn retype_source(&mut self, selector: ControlId) {
        advanced_sections::retyped(&mut self.element, &mut self.form, selector);
    }

    pub fn step_source(&mut self, id: ControlId, forward: bool) {
        advanced_sections::step(&mut self.def, &mut self.form, id, forward);
    }

    pub fn width_modifier(&self) -> f32 {
        self.element.width_modifier().unwrap_or(self.spec.width_modifier)
    }

    pub fn selection_mode(&self) -> bool {
        self.def.input_sources.allow_furni_selection() || self.spec.furni_selection()
    }

    fn hide_pick_furni_instructions(&self) -> bool {
        if self.spec.force_hide_pick_furni {
            return true;
        }
        !self.def.input_sources.furni_selection_default() && !self.spec.furni_selection()
    }

    fn active(&mut self) -> &mut Vec<i32> {
        if !self.dual || self.form.picks.active == PickSlot::First { &mut self.picks } else { &mut self.picks2 }
    }

    pub fn stuff_selected(&mut self, id: i32) -> bool {
        if !self.selection_mode() || (!self.def.allow_wall_furni && id < 0) {
            return false;
        }
        let limit = self.def.furni_limit.max(0) as usize;
        let active = self.active();
        if let Some(i) = active.iter().position(|&p| p == id) {
            active.remove(i);
        } else if active.len() < limit {
            active.push(id);
        }
        self.refresh_picks();
        true
    }

    pub fn stuff_removed(&mut self, id: i32) -> bool {
        let before = self.picks.len() + self.picks2.len();
        self.picks.retain(|&p| p != id);
        self.picks2.retain(|&p| p != id);
        let changed = before != self.picks.len() + self.picks2.len();
        if changed {
            self.refresh_picks();
        }
        changed
    }

    pub fn picked(&self) -> (&[i32], &[i32]) {
        (&self.picks, &self.picks2)
    }

    pub fn set_picked(&mut self, first: Option<Vec<i32>>, second: Option<Vec<i32>>) -> Result<(), String> {
        if !self.selection_mode() {
            return Err("it does not work with chosen furni".to_owned());
        }
        if second.is_some() && !self.dual {
            return Err("it has only one list of furni".to_owned());
        }
        let limit = self.def.furni_limit.max(0) as usize;
        for picked in [&first, &second].into_iter().flatten() {
            if picked.len() > limit {
                return Err(format!("it takes {limit} furni at most"));
            }
            if !self.def.allow_wall_furni && picked.iter().any(|id| *id < 0) {
                return Err("it does not take furni of the walls".to_owned());
            }
        }
        self.picks = first.unwrap_or_else(|| std::mem::take(&mut self.picks));
        self.picks2 = second.unwrap_or_else(|| std::mem::take(&mut self.picks2));
        self.refresh_picks();
        Ok(())
    }

    pub fn source_options(&self, id: ControlId) -> Option<(Vec<Caption>, Option<usize>)> {
        self.form.source(id).map(|source| source.source.options(&self.def))
    }

    pub fn choose_source(&mut self, id: ControlId, at: usize) -> bool {
        let most = self.source_options(id).map_or(0, |(options, _)| options.len());
        for _ in 0..most {
            if self.source_options(id).is_some_and(|(_, chosen)| chosen == Some(at)) {
                break;
            }
            self.step_source(id, true);
        }
        let is_chosen = self.source_options(id).is_some_and(|(_, chosen)| chosen == Some(at));
        self.refresh_sources();
        is_chosen
    }

    fn refresh_picks(&mut self) {
        let caption = Caption::Params {
            key: PICK_FURNIS_CAPTION.into(),
            params: vec![("count", self.picks.len().to_string()), ("limit", self.def.furni_limit.to_string())],
        };
        for block in &mut self.form.blocks {
            if let Block::Section(Section { title: TitleSource::Fixed(title), .. }) = block
                && matches!(title, Caption::Key(k) | Caption::Params { key: k, .. } if k == PICK_FURNIS_CAPTION)
            {
                *title = caption.clone();
            }
        }
    }

    pub fn header_button(&self) -> Option<&HeaderButton> {
        match self.form.blocks.first() {
            Some(Block::Header { button, .. }) => button.as_ref(),
            _ => None,
        }
    }

    pub fn picks(&self) -> Picks<'_> {
        Picks { active: self.def.id, first: &self.picks, second: &self.picks2, dual: self.dual }
    }

    pub fn has_picks(&self) -> bool {
        !self.picks.is_empty() || !self.picks2.is_empty()
    }

    pub fn clear_picks(&mut self) {
        self.picks.clear();
        self.picks2.clear();
        self.refresh_picks();
    }

    pub fn clipboard_key(&self) -> (WiredKind, i32) {
        (self.spec.kind, self.spec.code)
    }

    pub fn same_element(&self, def: &WiredDefinition) -> bool {
        elements::find(def.kind(), def.code).is_some_and(|s| (s.kind, s.code) == self.clipboard_key())
    }

    pub fn save_disabled(&self) -> bool {
        self.form.blocks.iter().any(|b| matches!(b, Block::Footer { save_disabled: true }))
    }

    pub fn set_save_disabled(&mut self, disabled: bool) {
        for block in &mut self.form.blocks {
            if let Block::Footer { save_disabled } = block {
                *save_disabled = disabled;
            }
        }
    }

    fn selector_flags(&self) -> (bool, bool) {
        let checks = self.selector_options.and_then(|id| self.form.checks(id));
        (checks.is_some_and(|c| c.selected[0]), checks.is_some_and(|c| c.selected[1]))
    }

    pub fn save(&self, owner: bool, change_confirmed: bool) -> SaveStep {
        let (filter, invert) = self.selector_flags();
        if self.selector_options.is_some() && invert && !filter {
            return SaveStep::Confirm(Confirmation::Danger);
        }
        if !owner && !change_confirmed {
            return SaveStep::Confirm(Confirmation::NonOwner);
        }
        if let Some((title, body)) = self.element.confirmation(&self.form) {
            return SaveStep::Confirm(Confirmation::Element(title, body));
        }
        self.step()
    }

    pub fn step(&self) -> SaveStep {
        self.update().map_or_else(SaveStep::Invalid, SaveStep::Send)
    }

    pub fn finalize(&mut self, history: &mut crate::modules::game_wired::varpick::History) {
        self.element.finalize(&mut self.form, history);
    }

    fn form_error(&self) -> Option<Caption> {
        self.form.enabled_controls().into_iter().find_map(|id| self.form.value(id)?.error()).map(|e| Caption::key(e.key().0))
    }

    pub fn update(&self) -> Result<WiredUpdate, Caption> {
        if let Some(error) = self.element.form_problem(&self.form).or_else(|| self.form_error()) {
            return Err(error);
        }
        if let Some(error) = self.element.validate(&self.form) {
            return Err(Caption::Key(error));
        }
        let extra = match self.def.specifics {
            Specifics::Action { .. } => UpdateExtra::Delay(self.delay.and_then(|id| self.form.delay(id)).map_or(0, |d| d.encoded())),
            Specifics::Condition { .. } => UpdateExtra::Quantifier(self.advanced.quantifier(&self.form)),
            Specifics::Selector { .. } => {
                let (filter, invert) = self.selector_flags();
                UpdateExtra::Selector { filter, invert }
            }
            Specifics::Trigger | Specifics::Addon | Specifics::Variable => UpdateExtra::None,
        };
        Ok(WiredUpdate {
            id: self.def.id,
            int_params: self.element.int_params(&self.form),
            variable_ids: self.element.variable_ids(&self.form),
            string_param: self.element.string_param(&self.form),
            stuff_ids: self.picks.clone(),
            stuff_ids2: self.picks2.clone(),
            extra,
            furni_sources: self.def.furni_sources.clone(),
            user_sources: self.def.user_sources.clone(),
        })
    }

    pub fn store(&mut self, update: &WiredUpdate) {
        self.def.int_params = update.int_params.clone();
        self.def.variable_ids = update.variable_ids.clone();
        self.def.string_param = update.string_param.clone();
        self.def.stuff_ids = update.stuff_ids.clone();
        self.def.stuff_ids2 = update.stuff_ids2.clone();
    }
}

pub fn paste(def: &mut WiredDefinition, entry: &WiredUpdate) {
    def.int_params = entry.int_params.clone();
    def.string_param = entry.string_param.clone();
    def.variable_ids = entry.variable_ids.clone();
    def.stuff_ids = entry.stuff_ids.clone();
    def.stuff_ids2 = entry.stuff_ids2.clone();
    def.furni_sources = entry.furni_sources.clone();
    def.user_sources = entry.user_sources.clone();
    match (&mut def.specifics, entry.extra) {
        (Specifics::Action { delay_in_pulses }, UpdateExtra::Delay(delay)) => *delay_in_pulses = delay,
        (Specifics::Condition { quantifier_code, .. }, UpdateExtra::Quantifier(code)) => *quantifier_code = code,
        (Specifics::Selector { filter, invert }, UpdateExtra::Selector { filter: f, invert: i }) => (*filter, *invert) = (f, i),
        _ => {}
    }
}

pub fn reset(def: &mut WiredDefinition) {
    def.int_params = def.default_int_params.clone();
    def.string_param.clear();
    def.variable_ids = def.variable_ids.iter().map(|_| "0".to_string()).collect();
    def.stuff_ids.clear();
    def.stuff_ids2.clear();
    def.furni_sources = def.input_sources.default_furni.clone();
    def.user_sources = def.input_sources.default_users.clone();
    match &mut def.specifics {
        Specifics::Action { delay_in_pulses } => *delay_in_pulses = 0,
        Specifics::Condition { quantifier_code, .. } => *quantifier_code = 0,
        Specifics::Selector { filter, invert } => (*filter, *invert) = (false, false),
        Specifics::Trigger | Specifics::Addon | Specifics::Variable => {}
    }
}

pub fn element_name(name: Option<&str>, type_id: i32) -> String {
    name.map_or_else(|| format!("NAME: {type_id}"), str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{FURNI_SOURCE_FURNI_PICKS_1, InputSources, QuantifierType, WiredContext};

    fn def(code: i32, specifics: Specifics) -> WiredDefinition {
        WiredDefinition {
            furni_limit: 2,
            stuff_ids: vec![5],
            stuff_ids2: vec![],
            stuff_type_id: 1,
            id: 9,
            string_param: String::new(),
            int_params: vec![],
            variable_ids: vec![],
            furni_sources: vec![FURNI_SOURCE_FURNI_PICKS_1],
            user_sources: vec![],
            code,
            specifics,
            advanced_mode: false,
            input_sources: InputSources {
                allowed_furni: vec![vec![FURNI_SOURCE_FURNI_PICKS_1]],
                default_furni: vec![FURNI_SOURCE_FURNI_PICKS_1],
                ..InputSources::default()
            },
            allow_wall_furni: false,
            context: WiredContext::default(),
            default_int_params: vec![],
        }
    }

    #[test]
    fn unknown_elements_do_not_open() {
        assert!(Editor::open(def(999, Specifics::Trigger), "x".into(), true, Setup::default()).is_none());
    }

    #[test]
    fn furni_picks_toggle_within_the_limit_and_skip_wall_items() {
        let mut e = Editor::open(def(1, Specifics::Trigger), "x".into(), true, Setup::default()).unwrap();
        assert!(e.stuff_selected(6));
        assert!(e.stuff_selected(7));
        assert!(!e.stuff_selected(-8));
        assert!(e.stuff_selected(5));
        assert!(e.stuff_selected(7));
        let update = e.update().unwrap();
        assert_eq!(update.stuff_ids, vec![6, 7]);
        let has_caption = e.form.blocks.iter().any(|b| {
            matches!(b, Block::Section(Section { title: TitleSource::Fixed(Caption::Params { params, .. }), .. }) if params[0].1 == "2")
        });
        assert!(has_caption);
    }

    #[test]
    fn actions_carry_their_delay_and_ask_non_owners() {
        let e = Editor::open(def(11, Specifics::Action { delay_in_pulses: 6 }), "x".into(), true, Setup::default()).unwrap();
        assert_eq!(e.save(false, false), SaveStep::Confirm(Confirmation::NonOwner));
        let SaveStep::Send(update) = e.save(true, false) else { panic!() };
        assert_eq!(update.extra, UpdateExtra::Delay(6));
    }

    #[test]
    fn inverted_selectors_without_filter_need_confirmation() {
        let e = Editor::open(def(5, Specifics::Selector { filter: false, invert: true }), "x".into(), true, Setup::default()).unwrap();
        assert_eq!(e.save(true, true), SaveStep::Confirm(Confirmation::Danger));
        let c = Editor::open(
            def(2, Specifics::Condition { quantifier_code: 0, quantifier_type: QuantifierType::None, invert: false }),
            "x".into(),
            true,
            Setup::default(),
        )
        .unwrap();
        let SaveStep::Send(update) = c.save(true, false) else { panic!() };
        assert_eq!(update.extra, UpdateExtra::Quantifier(0));
    }

    #[test]
    fn paste_and_reset_rewrite_the_definition() {
        let mut d = def(11, Specifics::Action { delay_in_pulses: 6 });
        d.int_params = vec![3];
        d.default_int_params = vec![1];
        d.variable_ids = vec!["7".into()];
        let e = Editor::open(d.clone(), "x".into(), true, Setup::default()).unwrap();
        let mut entry = e.update().unwrap();
        entry.stuff_ids = vec![8];
        entry.extra = UpdateExtra::Delay(2);
        let mut pasted = d.clone();
        paste(&mut pasted, &entry);
        assert_eq!((pasted.stuff_ids.clone(), pasted.specifics), (vec![8], Specifics::Action { delay_in_pulses: 2 }));
        assert!(pasted.variable_ids.is_empty());
        let mut fresh = d.clone();
        reset(&mut fresh);
        assert_eq!(fresh.variable_ids, vec!["0".to_string()]);
        reset(&mut pasted);
        assert_eq!(pasted.int_params, vec![1]);
        assert!(pasted.stuff_ids.is_empty());
        assert_eq!(pasted.specifics, Specifics::Action { delay_in_pulses: 0 });
        assert_eq!(pasted.furni_sources, vec![FURNI_SOURCE_FURNI_PICKS_1]);
    }

    #[test]
    fn clearing_picks_and_matching_elements_use_the_element_code() {
        let mut e = Editor::open(def(18, Specifics::Action { delay_in_pulses: 0 }), "x".into(), true, Setup::default()).unwrap();
        assert!(e.has_picks());
        e.clear_picks();
        assert!(!e.has_picks());
        assert!(e.same_element(&def(36, Specifics::Action { delay_in_pulses: 0 })));
        assert!(!e.same_element(&def(18, Specifics::Trigger)));
    }
}
