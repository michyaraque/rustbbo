use assets::gamedata::Variables;

use crate::host::State;

const PREFIX: &str = "notifications.new_feature";
const ACTIVE: &str = "notifications.new_feature.active";
const CLAIM_LINK: &str = "claim_product/open/";
const NOT_CLAIMED: &str = "not_claimed";
const TRACK_INCOMPLETE: &str = "reward_track_incomplete";
const DEFAULT_COLOR: u32 = 0x68_6661;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Normal,
    Promo,
    Countdown,
}

impl Look {
    fn named(name: &str) -> Option<Self> {
        match name {
            "" | "normal" => Some(Self::Normal),
            "promo" => Some(Self::Promo),
            "countdown" => Some(Self::Countdown),
            _ => None,
        }
    }

    pub fn view(self) -> &'static str {
        match self {
            Self::Normal => "new_feature_notification",
            Self::Promo => "new_feature_notification_promo",
            Self::Countdown => "new_feature_notification_countdown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Claim(String),
    Client(String),
    Web(String),
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    pub key: String,
    pub look: Look,
    pub target: Target,
    pub image: String,
    pub color: u32,
    pub expiry: Option<String>,
    pub count_down_to: Option<String>,
    pub required_track: Option<String>,
    pub opens_until_claimed: Option<String>,
}

fn claimed_product(link: &str) -> Option<String> {
    link.strip_prefix(CLAIM_LINK).filter(|id| !id.is_empty() && !id.contains('/')).map(str::to_owned)
}

fn track(condition: &str) -> Option<String> {
    let mut parts = condition.split(':');
    (parts.next() == Some(TRACK_INCOMPLETE)).then(|| parts.next().map(str::to_owned)).flatten()
}

fn claim(condition: &str) -> Option<String> {
    match condition.split(':').collect::<Vec<_>>()[..] {
        [NOT_CLAIMED, id] if !id.is_empty() => Some(id.to_owned()),
        _ => None,
    }
}

fn color(hex: &str) -> u32 {
    if hex.is_empty() { DEFAULT_COLOR } else { u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or_default() }
}

impl Feature {
    fn read(variables: &Variables, key: &str) -> Option<Self> {
        let value = |part: &str| variables.get(&format!("{PREFIX}.{part}.{key}")).unwrap_or_default();
        let look = Look::named(&value("type"))?;
        let filled = |text: String| (!text.is_empty()).then_some(text);
        let (internal, external) = (value("internal_link"), value("external_link"));
        let target = match claimed_product(&internal) {
            Some(id) => Target::Claim(id),
            None if !internal.is_empty() => Target::Client(internal),
            None if !external.is_empty() => Target::Web(external),
            None => Target::Nothing,
        };
        Some(Self {
            key: key.to_owned(),
            look,
            target,
            image: value("image"),
            color: color(&value("color")),
            expiry: filled(value("expiry")),
            count_down_to: filled(value("count_down_to")).filter(|_| look == Look::Countdown),
            required_track: track(&value("condition")),
            opens_until_claimed: claim(&value("auto_open_condition")),
        })
    }

    pub fn active(variables: &Variables) -> Vec<Self> {
        let keys = variables.get(ACTIVE).unwrap_or_default();
        keys.split(',').filter(|key| !key.is_empty()).filter_map(|key| Self::read(variables, key)).collect()
    }

    pub fn claim(&self) -> Option<&str> {
        match &self.target {
            Target::Claim(id) => Some(id),
            Target::Client(_) | Target::Web(_) | Target::Nothing => None,
        }
    }

    pub fn text(&self, state: &State) -> String {
        let texts = state.boot.as_ref().map(|boot| &boot.gamedata.texts);
        texts.and_then(|texts| texts.get(&format!("{PREFIX}.{}.desc", self.key))).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(lines: &str) -> Vec<Feature> {
        Feature::active(&Variables::parse(lines))
    }

    #[test]
    fn only_the_active_features_are_read() {
        let lines = "notifications.new_feature.active=lamp,,sofa,rug\nnotifications.new_feature.type.sofa=promo\nnotifications.new_feature.type.rug=other\nnotifications.new_feature.color.sofa=#11cfc4";
        let features = read(lines);
        assert_eq!(features.iter().map(|f| (&*f.key, f.look)).collect::<Vec<_>>(), [("lamp", Look::Normal), ("sofa", Look::Promo)]);
        assert_eq!((features[0].color, features[1].color), (0x68_6661, 0x11_cfc4));
        assert!(read("").is_empty());
    }

    #[test]
    fn links_and_conditions_are_told_apart() {
        let with = |lines: &str| read(&format!("notifications.new_feature.active=a\n{lines}")).remove(0);
        assert_eq!(with("notifications.new_feature.internal_link.a=claim_product/open/pet").target, Target::Claim("pet".into()));
        let shop = "notifications.new_feature.internal_link.a=catalog/open\nnotifications.new_feature.external_link.a=https://site.test";
        assert_eq!(with(shop).target, Target::Client("catalog/open".into()));
        assert_eq!(with("notifications.new_feature.external_link.a=https://site.test").target, Target::Web("https://site.test".into()));
        let track = with("notifications.new_feature.condition.a=reward_track_incomplete:spring");
        assert_eq!(track.required_track.as_deref(), Some("spring"));
        assert_eq!(with("notifications.new_feature.condition.a=reward_track_incomplete").required_track, None);
        assert_eq!(with("notifications.new_feature.auto_open_condition.a=not_claimed:pet").opens_until_claimed.as_deref(), Some("pet"));
        assert_eq!(with("notifications.new_feature.auto_open_condition.a=not_claimed:").opens_until_claimed, None);
    }

    #[test]
    fn only_countdowns_wait_for_their_date() {
        let lines = "notifications.new_feature.active=a,b\nnotifications.new_feature.count_down_to.a=2030-01-01 10:00\nnotifications.new_feature.count_down_to.b=2030-01-01 10:00\nnotifications.new_feature.type.b=countdown";
        assert_eq!(read(lines).iter().map(|f| f.count_down_to.is_some()).collect::<Vec<_>>(), [false, true]);
    }
}
