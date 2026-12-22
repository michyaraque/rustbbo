use assets::gamedata::Variables;

const DEFAULT_CAMPAIGN: &str = "questing.defaultCampaign";
const DELAY: &str = "questing.startQuestDelayInSeconds";
const DEFAULT_DELAY: f64 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desk {
    Clear,
    Covered,
}

#[derive(Debug, Default)]
pub struct FirstCampaign {
    left: Option<f64>,
}

pub fn campaign(variables: &Variables) -> Option<String> {
    variables.get(DEFAULT_CAMPAIGN).filter(|campaign| !campaign.is_empty())
}

fn delay(variables: &Variables) -> f64 {
    variables.get(DELAY).and_then(|delay| delay.trim().parse().ok()).unwrap_or(DEFAULT_DELAY)
}

impl FirstCampaign {
    pub fn newcomer_entered(&mut self, variables: &Variables) {
        if campaign(variables).is_some() {
            self.left.get_or_insert(delay(variables));
        }
    }

    pub fn quest_received(&mut self, chain: &str, variables: &Variables) {
        if self.left.is_some() && campaign(variables).as_deref() == Some(chain) {
            self.left = None;
        }
    }

    pub fn is_waiting(&self) -> bool {
        self.left.is_some()
    }

    pub fn due(&mut self, seconds: f64, desk: Desk, variables: &Variables) -> Option<String> {
        let left = self.left.as_mut()?;
        *left -= seconds;
        if *left > 0.0 {
            return None;
        }
        if desk == Desk::Covered {
            *left = delay(variables);
            return None;
        }
        self.left = None;
        campaign(variables)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables() -> Variables {
        Variables::parse("questing.defaultCampaign=first_steps\nquesting.startQuestDelayInSeconds=10")
    }

    #[test]
    fn the_campaign_starts_once_after_its_delay_with_no_window_open() {
        let (mut first, variables) = (FirstCampaign::default(), variables());
        first.newcomer_entered(&variables);
        assert_eq!(first.due(6.0, Desk::Clear, &variables), None);
        first.newcomer_entered(&variables);
        assert_eq!(first.due(5.0, Desk::Covered, &variables), None);
        assert_eq!(first.due(9.0, Desk::Clear, &variables), None);
        assert_eq!(first.due(1.0, Desk::Clear, &variables).as_deref(), Some("first_steps"));
        assert_eq!(first.due(60.0, Desk::Clear, &variables), None);
    }

    #[test]
    fn a_quest_of_the_campaign_cancels_the_start() {
        let (mut first, variables) = (FirstCampaign::default(), variables());
        first.newcomer_entered(&variables);
        first.quest_received("another", &variables);
        assert!(first.is_waiting());
        first.quest_received("first_steps", &variables);
        assert!(!first.is_waiting());
        first.newcomer_entered(&Variables::default());
        assert!(!first.is_waiting());
    }
}
