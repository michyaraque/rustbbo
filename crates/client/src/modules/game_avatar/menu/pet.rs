use proto::messages::{PET_ACCESS_EVERYONE, PetInfo};

use super::own::Button;

pub const DOG: i32 = 0;
pub const CAT: i32 = 1;
pub const TERRIER: i32 = 3;
pub const BEAR: i32 = 4;
pub const PIG: i32 = 5;
pub const HORSE: i32 = 15;
pub const MONSTERPLANT: i32 = 16;
pub const BREED_TRAIN_COMMAND: i32 = 46;
const TREAT_ENERGY_RATIO: f64 = 0.98;
pub const RIDING_CHECKBOX: &str = "toggle_riding_permission_checkbox";
pub const BREEDING_CHECKBOX: &str = "toggle_breeding_permission_checkbox";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    SaddledUp,
    Riding,
    MonsterPlant,
}

pub fn mode(info: &PetInfo, pet_type: i32) -> Mode {
    if pet_type == MONSTERPLANT {
        Mode::MonsterPlant
    } else if info.has_free_saddle && !info.riding {
        Mode::SaddledUp
    } else if info.riding {
        Mode::Riding
    } else {
        Mode::Normal
    }
}

pub fn pet_type(figure: &str) -> i32 {
    figure.split(' ').next().and_then(|t| t.parse().ok()).unwrap_or(-1)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Breeding {
    pub bear: bool,
    pub terrier: bool,
    pub cat: bool,
    pub dog: bool,
    pub pig: bool,
}

impl Breeding {
    fn allows(self, pet_type: i32) -> bool {
        match pet_type {
            BEAR => self.bear,
            TERRIER => self.terrier,
            CAT => self.cat,
            DOG => self.dog,
            PIG => self.pig,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Viewer {
    pub can_pick_up: bool,
    pub shared_riding: bool,
    pub pass_hand_item: bool,
    pub wired_inspect: bool,
    pub breeding: Breeding,
    pub composting: bool,
    pub room_owner: bool,
    pub saddle_on_sale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shown {
    pub buttons: Vec<Button>,
    pub checkboxes: Vec<(&'static str, bool)>,
}

impl Shown {
    fn show(&mut self, name: &'static str, visible: bool, enabled: bool) {
        if visible {
            self.buttons.push(Button { name, enabled, vip: false });
        }
    }

    fn treat(&mut self, info: &PetInfo) {
        let full = info.max_energy > 0 && f64::from(info.energy) / f64::from(info.max_energy) < TREAT_ENERGY_RATIO;
        self.show("treat", true, full);
    }

    fn common(&mut self, viewer: Viewer) {
        self.show("pass_handitem", viewer.pass_hand_item, true);
        self.show("wired_inspect", viewer.wired_inspect, true);
    }
}

pub fn others(mode: Mode, info: &PetInfo, respect_left: i32, viewer: Viewer) -> Shown {
    let mut shown = Shown::default();
    shown.show("pick_up", viewer.can_pick_up, true);
    match mode {
        Mode::Normal => shown.show("respect", respect_left > 0, true),
        Mode::SaddledUp => {
            shown.show("mount", viewer.shared_riding, true);
            shown.show("respect", respect_left > 0, true);
        }
        Mode::Riding => {
            shown.show("dismount", viewer.shared_riding, true);
            shown.show("respect", respect_left > 0, true);
        }
        Mode::MonsterPlant if !info.can_revive => shown.treat(info),
        Mode::MonsterPlant => {}
    }
    shown.common(viewer);
    shown
}

pub fn own(mode: Mode, info: &PetInfo, pet_type: i32, respect_left: i32, viewer: Viewer) -> Shown {
    let mut shown = Shown::default();
    match mode {
        Mode::Normal => {
            shown.show("respect", respect_left > 0, true);
            shown.show("train", true, true);
            shown.show("pick_up", true, true);
            shown.show("buy_saddle", pet_type == HORSE && viewer.saddle_on_sale, true);
            shown.show("breed", viewer.breeding.allows(pet_type), true);
        }
        Mode::SaddledUp => {
            shown.show("mount", true, true);
            if viewer.shared_riding {
                shown.show("toggle_riding_permission", true, true);
                shown.checkboxes.push((RIDING_CHECKBOX, info.access_rights == PET_ACCESS_EVERYONE));
            }
            shown.show("respect", respect_left > 0, true);
            shown.show("train", true, true);
            shown.show("pick_up", true, true);
            shown.show("saddle_off", true, true);
        }
        Mode::Riding => {
            shown.show("dismount", true, true);
            shown.show("respect", respect_left > 0, true);
        }
        Mode::MonsterPlant => {
            shown.show("pick_up", true, true);
            if info.can_revive {
                shown.show("revive", true, true);
                shown.show("compost", viewer.composting && viewer.room_owner, true);
            } else {
                shown.treat(info);
                if info.level == info.max_level && info.can_breed {
                    shown.show("toggle_breeding_permission", true, true);
                    shown.checkboxes.push((BREEDING_CHECKBOX, info.has_breeding_permission));
                    shown.show("breed", true, true);
                }
            }
        }
    }
    shown.common(viewer);
    shown
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Respect,
    Treat,
    PassHandItem,
    WiredInspect,
    Train,
    PickUp,
    Mount,
    Dismount,
    ToggleRiding,
    ToggleBreeding,
    SaddleOff,
    Breed,
    Harvest,
    Revive,
    Compost,
    BuySaddle,
}

pub fn action(button: &str) -> Option<Action> {
    Some(match button {
        "respect" => Action::Respect,
        "treat" => Action::Treat,
        "pass_handitem" => Action::PassHandItem,
        "wired_inspect" => Action::WiredInspect,
        "train" => Action::Train,
        "pick_up" => Action::PickUp,
        "mount" => Action::Mount,
        "dismount" => Action::Dismount,
        "toggle_riding_permission" | RIDING_CHECKBOX => Action::ToggleRiding,
        "toggle_breeding_permission" | BREEDING_CHECKBOX => Action::ToggleBreeding,
        "saddle_off" => Action::SaddleOff,
        "breed" => Action::Breed,
        "harvest" => Action::Harvest,
        "revive" => Action::Revive,
        "compost" => Action::Compost,
        "buy_saddle" => Action::BuySaddle,
        _ => return None,
    })
}

pub fn own_only(action: Action) -> bool {
    matches!(
        action,
        Action::Train
            | Action::ToggleRiding
            | Action::ToggleBreeding
            | Action::SaddleOff
            | Action::Breed
            | Action::Harvest
            | Action::Revive
            | Action::Compost
            | Action::BuySaddle
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(shown: &Shown) -> Vec<(&str, bool)> {
        shown.buttons.iter().map(|b| (b.name, b.enabled)).collect()
    }

    #[test]
    fn the_mode_follows_saddle_riding_and_plants() {
        let saddled = PetInfo { has_free_saddle: true, ..Default::default() };
        assert_eq!(mode(&saddled, 15), Mode::SaddledUp);
        assert_eq!(mode(&PetInfo { riding: true, ..saddled.clone() }, 15), Mode::Riding);
        assert_eq!(mode(&saddled, MONSTERPLANT), Mode::MonsterPlant);
        assert_eq!(mode(&PetInfo::default(), DOG), Mode::Normal);
        assert_eq!(pet_type("16 2 FFFFFF 0"), MONSTERPLANT);
    }

    #[test]
    fn other_pets_offer_respect_and_riding_by_configuration() {
        let viewer = Viewer { shared_riding: true, ..Default::default() };
        let info = PetInfo::default();
        assert_eq!(names(&others(Mode::SaddledUp, &info, 2, viewer)), vec![("mount", true), ("respect", true)]);
        assert_eq!(names(&others(Mode::Normal, &info, 0, Viewer { can_pick_up: true, ..viewer })), vec![("pick_up", true)]);
        let plant = PetInfo { energy: 99, max_energy: 100, ..Default::default() };
        assert_eq!(names(&others(Mode::MonsterPlant, &plant, 3, viewer)), vec![("treat", false)]);
    }

    #[test]
    fn own_pets_get_training_saddle_and_permissions() {
        let viewer = Viewer { shared_riding: true, ..Default::default() };
        let info = PetInfo { access_rights: PET_ACCESS_EVERYONE, ..Default::default() };
        let shown = own(Mode::SaddledUp, &info, 15, 1, viewer);
        let expected = ["mount", "toggle_riding_permission", "respect", "train", "pick_up", "saddle_off"];
        assert_eq!(shown.buttons.iter().map(|b| b.name).collect::<Vec<_>>(), expected);
        assert_eq!(shown.checkboxes, vec![(RIDING_CHECKBOX, true)]);
        let breeding = Viewer { breeding: Breeding { cat: true, ..Default::default() }, ..viewer };
        assert!(own(Mode::Normal, &info, CAT, 0, breeding).buttons.iter().any(|b| b.name == "breed"));
        let shop = Viewer { saddle_on_sale: true, ..viewer };
        let offers_saddle = |pet_type| own(Mode::Normal, &info, pet_type, 0, shop).buttons.iter().any(|b| b.name == "buy_saddle");
        assert!(offers_saddle(HORSE) && !offers_saddle(CAT));
        let plant = PetInfo { level: 7, max_level: 7, can_breed: true, energy: 10, max_energy: 100, ..Default::default() };
        let names: Vec<_> = own(Mode::MonsterPlant, &plant, MONSTERPLANT, 0, viewer).buttons.iter().map(|b| b.name).collect();
        assert_eq!(names, vec!["pick_up", "treat", "toggle_breeding_permission", "breed"]);
    }

    #[test]
    fn checkboxes_toggle_the_same_permission_as_their_buttons() {
        assert_eq!(action(RIDING_CHECKBOX), action("toggle_riding_permission"));
        assert_eq!(action("unknown"), None);
        assert!(own_only(Action::Train) && !own_only(Action::Respect));
    }
}
