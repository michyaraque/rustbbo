const CLUB: i32 = 1;

const EMPLOYEE: i32 = 4;

#[derive(Debug, Clone, Default)]
pub struct Me {
    pub id: i32,
    pub name: String,
    pub figure: String,
    pub gender: String,
    pub club_level: i32,
    pub security_level: i32,
    pub ambassador: bool,
    pub motto: String,
    pub real_name: String,
    pub respect_left: i32,
    pub respect_replenishes_left: i32,
    pub max_respect_per_day: i32,
    pub name_change_allowed: bool,
    pub account_safety_locked: bool,
    pub pet_respect_left: i32,
}

impl Me {
    pub fn replenish_respect(&mut self) {
        self.respect_replenishes_left -= 1;
        self.respect_left = self.max_respect_per_day;
    }

    pub fn has_vip(&self) -> bool {
        self.club_level >= 2
    }

    pub fn has_club(&self) -> bool {
        self.club_level >= CLUB
    }

    pub fn is_employee(&self) -> bool {
        self.security_level >= EMPLOYEE
    }
}

const DEFAULT_CHAT_STYLE: i32 = 1;

#[derive(Debug, Clone)]
pub struct ChatStyleState {
    pub preferred: i32,
    pub font_mode: i32,
    pub chosen: Option<i32>,
    pub lent: Option<i32>,
    pub nft: Vec<i32>,
    pub purchasable: Vec<i32>,
}

impl ChatStyleState {
    pub fn current(&self) -> i32 {
        self.lent.or(self.chosen).unwrap_or(self.preferred)
    }
}

impl Default for ChatStyleState {
    fn default() -> Self {
        Self { preferred: DEFAULT_CHAT_STYLE, font_mode: 0, chosen: None, lent: None, nft: Vec::new(), purchasable: Vec::new() }
    }
}
