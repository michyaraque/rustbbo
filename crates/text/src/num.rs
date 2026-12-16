pub(crate) fn fr(x: f64) -> f64 {
    x as f32 as f64
}

pub(crate) fn round_ties_even(x: f64) -> f64 {
    let floor = x.floor();
    let frac = x - floor;
    if frac < 0.5 {
        floor
    } else if frac > 0.5 || floor % 2.0 != 0.0 {
        floor + 1.0
    } else {
        floor
    }
}

pub(crate) fn round_rational_ties_even(numerator: i64, denominator: i64) -> i64 {
    let quotient = numerator.div_euclid(denominator);
    let twice = (numerator - quotient * denominator) * 2 - denominator;
    if twice < 0 || (twice == 0 && quotient % 2 == 0) { quotient } else { quotient + 1 }
}

pub(crate) fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

pub(crate) fn round_quarter(x: f64) -> f64 {
    js_round(x * 4.0) / 4.0
}

pub(crate) fn floor_twips(x: f64) -> f64 {
    (x * 20.0).floor() / 20.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_go_to_even() {
        assert_eq!(round_ties_even(2.5), 2.0);
        assert_eq!(round_ties_even(3.5), 4.0);
        assert_eq!(round_ties_even(-2.5), -2.0);
        assert_eq!(round_ties_even(2.4), 2.0);
        assert_eq!(round_rational_ties_even(20, 8), 2);
        assert_eq!(round_rational_ties_even(28, 8), 4);
        assert_eq!(round_rational_ties_even(21, 8), 3);
    }

    #[test]
    fn js_round_goes_up_on_ties() {
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(round_quarter(1.125), 1.25);
    }
}
