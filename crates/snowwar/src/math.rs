use crate::tables::SQUARE_ROOTS;

pub(crate) fn fast_square_root(value: i64) -> i64 {
    let root = |shift: u32| {
        let index = (value as i32) >> shift;
        usize::try_from(index).ok().and_then(|index| SQUARE_ROOTS.get(index)).map_or(0, |root| i64::from(*root))
    };
    match value {
        0x4000_0000.. => root(24) << 8,
        0x1000_0000.. => root(22) << 7,
        0x0400_0000.. => root(20) << 6,
        0x0100_0000.. => root(18) << 5,
        0x0040_0000.. => root(16) << 4,
        0x0010_0000.. => root(14) << 3,
        0x0004_0000.. => root(12) << 2,
        0x0001_0000.. => root(10) << 1,
        0x4000.. => root(8),
        0x1000.. => root(6) >> 1,
        0x0400.. => root(4) >> 2,
        0x0100.. => root(2) >> 3,
        0.. => root(0) >> 4,
        _ => -1,
    }
}

pub(crate) fn iterate_seed(seed: i32) -> i32 {
    let mut value = if seed == 0 { -1 } else { seed };
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_roots_stay_close_to_the_real_ones() {
        for value in [0, 1, 200, 255, 256, 1023, 4095, 65_535, 1 << 20, 640_000, 1 << 30, i64::from(i32::MAX)] {
            let error = (fast_square_root(value) as f64 - (value as f64).sqrt()).abs();
            assert!(error <= 1.0 + (value as f64).sqrt() * 0.1, "{value}: {}", fast_square_root(value));
        }
        assert_eq!(fast_square_root(-1), -1);
    }

    #[test]
    fn a_zero_seed_is_replaced() {
        assert_eq!(iterate_seed(0), iterate_seed(-1));
        assert_eq!(iterate_seed(1), 270_369);
    }
}
