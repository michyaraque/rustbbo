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
}
