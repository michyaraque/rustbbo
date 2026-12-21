const RIBBON_VALUES: i32 = 1000;
const MAX_FIREWORKS_PACKET: i32 = 9;
const MAX_FIREWORKS_RIBBON: i32 = 11;

pub fn wrapping(extra: i32) -> (i32, i32) {
    (extra.div_euclid(RIBBON_VALUES), extra % RIBBON_VALUES)
}

pub(super) fn fireworks_wrapping((packet, ribbon): (i32, i32)) -> (i32, i32) {
    (if packet > MAX_FIREWORKS_PACKET { 0 } else { packet }, if ribbon > MAX_FIREWORKS_RIBBON { 0 } else { ribbon })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extra_number_holds_the_box_and_the_ribbon() {
        assert_eq!(wrapping(8010), (8, 10));
        assert_eq!(wrapping(0), (0, 0));
        assert_eq!(fireworks_wrapping((9, 11)), (9, 11));
        assert_eq!(fireworks_wrapping((10, 12)), (0, 0));
    }
}
