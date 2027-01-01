use proto::messages::{FURNI_SOURCE_FURNI_PICKS_1, FURNI_SOURCE_FURNI_PICKS_2, FURNI_SOURCE_SNAPSHOT, WiredDefinition};

use super::form::{Caption, ControlId};
use super::sources::{self, FURNI, USERS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickSlot {
    #[default]
    First,
    Second,
}

impl PickSlot {
    pub fn asset(self) -> &'static str {
        match self {
            Self::First => "furni_picks_1",
            Self::Second => "furni_picks_2",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceView {
    pub caption: Caption,
    pub fixed: bool,
    pub dual: bool,
    pub pick: Option<PickSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceBase {
    Furni,
    Users,
    Merged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceControl {
    pub base: SourceBase,
    pub id: usize,
    pub source: MergedSource,
    pub selector: Option<ControlId>,
    pub disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedSource {
    furni: Option<usize>,
    users: Option<usize>,
    target: i32,
    remembered: [Option<i32>; 2],
    pub view: Option<SourceView>,
}

#[derive(Debug, Clone, Copy)]
pub struct Picks {
    pub first: usize,
    pub second: usize,
    pub counted: bool,
    pub dual: bool,
}

pub fn has_advanced_sources(def: &WiredDefinition) -> bool {
    def.advanced_mode && !(def.input_sources.allowed_furni.is_empty() && def.input_sources.allowed_users.is_empty())
}

fn allowed(def: &WiredDefinition, kind: i32, index: Option<usize>) -> &[i32] {
    let lists = match kind {
        FURNI => &def.input_sources.allowed_furni,
        USERS => &def.input_sources.allowed_users,
        _ => return &[],
    };
    index.and_then(|i| lists.get(i)).map_or(&[], Vec::as_slice)
}

fn chosen(def: &mut WiredDefinition, kind: i32, index: Option<usize>) -> Option<&mut i32> {
    let index = index?;
    match kind {
        FURNI => def.furni_sources.get_mut(index),
        USERS => def.user_sources.get_mut(index),
        _ => None,
    }
}

impl MergedSource {
    pub fn new(furni: usize, users: usize) -> Self {
        Self::pair(Some(furni), Some(users))
    }

    pub fn pair(furni: Option<usize>, users: Option<usize>) -> Self {
        Self { furni, users, target: FURNI, remembered: [None; 2], view: None }
    }

    pub fn is_pair(&self, furni: Option<usize>, users: Option<usize>) -> bool {
        (self.furni, self.users) == (furni, users)
    }

    pub fn uses_non_default(&self, def: &WiredDefinition) -> bool {
        let (chosen, defaults) = match self.target {
            FURNI => (&def.furni_sources, &def.input_sources.default_furni),
            USERS => (&def.user_sources, &def.input_sources.default_users),
            _ => return false,
        };
        let Some(index) = self.index(self.target) else { return false };
        matches!((chosen.get(index), defaults.get(index)), (Some(a), Some(b)) if a != b)
    }

    pub fn start(&mut self, target: i32) {
        self.target = target;
        self.remembered = [None; 2];
    }

    fn index(&self, kind: i32) -> Option<usize> {
        if kind == USERS { self.users } else { self.furni }
    }

    pub fn retarget(&mut self, def: &mut WiredDefinition, target: i32) {
        let old = std::mem::replace(&mut self.target, target);
        if old == target {
            return;
        }
        if let Some(source) = chosen(def, old, self.index(old)) {
            self.remembered[old as usize] = Some(*source);
        }
        let index = self.index(target);
        let options = allowed(def, target, index);
        let Some(&first) = options.first() else { return };
        let source = self.remembered[target as usize].filter(|r| options.contains(r)).unwrap_or(first);
        if let Some(slot) = chosen(def, target, index) {
            *slot = source;
        }
    }

    pub fn options(&self, def: &WiredDefinition) -> (Vec<Caption>, Option<usize>) {
        let index = self.index(self.target);
        let name = sources::type_name(self.target);
        let options = allowed(def, self.target, index);
        let chosen = match self.target {
            FURNI => index.and_then(|index| def.furni_sources.get(index)),
            USERS => index.and_then(|index| def.user_sources.get(index)),
            _ => None,
        };
        let captions = options.iter().map(|source| Caption::params(format!("sources.{name}.{source}"))).collect();
        (captions, options.iter().position(|option| Some(option) == chosen))
    }

    pub fn step(&self, def: &mut WiredDefinition, forward: bool) {
        let index = self.index(self.target);
        let options = allowed(def, self.target, index).to_vec();
        let Some(slot) = chosen(def, self.target, index).filter(|_| !options.is_empty()) else { return };
        let next = match options.iter().position(|o| o == slot) {
            None => 0,
            Some(i) if forward => (i + 1) % options.len(),
            Some(i) => (i + options.len() - 1) % options.len(),
        };
        *slot = options[next];
    }

    pub fn refresh(&mut self, def: &mut WiredDefinition, picks: Picks) {
        let name = sources::type_name(self.target);
        if self.target != FURNI && self.target != USERS {
            self.view = Some(SourceView { caption: Caption::params(format!("sources.{name}")), fixed: true, dual: picks.dual, pick: None });
            return;
        }
        let limit = def.furni_limit;
        let source = chosen(def, self.target, self.index(self.target)).map_or(0, |s| *s);
        let mut caption = Caption::params(format!("sources.{name}.{source}"));
        let picked = match source {
            FURNI_SOURCE_FURNI_PICKS_1 | FURNI_SOURCE_SNAPSHOT => Some((PickSlot::First, picks.first)),
            FURNI_SOURCE_FURNI_PICKS_2 => Some((PickSlot::Second, picks.second)),
            _ => None,
        }
        .filter(|_| self.target == FURNI);
        if let Some((_, count)) = picked.filter(|_| picks.counted) {
            caption = Caption::Joined(vec![caption, Caption::Raw(format!("[{count}/{limit}]"))]);
        }
        self.view = Some(SourceView { caption, fixed: false, dual: picks.dual, pick: picked.map(|(slot, _)| slot).filter(|_| picks.dual) });
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{InputSources, Specifics};

    use super::*;
    use crate::modules::game_wired::sources::GLOBAL;

    const PICKS: Picks = Picks { first: 2, second: 0, counted: true, dual: false };

    fn def() -> WiredDefinition {
        let mut def = super::super::elements::test_definition(41, Vec::new(), "", Specifics::Action { delay_in_pulses: 0 });
        def.advanced_mode = true;
        def.input_sources = InputSources {
            allowed_furni: vec![vec![0], vec![0, 100, 200]],
            allowed_users: vec![vec![0], vec![0, 200]],
            default_furni: vec![0, 0],
            default_users: vec![0, 0],
        };
        def.furni_sources = vec![0, 100];
        def.user_sources = vec![0, 200];
        def
    }

    #[test]
    fn arrows_cycle_the_allowed_sources_of_the_current_target() {
        let (mut def, mut source) = (def(), MergedSource::new(1, 1));
        source.start(FURNI);
        source.step(&mut def, true);
        assert_eq!(def.furni_sources, vec![0, 200]);
        source.step(&mut def, true);
        source.step(&mut def, false);
        assert_eq!(def.furni_sources, vec![0, 200]);
        assert_eq!(def.user_sources, vec![0, 200]);
        source.start(GLOBAL);
        source.step(&mut def, true);
        assert_eq!(def.furni_sources, vec![0, 200]);
    }

    #[test]
    fn a_new_target_takes_its_first_source_and_returning_restores_the_last() {
        let (mut def, mut source) = (def(), MergedSource::new(1, 1));
        source.start(FURNI);
        source.retarget(&mut def, USERS);
        assert_eq!(def.user_sources, vec![0, 0]);
        source.retarget(&mut def, FURNI);
        assert_eq!(def.furni_sources, vec![0, 100]);
    }

    #[test]
    fn two_furni_lists_offer_the_button_of_the_chosen_one() {
        let (mut def, mut source) = (def(), MergedSource::new(1, 1));
        source.start(FURNI);
        source.refresh(&mut def, Picks { dual: true, ..PICKS });
        assert_eq!(source.view.as_ref().and_then(|v| v.pick), Some(PickSlot::First));
        def.furni_sources[1] = FURNI_SOURCE_FURNI_PICKS_2;
        source.refresh(&mut def, Picks { dual: true, ..PICKS });
        assert_eq!(source.view.as_ref().and_then(|v| v.pick), Some(PickSlot::Second));
        source.retarget(&mut def, USERS);
        source.refresh(&mut def, Picks { dual: true, ..PICKS });
        assert_eq!(source.view.as_ref().and_then(|v| v.pick), None);
    }

    #[test]
    fn a_source_without_furni_side_ignores_furni_changes() {
        let (mut def, mut source) = (def(), MergedSource::pair(None, Some(1)));
        source.start(USERS);
        assert!(source.uses_non_default(&def));
        source.step(&mut def, true);
        assert_eq!((def.furni_sources.clone(), def.user_sources.clone()), (vec![0, 100], vec![0, 0]));
        assert!(!source.uses_non_default(&def));
        source.start(FURNI);
        source.step(&mut def, true);
        assert_eq!(def.furni_sources, vec![0, 100]);
    }

    #[test]
    fn the_caption_counts_picks_and_fixes_global_variables() {
        let (mut def, mut source) = (def(), MergedSource::new(1, 1));
        source.start(FURNI);
        source.refresh(&mut def, PICKS);
        let picked = Caption::Joined(vec![Caption::params("sources.furni.100"), Caption::Raw(format!("[2/{}]", def.furni_limit))]);
        assert_eq!(source.view, Some(SourceView { caption: picked, fixed: false, dual: false, pick: None }));
        source.retarget(&mut def, GLOBAL);
        source.refresh(&mut def, PICKS);
        assert_eq!(source.view, Some(SourceView { caption: Caption::params("sources.global"), fixed: true, dual: false, pick: None }));
    }
}
