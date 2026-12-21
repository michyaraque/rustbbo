#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Easing {
    Linear,
    EaseIn,
    #[default]
    EaseOut,
    EaseInOut,
}

impl Easing {
    pub fn apply(self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::EaseIn => t.powi(3),
            Self::EaseOut => ease_out_cubic(t),
            Self::EaseInOut if t < 0.5 => 0.5 * Self::EaseIn.apply(t * 2.0),
            Self::EaseInOut => 0.5 * Self::EaseOut.apply((t - 0.5) * 2.0) + 0.5,
        }
    }
}

pub fn lerp(from: f64, to: f64, t: f64) -> f64 {
    from + (to - from) * t
}

pub fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub fn ease_out_bounce(t: f64) -> f64 {
    let k = 7.5625;
    if t < 0.364 {
        k * t * t
    } else if t < 0.727 {
        let t = t - 0.545;
        k * t * t + 0.75
    } else if t < 0.909 {
        let t = t - 0.9091;
        k * t * t + 0.9375
    } else {
        let t = t - 0.955;
        k * t * t + 0.984_375
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        assert_eq!((ease_out_cubic(0.0), ease_out_cubic(1.0), ease_out_cubic(2.0)), (0.0, 1.0, 1.0));
        assert_eq!(ease_out_cubic(0.5), 0.875);
        assert_eq!(lerp(10.0, 20.0, 0.25), 12.5);
        assert!(ease_out_bounce(1.0) > 0.99 && ease_out_bounce(0.0) == 0.0);
    }

    #[test]
    fn named_easings_follow_their_half_curves() {
        for easing in [Easing::Linear, Easing::EaseIn, Easing::EaseOut, Easing::EaseInOut] {
            assert_eq!((easing.apply(0.0), easing.apply(1.0)), (0.0, 1.0), "{easing:?}");
        }
        assert_eq!(Easing::EaseIn.apply(0.5), 0.125);
        assert_eq!((Easing::EaseInOut.apply(0.25), Easing::EaseInOut.apply(0.5)), (0.0625, 0.5));
    }
}
