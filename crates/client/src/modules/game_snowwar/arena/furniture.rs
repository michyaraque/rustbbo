use ahash::AHashMap;
use assets::gamedata::base_class;
use proto::messages::FloorObject;
use proto::messages::games::{FuseObject, GameLevel, GameMode};
use snowwar::{HALF_TILE_WIDTH, ObjectView};

use crate::host::{Boot, State};
use crate::modules::game_furni::{Furni, FurniRegistry};
use crate::modules::game_snowwar::Match;

const SNOWMAN_CLASS: &str = "xmas_c18_snowman";
const BACKGROUND_CLASS: &str = "ads_background";
const DEGREES: i32 = 45;

#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub mode: GameMode,
    pub now_ms: f64,
}

#[derive(Default)]
pub struct Furniture {
    classes: Vec<(i32, Box<str>)>,
    has_unknown: bool,
    is_settled: bool,
}

fn floor_object(object: &FuseObject, type_id: i32) -> FloorObject {
    FloorObject {
        id: object.id,
        type_id,
        x: object.x,
        y: object.y,
        direction: object.direction * DEGREES,
        z: f64::from(object.altitude) / HALF_TILE_WIDTH as f64,
        size_z: 0.0,
        extra: 0,
        data: object.data.clone(),
        expiry: 0,
        usage_policy: 0,
        owner_id: 0,
        owner_name: String::new(),
        static_class: Some(object.name.clone()),
    }
}

impl Furniture {
    pub fn place(&mut self, furni: &mut FurniRegistry, boot: Option<&Boot>, level: &GameLevel, look: Look) {
        let Some(boot) = boot else { return };
        let mut types: AHashMap<&str, Option<i32>> = AHashMap::new();
        for object in &level.fuse_objects {
            let find = || boot.gamedata.furnidata.find_floor(&object.name).map(|kind| kind.id);
            let Some(type_id) = *types.entry(&object.name).or_insert_with(find) else {
                log::warn!("the arena has an unknown furni: {}", object.name);
                self.has_unknown = true;
                continue;
            };
            if furni.floor.contains_key(&object.id) {
                continue;
            }
            let class: Box<str> = object.name.as_str().into();
            let mut placed = Furni::new(floor_object(object, type_id), class.clone(), 0, look.now_ms);
            if look.mode == GameMode::Cooperative {
                match object.name.as_str() {
                    SNOWMAN_CLASS => placed.is_halved = true,
                    BACKGROUND_CLASS => placed.visual.place_offsets_by_scale(),
                    _ => {}
                }
            }
            furni.floor.insert(object.id, placed);
            self.classes.push((object.id, class));
        }
        furni.revision += 1;
    }

    pub fn settles(&mut self, state: &State) -> bool {
        if self.is_settled || self.has_unknown {
            return false;
        }
        let is_loaded = |(id, class): &(i32, Box<str>)| {
            state.furni.floor.get(id).is_none_or(|furni| furni.ready) || state.assets.is_failed(base_class(class))
        };
        self.is_settled = self.classes.iter().all(is_loaded);
        self.is_settled
    }

    pub fn follow(furni: &mut FurniRegistry, playing: &Match) {
        for object in playing.game.stage().objects() {
            let (id, shown) = match object {
                ObjectView::Machine(machine) => (machine.fuse_object_id, machine.snowballs),
                ObjectView::Pile(pile) => (pile.fuse_object_id, pile.maximum_snowballs - pile.snowballs),
                ObjectView::Tree(tree) => (tree.fuse_object_id, tree.hits),
                ObjectView::Human(_) | ObjectView::Snowball(_) | ObjectView::Snowman(_) => continue,
            };
            if let Some(furni) = furni.floor.get_mut(&id)
                && furni.visual.state() != shown
            {
                furni.set_state(shown);
            }
        }
    }
}
