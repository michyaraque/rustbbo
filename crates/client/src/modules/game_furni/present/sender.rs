use proto::messages::{StuffData, StuffValues};

const MESSAGE: &str = "MESSAGE";
const PURCHASER_NAME: &str = "PURCHASER_NAME";
const PURCHASER_FIGURE: &str = "PURCHASER_FIGURE";
const TRUSTED_SENDER: &str = "TRUSTED_SENDER";
const TRUE: &str = "true";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trust {
    #[default]
    Untrusted,
    Trusted,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sender {
    pub name: Option<String>,
    pub figure: String,
    pub trust: Trust,
}

impl Sender {
    pub fn of(data: &StuffData) -> Self {
        let value = |key: &str| data.values.get(key);
        Self {
            name: value(PURCHASER_NAME).filter(|name| !name.is_empty()).map(str::to_string),
            figure: value(PURCHASER_FIGURE).unwrap_or_default().to_string(),
            trust: if value(TRUSTED_SENDER) == Some(TRUE) { Trust::Trusted } else { Trust::Untrusted },
        }
    }
}

pub fn message(data: &StuffData) -> String {
    match (data.values.get(MESSAGE), &data.values) {
        (Some(message), _) => message.to_string(),
        (None, StuffValues::Legacy) => data.state.chars().skip(1).collect(),
        (None, _) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> StuffData {
        let pairs = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        StuffData { values: StuffValues::Map(pairs), ..StuffData::default() }
    }

    #[test]
    fn named_senders_come_from_the_present_data() {
        let data = map(&[(MESSAGE, "Enjoy!"), (PURCHASER_NAME, "Alma"), (PURCHASER_FIGURE, "hd-180-1"), (TRUSTED_SENDER, "true")]);
        assert_eq!(message(&data), "Enjoy!");
        assert_eq!(Sender::of(&data), Sender { name: Some("Alma".into()), figure: "hd-180-1".into(), trust: Trust::Trusted });
    }

    #[test]
    fn old_presents_only_carry_their_message() {
        let data = StuffData { state: "!For you".into(), ..StuffData::default() };
        assert_eq!((message(&data).as_str(), Sender::of(&data)), ("For you", Sender::default()));
        assert_eq!(message(&map(&[(PURCHASER_NAME, "")])), "");
        assert_eq!(Sender::of(&map(&[(PURCHASER_NAME, "")])).name, None);
    }
}
