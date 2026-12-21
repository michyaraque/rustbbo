use proto::messages::{FURNI_SOURCE_FURNI_PICKS_1, FURNI_SOURCE_FURNI_PICKS_2, FURNI_SOURCE_SNAPSHOT, WiredDefinition};

use super::form::Caption;
use super::sources::{self, FURNI, USERS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceView {
    pub caption: Caption,
    pub fixed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedSource {
    furni: usize,
    users: usize,
    target: i32,
    remembered: [Option<i32>; 2],
    pub view: Option<SourceView>,
}

#[derive(Debug, Clone, Copy)]
pub struct Picks {
    pub first: usize,
    pub second: usize,
    pub counted: bool,
}

pub fn has_advanced_sources(def: &WiredDefinition) -> bool {
    def.advanced_mode && !(def.input_sources.allowed_furni.is_empty() && def.input_sources.allowed_users.is_empty())
}

fn allowed(def: &WiredDefinition, kind: i32, index: usize) -> &[i32] {
    let lists = match kind {
        FURNI => &def.input_sources.allowed_furni,
        USERS => &def.input_sources.allowed_users,
        _ => return &[],
    };
    lists.get(index).map_or(&[], Vec::as_slice)
}

fn chosen(def: &mut WiredDefinition, kind: i32, index: usize) -> Option<&mut i32> {
    match kind {
        FURNI => def.furni_sources.get_mut(index),
        USERS => def.user_sources.get_mut(index),
        _ => None,
    }
}

impl MergedSource {
    pub fn new(furni: usize, users: usize) -> Self {
        Self { furni, users, target: FURNI, remembered: [None; 2], view: None }
    }

    pub fn start(&mut self, target: i32) {
        self.target = target;
        self.remembered = [None; 2];
    }

    fn index(&self, kind: i32) -> usize {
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
            self.view = Some(SourceView { caption: Caption::params(format!("sources.{name}")), fixed: true });
            return;
        }
        let limit = def.furni_limit;
        let source = chosen(def, self.target, self.index(self.target)).map_or(0, |s| *s);
        let mut caption = Caption::params(format!("sources.{name}.{source}"));
        let count = match source {
            FURNI_SOURCE_FURNI_PICKS_1 | FURNI_SOURCE_SNAPSHOT => Some(picks.first),
            FURNI_SOURCE_FURNI_PICKS_2 => Some(picks.second),
            _ => None,
        };
        if let Some(count) = count.filter(|_| self.target == FURNI && picks.counted) {
            caption = Caption::Joined(vec![caption, Caption::Raw(format!("[{count}/{limit}]"))]);
        }
        self.view = Some(SourceView { caption, fixed: false });
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{InputSources, Specifics};

    use super::*;
    use crate::modules::game_wired::sources::GLOBAL;

    const PICKS: Picks = Picks { first: 2, second: 0, counted: true };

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
    fn the_caption_counts_picks_and_fixes_global_variables() {
        let (mut def, mut source) = (def(), MergedSource::new(1, 1));
        source.start(FURNI);
        source.refresh(&mut def, PICKS);
        let picked = Caption::Joined(vec![Caption::params("sources.furni.100"), Caption::Raw(format!("[2/{}]", def.furni_limit))]);
        assert_eq!(source.view, Some(SourceView { caption: picked, fixed: false }));
        source.retarget(&mut def, GLOBAL);
        source.refresh(&mut def, PICKS);
        assert_eq!(source.view, Some(SourceView { caption: Caption::params("sources.global"), fixed: true }));
    }
}
