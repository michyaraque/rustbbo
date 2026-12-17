use proto::messages::{HotLook, NftWardrobeItem, OutfitData};

use super::figure::Gender;

pub const SLOTS_PER_COLUMN: usize = 7;
const CLUB_SLOTS: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub id: i32,
    pub figure: Option<String>,
    pub gender: Option<String>,
    pub enabled: bool,
    pub buttons: Option<(bool, bool)>,
}

impl Slot {
    fn new(id: i32, enabled: bool) -> Self {
        let mut slot = Self { id, figure: None, gender: None, enabled, buttons: None };
        slot.refresh();
        slot
    }

    pub fn shows_figure(&self) -> bool {
        self.figure.is_some() && self.enabled
    }

    pub fn gender(&self) -> Gender {
        Gender::or_male(self.gender.as_deref().unwrap_or_default())
    }

    fn refresh(&mut self) {
        if self.shows_figure() {
            self.buttons = Some((self.enabled, self.enabled && self.figure.is_some()));
        }
    }

    pub fn update(&mut self, figure: Option<String>, gender: Option<String>, enabled: bool) {
        self.figure = figure;
        self.gender = gender;
        self.enabled = enabled;
        self.refresh();
    }

    pub fn store(&mut self, figure: String, gender: Gender) {
        self.figure = Some(figure);
        self.gender = Some(gender.code().to_string());
        self.refresh();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Membership {
    pub club: bool,
    pub vip: bool,
}

impl Membership {
    pub fn slot_enabled(self, id: i32) -> bool {
        if id <= CLUB_SLOTS { self.club } else { self.vip }
    }
}

#[derive(Debug, Default)]
pub struct Wardrobe {
    initialized: bool,
    pub slots: Vec<Slot>,
}

impl Wardrobe {
    pub fn initialized(&self) -> bool {
        self.initialized
    }

    pub fn init(&mut self, count: i32, membership: Membership) {
        self.slots = (1..=count).map(|id| Slot::new(id, membership.slot_enabled(id))).collect();
        self.initialized = true;
    }

    pub fn reset(&mut self) {
        self.initialized = false;
    }

    pub fn columns(&self) -> usize {
        self.slots.len().div_ceil(SLOTS_PER_COLUMN)
    }

    pub fn update_slots(&mut self, outfits: &[OutfitData], membership: Membership) -> bool {
        if !self.initialized {
            return false;
        }
        for outfit in outfits {
            if let Some(slot) = self.slots.iter_mut().find(|s| s.id == outfit.slot) {
                let enabled = membership.slot_enabled(slot.id);
                slot.update(Some(outfit.figure.clone()), Some(outfit.gender.clone()), enabled);
            }
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub figure: String,
    pub gender: Gender,
}

#[derive(Debug, Default)]
pub struct HotLooks {
    male: Vec<Look>,
    female: Vec<Look>,
    pub shown: Vec<Look>,
}

impl HotLooks {
    pub fn receive(&mut self, looks: &[HotLook]) {
        self.male.clear();
        self.female.clear();
        for look in looks {
            let Some(gender) = Gender::from_code(&look.gender.to_uppercase()) else { continue };
            let list = match gender {
                Gender::Male => &mut self.male,
                Gender::Female => &mut self.female,
            };
            list.push(Look { figure: look.figure.clone(), gender });
        }
    }

    pub fn show(&mut self, gender: Gender) {
        self.shown = match gender {
            Gender::Male => self.male.clone(),
            Gender::Female => self.female.clone(),
        };
    }
}

pub const COLLECTION_AVATAR: &str = "habbo:avatar";
pub const COLLECTION_CLOTHES: &str = "habbo:clothes";
pub const COLLECTION_GENESIS: &str = "habbo:avatar_genesis";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutfitColors {
    pub background: u32,
    pub active_background: u32,
    pub gradient: Option<(u32, u32)>,
}

pub fn collection_colors(contract: &str) -> OutfitColors {
    match contract {
        COLLECTION_AVATAR => OutfitColors { background: 0xFFFF6800, active_background: 0xFFFF8823, gradient: None },
        COLLECTION_CLOTHES => OutfitColors { background: 0xFFA09AB3, active_background: 0xFFB3ADC5, gradient: None },
        COLLECTION_GENESIS => {
            OutfitColors { background: 0xFF1D97A7, active_background: 0xFF3CA9B9, gradient: Some((0xFF9430B3, 0xFFA84BC3)) }
        }
        _ => OutfitColors { background: 0xFFFFFFFF, active_background: 0xFFFFFFFF, gradient: None },
    }
}

pub fn collection_name_key(contract: &str) -> Option<&'static str> {
    match contract {
        COLLECTION_AVATAR => Some("wardrobe.token.avatar.name"),
        COLLECTION_CLOTHES => Some("wardrobe.token.clothing.name"),
        COLLECTION_GENESIS => Some("wardrobe.token.crafted_avatar.name"),
        _ => None,
    }
}

pub fn collection_text_color(contract: &str) -> u32 {
    match contract {
        COLLECTION_AVATAR => 0xFFFF8823,
        COLLECTION_CLOTHES => 0xFFB3ADC5,
        COLLECTION_GENESIS => 0xFF1ACAE1,
        _ => 0xFFFFFFFF,
    }
}

#[derive(Debug, Default)]
pub struct Nfts {
    pub items: Vec<NftWardrobeItem>,
    pub selected: Option<usize>,
    pub current_token: Option<String>,
    pub fallback: Option<(String, String)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_follow_club_and_vip_membership() {
        let mut wardrobe = Wardrobe::default();
        assert!(!wardrobe.update_slots(&[], Membership::default()));
        wardrobe.init(14, Membership { club: true, vip: false });
        assert_eq!(wardrobe.columns(), 2);
        assert!(wardrobe.slots[4].enabled && !wardrobe.slots[5].enabled);
        assert_eq!(wardrobe.slots[0].buttons, None);
        let outfits = [
            OutfitData { slot: 2, figure: "hd-180-1".into(), gender: "F".into() },
            OutfitData { slot: 9, figure: "hd-190-1".into(), gender: "M".into() },
        ];
        assert!(wardrobe.update_slots(&outfits, Membership { club: true, vip: false }));
        assert_eq!(wardrobe.slots[1].buttons, Some((true, true)));
        assert_eq!(wardrobe.slots[1].gender(), Gender::Female);
        assert!(!wardrobe.slots[8].shows_figure());
        assert_eq!(wardrobe.slots[8].buttons, None);
        wardrobe.reset();
        assert!(!wardrobe.update_slots(&outfits, Membership::default()));
    }

    #[test]
    fn hot_looks_keep_only_known_genders() {
        let mut looks = HotLooks::default();
        looks.receive(&[
            HotLook { gender: "m".into(), figure: "hd-1".into() },
            HotLook { gender: "F".into(), figure: "hd-2".into() },
            HotLook { gender: "u".into(), figure: "hd-3".into() },
        ]);
        looks.show(Gender::Male);
        assert_eq!(looks.shown.len(), 1);
        looks.show(Gender::Female);
        assert_eq!(looks.shown, vec![Look { figure: "hd-2".into(), gender: Gender::Female }]);
    }

    #[test]
    fn collections_have_their_reference_colours() {
        assert_eq!(collection_colors(COLLECTION_AVATAR).background, 4294928384);
        assert_eq!(collection_colors(COLLECTION_CLOTHES).active_background, 4289965509);
        assert_eq!(collection_colors(COLLECTION_GENESIS).gradient, Some((4287901875, 4289219523)));
        assert_eq!(collection_text_color(COLLECTION_GENESIS), 4279945953);
        assert_eq!(collection_name_key("other"), None);
    }
}
