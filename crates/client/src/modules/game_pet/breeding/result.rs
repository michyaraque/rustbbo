use proto::messages::{BredSeed, PetBreedingResult};
use ui::window::Window;

use super::plants::PREVIEW_BACKGROUND;
use crate::host::State;
use crate::modules::game_pet::preview::{Preview, Subject};
use crate::modules::game_pet::{fill, fit};
use crate::windows::dialog::{Dialog, fit_to_content};

const PREVIEW_SIZE: (i32, i32) = (122, 130);
const NO_SEED: i32 = -1;

struct Names {
    list: &'static str,
    preview: &'static str,
    mutation: &'static str,
    buttons: &'static str,
    place: &'static str,
    pick: &'static str,
}

const NAMES: [Names; 2] = [
    Names {
        list: "seed1_itemlist",
        preview: "preview_image",
        mutation: "info_mutate1",
        buttons: "seed1_buttonlist",
        place: "place_button1",
        pick: "pick_button1",
    },
    Names {
        list: "seed2_itemlist",
        preview: "preview_image2",
        mutation: "info_mutate2",
        buttons: "seed2_buttonlist",
        place: "place_button2",
        pick: "pick_button2",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Close,
    Place(usize),
    PickUp(usize),
    ShowSeed(usize),
}

pub struct ResultDialog {
    pub dialog: Dialog,
    pub previews: [Preview; 2],
    seeds: [BredSeed; 2],
    mine: [bool; 2],
    placed: [bool; 2],
    pub placing: Option<i32>,
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().find_map(|name| match name.as_str() {
        "header_button_close" | "close_button" => Some(Answer::Close),
        "place_button1" => Some(Answer::Place(0)),
        "place_button2" => Some(Answer::Place(1)),
        "pick_button1" => Some(Answer::PickUp(0)),
        "pick_button2" => Some(Answer::PickUp(1)),
        "preview_image_region" => Some(Answer::ShowSeed(0)),
        "preview_image_region2" => Some(Answer::ShowSeed(1)),
        _ => None,
    })
}

fn winner_name(seeds: &[BredSeed; 2]) -> &str {
    if seeds[0].user_name.is_empty() { &seeds[1].user_name } else { &seeds[0].user_name }
}

fn show_outcome(window: &mut Window, seeds: &[BredSeed; 2], mine: [bool; 2]) {
    let any = mine[0] || mine[1];
    for (name, visible) in [
        ("description", any),
        ("info", false),
        ("description_sorry", !any),
        ("info_sorry", !any),
        ("preview_buttonlist", any),
        ("button_list", !any),
        ("close_button", !any),
    ] {
        window.show(name, visible);
    }
    window.show(NAMES[1].list, seeds[1].stuff_id != NO_SEED);
    for ((names, seed), mine) in NAMES.iter().zip(seeds).zip(mine) {
        window.show(names.buttons, mine);
        window.show(names.mutation, seed.has_mutation);
    }
}

impl ResultDialog {
    pub fn open(state: &mut State, result: PetBreedingResult) -> Option<Self> {
        let boot = state.boot.clone()?;
        let me = state.me.as_ref().map_or(0, |me| me.id);
        let seeds = result.seeds;
        let mine = [seeds[0].user_id == me, seeds[1].user_id == me];
        let kinds = [0, 1].map(|at: usize| boot.gamedata.furnidata.floor(seeds[at].class_id));
        let mut window = Window::new(boot.content.ui.pets.breeding.result.root.clone());
        for ((names, seed), kind) in NAMES.iter().zip(&seeds).zip(kinds) {
            fill(&mut window, &[names.list, "seed_name"], "name", kind.map_or("", |kind| &kind.name));
            fill(&mut window, &[names.list, "seed_rarity_level"], "level", &seed.rarity_level.to_string());
            fill(&mut window, &[names.list, "seed_description"], "name", &seed.user_name);
        }
        for parameter in ["name", "user"] {
            fill(&mut window, &["description_sorry"], parameter, winner_name(&seeds));
        }
        show_outcome(&mut window, &seeds, mine);
        let preview = |at: usize| {
            let subject = kinds[at].map(|kind| Subject::Furni(kind.classname.to_string()));
            Preview::new(NAMES[at].preview, PREVIEW_SIZE, subject).over(PREVIEW_BACKGROUND)
        };
        let previews = [preview(0), preview(1)];
        let mut open = Self { dialog: Dialog::new(window), previews, seeds, mine, placed: [false; 2], placing: None };
        open.placed = open.in_room(state);
        open.show_buttons();
        fit(&mut open.dialog.window, state);
        Some(open)
    }

    fn in_room(&self, state: &State) -> [bool; 2] {
        [0, 1].map(|at: usize| state.furni.floor.contains_key(&self.seeds[at].stuff_id))
    }

    fn show_buttons(&mut self) {
        for ((names, mine), placed) in NAMES.iter().zip(self.mine).zip(self.placed) {
            self.dialog.window.show(names.place, mine && !placed);
            self.dialog.window.show(names.pick, mine && placed);
        }
    }

    pub fn sync(&mut self, state: &State) {
        let placed = self.in_room(state);
        if placed != self.placed {
            self.placed = placed;
            self.show_buttons();
            self.dialog.window.arrange();
            fit_to_content(&mut self.dialog.window);
        }
    }

    pub fn seed_id(&self, at: usize) -> i32 {
        self.seeds[at].stuff_id
    }

    pub fn is_placed(&self, at: usize) -> bool {
        self.placed[at]
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    fn seed(user_id: i32, user_name: &str) -> BredSeed {
        BredSeed { stuff_id: 5, user_id, user_name: user_name.into(), ..BredSeed::default() }
    }

    fn visible(seeds: &[BredSeed; 2], mine: [bool; 2]) -> Vec<String> {
        let shown = ["description", "description_sorry", "preview_buttonlist", "button_list", "seed1_buttonlist", "seed2_itemlist"];
        let children = shown.map(|name| Node { name: name.into(), ..Node::default() }).to_vec();
        let mut window = Window::new(Node { children, ..Node::default() });
        show_outcome(&mut window, seeds, mine);
        window.root.children.iter().filter(|node| node.visible).map(|node| node.name.to_string()).collect()
    }

    #[test]
    fn the_owner_of_a_seed_places_it_and_others_only_read_who_got_it() {
        let seeds = [seed(7, "Alma"), BredSeed { stuff_id: NO_SEED, ..seed(0, "") }];
        assert_eq!(visible(&seeds, [true, false]), ["description", "preview_buttonlist", "seed1_buttonlist"]);
        assert_eq!(visible(&seeds, [false, false]), ["description_sorry", "button_list"]);
        assert_eq!(winner_name(&seeds), "Alma");
        assert_eq!(winner_name(&[seed(0, ""), seed(8, "Nico")]), "Nico");
    }

    #[test]
    fn each_seed_has_its_own_buttons() {
        let path = |name: &str| vec!["frame".to_string(), name.to_string()];
        assert_eq!(classify(&path("place_button2")), Some(Answer::Place(1)));
        assert_eq!(classify(&path("pick_button1")), Some(Answer::PickUp(0)));
        assert_eq!(classify(&path("preview_image_region2")), Some(Answer::ShowSeed(1)));
        assert_eq!(classify(&path("close_button")), Some(Answer::Close));
    }
}
