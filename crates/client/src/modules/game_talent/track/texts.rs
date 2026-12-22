use assets::gamedata::Variables;

use crate::content::localization::fill;
use crate::session::badges::{PointLimits, roman, split_level};

pub struct Texts<'a> {
    pub texts: &'a Variables,
    pub limits: &'a PointLimits,
}

impl Texts<'_> {
    pub fn get(&self, key: &str) -> String {
        self.texts.get(key).unwrap_or_default()
    }

    pub fn achievement_name(&self, code: &str) -> String {
        let (base, level) = split_level(code);
        let keys =
            [format!("badge_name_al_{code}"), format!("badge_name_al_{base}"), format!("badge_name_{code}"), format!("badge_name_{base}")];
        let name = keys.iter().filter_map(|key| self.texts.get(key)).find(|name| !name.is_empty()).unwrap_or_default();
        fill(&name, "roman", roman(level))
    }

    pub fn instruction(&self, code: &str) -> String {
        let limit = self.limits.of(code);
        fill(&self.get(&format!("badge_instruction_{}", split_level(code).0)), "limit", &limit.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achievements_are_named_by_level_or_by_base() {
        let texts = Variables::parse(
            "badge_name_al_ACH_Test=Tester %roman%\nbadge_name_ACH_Other2=Second\nbadge_instruction_ACH_Test=Do it %limit% times\n",
        );
        let mut limits = PointLimits::default();
        limits.learn(vec![proto::messages::BadgePointLimit { code: "ACH_Test3".into(), limit: 25 }]);
        let texts = Texts { texts: &texts, limits: &limits };
        assert_eq!(texts.achievement_name("ACH_Test3"), "Tester III");
        assert_eq!(texts.achievement_name("ACH_Other2"), "Second");
        assert_eq!(texts.instruction("ACH_Test3"), "Do it 25 times");
        assert_eq!(texts.instruction("ACH_Test1"), "Do it 0 times");
        assert_eq!(texts.instruction("ACH_None1"), "");
    }
}
