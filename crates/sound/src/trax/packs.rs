pub const SAMPLES_PER_PACK: i32 = 9;
pub const NUMBERED_PACKS: i32 = 72;
const SPECIAL_PACKS: [(i32, i32); 2] = [(80, 737), (81, 746)];

pub fn packs() -> Vec<i32> {
    SPECIAL_PACKS.iter().map(|&(pack, _)| pack).chain(1..=NUMBERED_PACKS).collect()
}

pub fn sample(pack: i32, index: i32) -> i32 {
    if !(1..=SAMPLES_PER_PACK).contains(&index) {
        return 0;
    }
    if (1..=NUMBERED_PACKS).contains(&pack) {
        return (pack - 1) * SAMPLES_PER_PACK + index;
    }
    SPECIAL_PACKS.iter().find(|&&(p, _)| p == pack).map_or(0, |&(_, first)| first + index - 1)
}

pub fn is_sample(id: i32) -> bool {
    (1..=NUMBERED_PACKS * SAMPLES_PER_PACK).contains(&id) || SPECIAL_PACKS.iter().any(|&(_, first)| (first..first + SAMPLES_PER_PACK).contains(&id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_map_their_samples_like_the_reference() {
        assert_eq!(packs()[..3], [80, 81, 1]);
        assert_eq!(packs().len(), 74);
        assert_eq!(sample(1, 1), 1);
        assert_eq!(sample(72, 9), 648);
        assert_eq!(sample(80, 2), 738);
        assert_eq!(sample(5, 10), 0);
        assert!(is_sample(746) && is_sample(754) && !is_sample(755) && !is_sample(700));
    }
}
