use proto::messages::RaidProtectionRules;

pub const SENSITIVITIES: [i32; 3] = [0, 1, 2];
pub const ACTIONS: [i32; 2] = [KICK, BAN];
pub const BAN_SECONDS: [i32; 10] = [300, 900, 1800, 3600, 10_800, 21_600, 43_200, 86_400, 259_200, 604_800];
pub const GUARD_SECONDS: [i32; 5] = [300, 900, 1800, 3600, 10_800];
pub const KICK: i32 = 0;
const BAN: i32 = 1;

pub fn is_valid(rules: &RaidProtectionRules) -> bool {
    SENSITIVITIES.contains(&rules.detection_sensitivity)
        && ACTIONS.contains(&rules.action)
        && BAN_SECONDS.contains(&rules.ban_seconds)
        && GUARD_SECONDS.contains(&rules.guard_seconds)
        && SENSITIVITIES.contains(&rules.guard_sensitivity)
}

pub fn index_of(values: &[i32], value: i32) -> Option<usize> {
    values.iter().position(|known| *known == value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_offered_values_are_saved() {
        let rules = RaidProtectionRules {
            enabled: true,
            detection_sensitivity: 1,
            action: BAN,
            ban_seconds: 3600,
            guard_enabled: true,
            guard_seconds: 900,
            guard_sensitivity: 2,
        };
        assert!(is_valid(&rules));
        assert!(!is_valid(&RaidProtectionRules { guard_seconds: 21_600, ..rules }));
        assert!(!is_valid(&RaidProtectionRules { detection_sensitivity: 3, ..rules }));
        assert_eq!((index_of(&BAN_SECONDS, 1800), index_of(&BAN_SECONDS, 1)), (Some(2), None));
    }
}
