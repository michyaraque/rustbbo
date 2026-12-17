use render::filter::MAX_AFTER;
use render::{ColorMatrix, Filter, InnerGlow};

use crate::host::FurniFilters;

const PICKED_MATRIX: ColorMatrix =
    ColorMatrix([0.25, 0.0, 0.0, 0.0, 115.5, 0.0, 0.25, 0.0, 0.0, 141.0, 0.0, 0.0, 0.25, 0.0, 141.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
const PICKED_GLOW: InnerGlow = InnerGlow { color: 16777215, alpha: 1.0, blur_x: 5.0, blur_y: 5.0, strength: 3.0 };
const ACTIVE_WIRED: ColorMatrix =
    ColorMatrix([0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 40.0, 0.0, 0.0, 1.0, 0.0, 80.0, 0.0, 0.0, 0.0, 0.8, 0.0]);
const DUAL_PICKING_1: ColorMatrix =
    ColorMatrix([1.13, 0.0, 0.0, 0.0, 35.0, 0.0, 1.13, 0.0, 0.0, 35.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
const DUAL_PICKING_2: ColorMatrix =
    ColorMatrix([1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.15, 0.0, 40.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

const PICKED: usize = 1;
const ACTIVE: usize = 2;
const FIRST: usize = 4;
const SECOND: usize = 8;

const fn chain(bits: usize) -> Filter {
    if bits & PICKED == 0 {
        let before = if bits & ACTIVE != 0 { Some(ACTIVE_WIRED) } else { None };
        return Filter { before, glow: None, after: [None; MAX_AFTER] };
    }
    let mut after = [None; MAX_AFTER];
    let mut n = 0;
    if bits & ACTIVE != 0 {
        after[n] = Some(ACTIVE_WIRED);
        n += 1;
    }
    if bits & FIRST != 0 {
        after[n] = Some(DUAL_PICKING_1);
        n += 1;
    }
    if bits & SECOND != 0 {
        after[n] = Some(DUAL_PICKING_2);
    }
    Filter { before: Some(PICKED_MATRIX), glow: Some(PICKED_GLOW), after }
}

static CHAINS: [Filter; 16] = {
    let mut chains = [chain(0); 16];
    let mut i = 0;
    while i < 16 {
        chains[i] = chain(i);
        i += 1;
    }
    chains
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Highlight(usize);

impl Highlight {
    fn filter(self) -> Option<&'static Filter> {
        (self.0 != 0).then(|| &CHAINS[self.0])
    }
}

pub struct Picks<'a> {
    pub active: i32,
    pub first: &'a [i32],
    pub second: &'a [i32],
    pub dual: bool,
}

pub fn highlights(picks: &Picks) -> Vec<(i32, Highlight)> {
    let mut out: Vec<(i32, Highlight)> = vec![(picks.active, Highlight(ACTIVE))];
    let mut mark = |id: i32, bits: usize| match out.iter_mut().find(|(i, _)| *i == id) {
        Some((_, h)) => h.0 |= bits,
        None => out.push((id, Highlight(bits))),
    };
    let (first, second) = if picks.dual { (PICKED | FIRST, PICKED | SECOND) } else { (PICKED, PICKED) };
    for &id in picks.first {
        mark(id, first);
    }
    for &id in picks.second.iter().filter(|_| picks.dual) {
        mark(id, second);
    }
    out
}

pub fn apply(picks: Option<&Picks>, filters: &mut FurniFilters) {
    filters.floor.clear();
    filters.wall.clear();
    for (id, highlight) in picks.map(highlights).unwrap_or_default() {
        let Some(filter) = highlight.filter() else { continue };
        if id < 0 {
            filters.wall.insert(-id, filter);
        } else {
            filters.floor.insert(id, filter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_active_wired_is_tinted_and_picks_glow() {
        let picks = Picks { active: 9, first: &[3, -4], second: &[], dual: false };
        let mut filters = FurniFilters::default();
        apply(Some(&picks), &mut filters);
        let active = filters.floor[&9];
        assert_eq!((active.before, active.glow), (Some(ACTIVE_WIRED), None));
        let picked = filters.floor[&3];
        assert_eq!((picked.before, picked.glow, picked.after[0]), (Some(PICKED_MATRIX), Some(PICKED_GLOW), None));
        assert!(filters.wall.contains_key(&4));
        apply(None, &mut filters);
        assert!(filters.floor.is_empty() && filters.wall.is_empty());
    }

    #[test]
    fn dual_picks_append_their_tint_after_the_active_wired() {
        let picks = Picks { active: 9, first: &[9], second: &[9, 5], dual: true };
        let found = highlights(&picks);
        let own = found.iter().find(|(id, _)| *id == 9).unwrap().1.filter().unwrap();
        assert_eq!(own.after, [Some(ACTIVE_WIRED), Some(DUAL_PICKING_1), Some(DUAL_PICKING_2), None]);
        let other = found.iter().find(|(id, _)| *id == 5).unwrap().1.filter().unwrap();
        assert_eq!(other.after, [Some(DUAL_PICKING_2), None, None, None]);
    }
}
