use assets::gamedata::Furnidata;
use proto::messages::{
    CraftSecret, CraftableProducts, CraftedProduct, CraftingRecipe, CraftingRecipesAvailable, CraftingResult, FriendFurniConfirmLock,
    FriendFurniStartConfirmation, Ingredient, LockSide, RelinkTeleport, RentableSpaceStatus,
};
use proto::wire::Reader;

use super::room::{DemoRoom, Furni, Sink};
use super::special::Stuff;

pub const ACTIVITIES: &str = "demo.furni_activities";
pub const HANDLED: [&str; 10] = [
    "RentableSpaceStatus",
    "RentableSpaceRent",
    "RentableSpaceCancelRent",
    "FriendFurniConfirmLock",
    "RelinkTeleport",
    "GetCraftableProducts",
    "GetCraftingRecipe",
    "GetCraftingRecipesAvailable",
    "Craft",
    "CraftSecret",
];

const AWAY: i32 = -100;
const SOUTH: i32 = 4;
const EAST: i32 = 2;
const LOVELOCK: &str = "valentines_lovelock";
const SPACE: &str = "hblooza_spacerent3x4";
const QUIET: [&str; 5] = [SPACE, "survival_c26_craftingtable", "vimeo_cubie", "yttv_retro", "fxbox_fx152"];
const RENTER: &str = "renterId";
const PRICE: i32 = 25;
const WEEK: i32 = 7 * 24 * 3600;
const OWN_ID: i32 = 1;
const OWN_NAME: &str = "Demo";
const DISABLED: i32 = 300;
const OWN_FIGURE: &str = "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62";
const FRIEND_FIGURE: &str = "hr-3090-45.hd-600-10.ch-665-92.lg-700-110.sh-725-62";
const LOCKED: [&str; 6] = ["1", "Demo", "Alma", OWN_FIGURE, FRIEND_FIGURE, "12-22-2026"];
const UNLOCKED: [&str; 6] = ["0", "", "", "", "", ""];
const WITH_OTHER_FURNI: &str = "keep";

struct DemoRecipe {
    code: &'static str,
    product: &'static str,
    class: &'static str,
    ingredients: &'static [(i32, &'static str)],
}

const RECIPES: [DemoRecipe; 3] = [
    DemoRecipe {
        code: "lamp",
        product: "a1 rare_dragonlamp",
        class: "rare_dragonlamp*1",
        ingredients: &[(2, "chair_norja*4"), (1, "plant_big_cactus")],
    },
    DemoRecipe { code: "throne", product: "a0 throne", class: "throne", ingredients: &[(1, "classic1_pillar"), (3, "bed_polyfon*2")] },
    DemoRecipe { code: "mirror", product: "a2 rare_dragonlamp", class: "wallmirror", ingredients: &[(1, "hc_wall_lamp")] },
];
const INGREDIENTS: [&str; 7] =
    ["chair_norja*4", "plant_big_cactus", "classic1_pillar", "bed_polyfon*2", "hc_wall_lamp", "chair_norja*2", "throne"];

#[derive(Clone, Default)]
pub struct DemoFurniActivities {
    lovelock: i32,
    quiet: Vec<i32>,
}

fn map(values: &[(&str, &str)]) -> Stuff {
    Stuff::Map(values.iter().map(|(key, value)| ((*key).to_string(), (*value).to_string())).collect())
}

