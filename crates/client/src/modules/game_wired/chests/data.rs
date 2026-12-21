use assets::gamedata::Variables;
use proto::messages::StuffValues;

pub const LOCKED: &str = "locked";
pub const AUTO_LOCK: &str = "auto_lock";
pub const CAPACITY: &str = "capacity";
pub const NAME: &str = "chest_name";
pub const DESCRIPTION: &str = "chest_desc";
pub const EVERYONE_CAN_OPEN: &str = "everyone_can_open";
pub const EVERYONE_CAN_DONATE: &str = "everyone_can_donate";
pub const STATE_MODE: &str = "state_control_mode";
pub const WIRED_ENABLED: &str = "is_wired_enabled";
pub const NOTIFY_MODE: &str = "notify_mode";
pub const PREVIEW_MODE: &str = "preview_mode";
pub const PREVIEW_AMOUNT: &str = "preview_amount";
const CAPACITY_LEVEL: &str = "capacity_level";
const STARTER_INFIX: &str = "wired.chests_starter_infix";
const UPGRADE_CREDITS: &str = "wired.chests.upgrade_cost_credits";
const UPGRADE_DIAMONDS: &str = "wired.chests.upgrade_cost_diamonds";
const UNKNOWN_COST: i32 = 999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChestKind {
    Furni,
    Coins,
}

impl ChestKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Furni => "wiredchests.furni_chest",
            Self::Coins => "wiredchests.coin_chest",
        }
    }

    fn property(self, name: &str) -> String {
        let kind = match self {
            Self::Furni => "furni",
            Self::Coins => "coins",
        };
        format!("wired.{kind}_chest.{name}")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ChestStuff<'a>(pub &'a StuffValues);

impl<'a> ChestStuff<'a> {
    pub fn text(self, key: &str) -> &'a str {
        self.0.get(key).unwrap_or_default()
    }

    pub fn on(self, key: &str) -> bool {
        self.0.get(key) == Some("1")
    }

    pub fn not_off(self, key: &str) -> bool {
        self.0.get(key) != Some("0")
    }

    pub fn number(self, key: &str) -> i32 {
        self.text(key).trim().parse().unwrap_or(0)
    }

    pub fn level(self) -> i32 {
        self.number(CAPACITY_LEVEL)
    }
}

fn integer(variables: &Variables, key: &str, default: i32) -> i32 {
    variables.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

pub fn starter(variables: &Variables, class: &str) -> bool {
    variables.get(STARTER_INFIX).is_some_and(|infix| !infix.is_empty() && class.contains(&*infix))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    pub initial: i32,
    pub upgrade: i32,
    pub max_upgrades: i32,
    pub starter: i32,
}

impl Capacity {
    pub fn of(variables: &Variables, kind: ChestKind) -> Self {
        let get = |name: &str| integer(variables, &kind.property(name), 0);
        Self {
            initial: get("initial_capacity"),
            upgrade: get("upgrade_capacity"),
            max_upgrades: get("max_upgrades"),
            starter: get("starter_capacity"),
        }
    }

    pub fn at(self, level: i32) -> i32 {
        self.initial + self.upgrade * level
    }

    pub fn choices(self, level: i32) -> i32 {
        (self.max_upgrades - level).max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeCost {
    pub credits: i32,
    pub diamonds: i32,
}

impl UpgradeCost {
    pub fn of(variables: &Variables) -> Self {
        Self { credits: integer(variables, UPGRADE_CREDITS, UNKNOWN_COST), diamonds: integer(variables, UPGRADE_DIAMONDS, UNKNOWN_COST) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_lock_counts_as_locked() {
        let values = StuffValues::Map(vec![("auto_lock".into(), "0".into()), ("capacity_level".into(), "2".into())]);
        let stuff = ChestStuff(&values);
        assert!(stuff.not_off(LOCKED) && !stuff.not_off(AUTO_LOCK));
        assert_eq!((stuff.level(), stuff.number(CAPACITY)), (2, 0));
    }

    #[test]
    fn capacity_grows_by_level_and_offers_what_is_left() {
        let capacity = Capacity { initial: 100, upgrade: 50, max_upgrades: 4, starter: 20 };
        assert_eq!((capacity.at(0), capacity.at(3)), (100, 250));
        assert_eq!((capacity.choices(0), capacity.choices(3), capacity.choices(4)), (4, 1, 1));
    }
}
