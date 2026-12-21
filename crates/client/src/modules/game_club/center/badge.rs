use proto::messages::BadgesFragment;

const CLUB_BADGES: [&str; 10] = ["ACH_VipHC1", "ACH_VipHC2", "ACH_VipHC3", "ACH_VipHC4", "ACH_VipHC5", "HC1", "HC2", "HC3", "HC4", "HC5"];

#[derive(Debug, Default)]
pub struct ClubBadge {
    fragments: Vec<(i32, Vec<String>)>,
    code: Option<&'static str>,
}

fn club_badge(owned: &[String]) -> Option<&'static str> {
    CLUB_BADGES.into_iter().rfind(|badge| owned.iter().any(|code| code == badge))
}

impl ClubBadge {
    pub fn code(&self) -> Option<&'static str> {
        self.code
    }

    pub fn receive(&mut self, fragment: BadgesFragment) {
        self.fragments.retain(|(index, _)| *index != fragment.index);
        self.fragments.push((fragment.index, fragment.badges.into_iter().map(|b| b.code).collect()));
        if usize::try_from(fragment.total).is_ok_and(|total| self.fragments.len() < total) {
            return;
        }
        let owned: Vec<String> = self.fragments.drain(..).flat_map(|(_, codes)| codes).collect();
        self.code = club_badge(&owned);
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::Badge;

    use super::*;

    fn fragment(total: i32, index: i32, codes: &[&str]) -> BadgesFragment {
        let badges = codes.iter().map(|&code| Badge { id: 1, code: code.into(), owner_count: 0, rarity: 0 }).collect();
        BadgesFragment { total, index, badges }
    }

    #[test]
    fn the_last_listed_club_badge_wins() {
        let mut badge = ClubBadge::default();
        badge.receive(fragment(1, 0, &["HC1", "ACH_VipHC4", "TEST"]));
        assert_eq!(badge.code(), Some("HC1"));
        badge.receive(fragment(1, 0, &["ACH_VipHC4", "ACH_VipHC2"]));
        assert_eq!(badge.code(), Some("ACH_VipHC4"));
        badge.receive(fragment(1, 0, &["TEST"]));
        assert_eq!(badge.code(), None);
    }

    #[test]
    fn fragments_are_joined_before_the_badge_is_chosen() {
        let mut badge = ClubBadge::default();
        badge.receive(fragment(2, 1, &["HC3"]));
        assert_eq!(badge.code(), None);
        badge.receive(fragment(2, 0, &["ACH_VipHC1"]));
        assert_eq!(badge.code(), Some("HC3"));
    }
}