fn placements(furnidata: &Furnidata) -> Vec<Furni> {
    let place = |class: &str, (x, y): (i32, i32), dir: i32, stuff: Stuff| -> Option<Furni> {
        let mut furni = Furni::of(furnidata.find_floor(class)?, x, y, 0.0, dir, "0");
        furni.stuff = stuff;
        Some(furni)
    };
    [
        place(LOVELOCK, (4, 2), SOUTH, Stuff::Strings(&LOCKED)),
        place(LOVELOCK, (6, 2), SOUTH, Stuff::Strings(&UNLOCKED)),
        place("hween14_lovelock", (8, 2), SOUTH, Stuff::Strings(&LOCKED)),
        place("wildwest_wanted_poster", (10, 2), SOUTH, Stuff::Strings(&LOCKED)),
        place(SPACE, (4, 4), SOUTH, map(&[("state", "0")])),
        place(SPACE, (8, 4), SOUTH, map(&[("state", "0"), (RENTER, "2")])),
        place("fxbox_fx152", (12, 2), SOUTH, Stuff::Legacy),
        place("val12_hopper1", (7, 7), SOUTH, Stuff::Legacy),
        place("survival_c26_craftingtable", (12, 6), EAST, Stuff::Legacy),
        place("vimeo_cubie", (10, 7), SOUTH, map(&[("state", "0"), ("videoId", "40036380")])),
        place("yttv_retro", (7, 9), SOUTH, map(&[("state", "0"), ("THUMBNAIL_URL", "/demo/tv.png")])),
        place("teleport_door", (10, 9), EAST, Stuff::Legacy),
        place("bw_tele", (11, 9), EAST, Stuff::Legacy),
        place("info_terminal", (12, 9), SOUTH, map(&[("state", "0"), ("internalLink", "inventory/open")])),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl DemoRoom {
    pub fn with_furni_activities(mut self, furnidata: &Furnidata, mode: &str) -> Self {
        let id = |class: &&str| furnidata.find_floor(class).map_or(0, |kind| kind.id);
        self.activities.lovelock = furnidata.find_floor(LOVELOCK).map_or(0, |kind| kind.id);
        self.activities.quiet = QUIET.iter().map(id).collect();
        if mode.is_empty() {
            return self;
        }
        if mode != WITH_OTHER_FURNI {
            for furni in &mut self.furni {
                furni.x = AWAY;
            }
        }
        self.furni.extend(placements(furnidata));
        self
    }

    fn take_stock(&mut self, out: &mut impl Sink, ids: &[i32]) -> Result<(), String> {
        self.stock.retain(|item| !ids.contains(&item.id));
        for id in ids {
            out.send("FurniListRemove", |w| {
                w.int(*id);
            })?;
        }
        Ok(())
    }

    fn owned(&self, class: &str, count: usize) -> Vec<i32> {
        self.stock.iter().filter(|item| &*item.kind.classname == class).map(|item| item.id).take(count).collect()
    }
}

fn product(recipe: &DemoRecipe) -> CraftedProduct {
    CraftedProduct { recipe_code: recipe.code.into(), product_code: recipe.product.into(), class: recipe.class.into() }
}

fn matches(recipe: &DemoRecipe, mixed: &[&str]) -> (bool, bool) {
    let wanted = |class: &str| recipe.ingredients.iter().find(|(_, wanted)| *wanted == class).map_or(0, |(count, _)| *count as usize);
    let has = |class: &str| mixed.iter().filter(|other| **other == class).count();
    let partial = mixed.iter().all(|class| has(class) <= wanted(class));
    let complete = partial && recipe.ingredients.iter().all(|(count, class)| has(class) == *count as usize);
    (partial, complete)
}

impl DemoFurniActivities {
    pub fn use_furni(&mut self, out: &mut impl Sink, room: &DemoRoom, id: i32) -> Result<bool, String> {
        if room.is_kind(id, self.lovelock) {
            out.send("FriendFurniStartConfirmation", |w| FriendFurniStartConfirmation { furni_id: id, side: LockSide::Owner }.write(w))?;
            out.send("FriendFurniOtherLockConfirmed", |w| {
                w.int(id);
            })?;
            return Ok(true);
        }
        Ok(self.quiet.iter().any(|&kind| room.is_kind(id, kind)))
    }

    pub fn command(out: &mut impl Sink, text: &str) -> Result<bool, String> {
        match text {
            ":lock" => {
                let start = FriendFurniStartConfirmation { furni_id: OWN_ID, side: LockSide::Friend };
                out.send("FriendFurniStartConfirmation", |w| start.write(w))?;
            }
            ":unlock" => out.send("FriendFurniCancelLock", |w| {
                w.int(OWN_ID);
            })?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn send_status(out: &mut impl Sink, room: &mut DemoRoom, id: i32) -> Result<(), String> {
        let renter = match room.stuff_mut(id) {
            Some(Stuff::Map(values)) => values.iter().find(|(key, _)| key == RENTER).map(|(_, value)| value.clone()),
            _ => None,
        };
        let own = renter.as_deref() == Some("1");
        let status = RentableSpaceStatus {
            rented: renter.is_some(),
            refusal: 0,
            renter_id: if own { OWN_ID } else { 2 },
            renter_name: if own { OWN_NAME } else { "Alma" }.into(),
            seconds_left: WEEK,
            price: PRICE,
        };
        out.send("RentableSpaceStatus", |w| status.write(w))
    }

    fn rent(out: &mut impl Sink, room: &mut DemoRoom, id: i32, renter: Option<i32>) -> Result<(), String> {
        let Some(Stuff::Map(values)) = room.stuff_mut(id) else { return Ok(()) };
        let rented = values.iter().any(|(key, _)| key == RENTER);
        if rented && renter.is_some() {
            return out.send("RentableSpaceRentFailed", |w| {
                w.int(DISABLED);
            });
        }
        values.retain(|(key, _)| key != RENTER);
        values.extend(renter.map(|renter| (RENTER.to_string(), renter.to_string())));
        room.send_data(out, id)?;
        out.send("RentableSpaceRentOk", |w| {
            w.int(WEEK);
        })
    }

    fn craft(out: &mut impl Sink, room: &mut DemoRoom, items: &[i32], recipe: Option<&DemoRecipe>) -> Result<(), String> {
        let result = CraftingResult { product: recipe.map(product) };
        if recipe.is_some() {
            room.take_stock(out, items)?;
        }
        out.send("CraftingResult", |w| result.write(w))?;
        if recipe.is_some() {
            out.send("FurniListInvalidate", |_| {})?;
        }
        Ok(())
    }

    fn mixture<'a>(room: &'a DemoRoom, items: &[i32]) -> Vec<&'a str> {
        let class = |id: &i32| room.stock.iter().find(|item| item.id == *id).map(|item| &*item.kind.classname);
        items.iter().filter_map(class).collect()
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "RentableSpaceStatus" => Self::send_status(out, room, r.int().unwrap_or(0)),
            "RentableSpaceRent" => Self::rent(out, room, r.int().unwrap_or(0), Some(OWN_ID)),
            "RentableSpaceCancelRent" => Self::rent(out, room, r.int().unwrap_or(0), None),
            "FriendFurniConfirmLock" => {
                let Ok(FriendFurniConfirmLock { furni_id, confirmed: true }) = FriendFurniConfirmLock::parse(r) else { return Ok(()) };
                if let Some(stuff) = room.stuff_mut(furni_id) {
                    *stuff = Stuff::Strings(&LOCKED);
                }
                room.send_data(out, furni_id)
            }
            "RelinkTeleport" => {
                let linked = RelinkTeleport::parse(r).is_ok_and(|link| link.source_id != link.target_id);
                out.send("TeleportRelinkResult", |w| {
                    w.short(i16::from(!linked));
                })
            }
            "GetCraftableProducts" => {
                let products = CraftableProducts {
                    recipes: RECIPES.iter().map(product).collect(),
                    ingredient_classes: INGREDIENTS.map(String::from).to_vec(),
                };
                out.send("CraftableProducts", |w| products.write(w))
            }
            "GetCraftingRecipe" => {
                let code = r.string().unwrap_or_default();
                let Some(recipe) = RECIPES.iter().find(|recipe| recipe.code == code) else { return Ok(()) };
                let ingredients = recipe.ingredients.iter().map(|&(count, class)| Ingredient { count, class: class.into() });
                let recipe = CraftingRecipe(ingredients.collect());
                out.send("CraftingRecipe", |w| recipe.write(w))
            }
            "GetCraftingRecipesAvailable" => {
                let Ok(CraftSecret { items, .. }) = CraftSecret::parse(r) else { return Ok(()) };
                let mixed = Self::mixture(room, &items);
                let found: Vec<(bool, bool)> = RECIPES.iter().map(|recipe| matches(recipe, &mixed)).collect();
                let complete = found.iter().any(|(_, complete)| *complete);
                let count = found.iter().filter(|(partial, complete)| *partial && !complete).count() as i32;
                out.send("CraftingRecipesAvailable", |w| CraftingRecipesAvailable { count, complete }.write(w))
            }
            "Craft" => {
                let (_, code) = (r.int(), r.string().unwrap_or_default());
                let recipe = RECIPES.iter().find(|recipe| recipe.code == code);
                let used =
                    |recipe: &DemoRecipe| recipe.ingredients.iter().flat_map(|(count, class)| room.owned(class, *count as usize)).collect();
                let items: Vec<i32> = recipe.map(used).unwrap_or_default();
                Self::craft(out, room, &items, recipe)
            }
            "CraftSecret" => {
                let Ok(CraftSecret { items, .. }) = CraftSecret::parse(r) else { return Ok(()) };
                let mixed = Self::mixture(room, &items);
                let recipe = RECIPES.iter().find(|recipe| matches(recipe, &mixed).1);
                Self::craft(out, room, &items, recipe)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixtures_match_whole_and_unfinished_recipes() {
        let lamp = &RECIPES[0];
        assert_eq!(matches(lamp, &["chair_norja*4"]), (true, false));
        assert_eq!(matches(lamp, &["chair_norja*4", "plant_big_cactus", "chair_norja*4"]), (true, true));
        assert_eq!(matches(lamp, &["throne"]), (false, false));
    }
}
