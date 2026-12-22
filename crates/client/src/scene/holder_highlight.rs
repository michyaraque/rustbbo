use ahash::AHashSet;
use render::filter::MAX_AFTER;
use render::{ColorMatrix, Filter, InnerGlow};

pub const HOLDER_MATRIX: ColorMatrix =
    ColorMatrix([0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 40.0, 0.0, 0.0, 1.0, 0.0, 80.0, 0.0, 0.0, 0.0, 0.85, 0.0]);
pub const HOLDER_GLOW: InnerGlow = InnerGlow { color: 12318714, alpha: 1.0, blur_x: 4.0, blur_y: 4.0, strength: 4.0 };
pub const HOLDER_FILTER: Filter = Filter { before: Some(HOLDER_MATRIX), glow: Some(HOLDER_GLOW), after: [None; MAX_AFTER] };

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HolderHighlights {
    pub floor: AHashSet<i32>,
    pub wall: AHashSet<i32>,
    pub users: AHashSet<i32>,
}

impl HolderHighlights {
    pub fn is_empty(&self) -> bool {
        self.floor.is_empty() && self.wall.is_empty() && self.users.is_empty()
    }
}

pub fn compose(first: &ColorMatrix, then: &ColorMatrix) -> ColorMatrix {
    let (a, b) = (first.0, then.0);
    let mut out = [0.0f32; 20];
    for row in 0..4 {
        for col in 0..5 {
            let mut v = if col == 4 { b[row * 5 + 4] } else { 0.0 };
            for k in 0..4 {
                v += b[row * 5 + k] * a[k * 5 + col];
            }
            out[row * 5 + col] = v;
        }
    }
    ColorMatrix(out)
}

pub(super) fn chain(f: &Filter) -> Option<ColorMatrix> {
    let mut acc = f.before;
    for m in f.after.iter().flatten() {
        acc = Some(match acc {
            Some(a) => compose(&a, m),
            None => *m,
        });
    }
    acc
}

pub fn after_existing(existing: Option<Filter>) -> Filter {
    match existing {
        None => HOLDER_FILTER,
        Some(e) if e.glow.is_none() => {
            let before = Some(chain(&e).map_or(HOLDER_MATRIX, |m| compose(&m, &HOLDER_MATRIX)));
            Filter { before, glow: Some(HOLDER_GLOW), after: [None; MAX_AFTER] }
        }
        Some(mut e) => {
            if let Some(slot) = e.after.iter_mut().find(|s| s.is_none()) {
                *slot = Some(HOLDER_MATRIX);
            }
            e
        }
    }
}

pub fn before_existing(existing: Option<Filter>) -> Filter {
    match existing {
        None => HOLDER_FILTER,
        Some(e) => {
            let mut out = HOLDER_FILTER;
            let mut n = 0;
            for m in e.before.iter().chain(e.after.iter().flatten()) {
                if n < MAX_AFTER {
                    out.after[n] = Some(*m);
                    n += 1;
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: ColorMatrix =
        ColorMatrix([1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

    #[test]
    fn composing_with_identity_keeps_the_matrix() {
        assert_eq!(compose(&IDENTITY, &HOLDER_MATRIX), HOLDER_MATRIX);
        assert_eq!(compose(&HOLDER_MATRIX, &IDENTITY), HOLDER_MATRIX);
    }

    #[test]
    fn offsets_of_the_first_matrix_pass_through_the_second() {
        let shift = ColorMatrix([1.0, 0.0, 0.0, 0.0, 10.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let both = compose(&shift, &HOLDER_MATRIX);
        assert!((both.0[4] - 9.0).abs() < 1e-5);
        assert!((both.0[14] - 80.0).abs() < 1e-5);
    }

    #[test]
    fn holders_glow_after_existing_tints() {
        assert_eq!(after_existing(None), HOLDER_FILTER);
        let tinted = Filter { before: Some(IDENTITY), glow: None, after: [None; MAX_AFTER] };
        let combined = after_existing(Some(tinted));
        assert_eq!((combined.before, combined.glow), (Some(HOLDER_MATRIX), Some(HOLDER_GLOW)));
        let wired = before_existing(Some(tinted));
        assert_eq!(wired.after[0], Some(IDENTITY));
    }
}
