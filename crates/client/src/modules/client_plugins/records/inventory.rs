use std::collections::BTreeMap;
use std::time::Duration;

use plugins::belongings::{Belongings, OwnedBadge, OwnedBot, OwnedFurni, OwnedKind, OwnedPet};
use plugins::events::{BadgeArrived, BotArrived, Event, FurniArrived, FurniGone, InventoryLoaded, PetArrived};
use plugins::room::FurniClass;
use proto::messages::{
    Badge, BotAdded, BotData, InventoryItem, PetAdded, PetData, PetInventoryFragment, PostItPlaced, parse_achievement_level_up,
    parse_badges, parse_bot_inventory, parse_furni_list, parse_furni_list_removed, parse_inventory_items, parse_user_badges,
};
use proto::wire::{Reader, WireResult};

use super::fragments::Fragments;
use crate::host::State;
use crate::modules::client_plugins::desk::things::{class_with_type, poster_code};
use crate::modules::client_plugins::people::text;
use crate::session::badges::{badge_description, badge_name};

const PATIENCE: f64 = 15.0;

/// The few things of a furni a plugin can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Furni {
    type_id: i32,
    is_wall: bool,
    /// The number of what a poster shows. For anything else it says nothing.
    data: Option<i32>,
    can_be_traded: bool,
    can_be_sold: bool,
    can_be_recycled: bool,
    expires_in: i32,
}

impl From<&InventoryItem> for Furni {
    fn from(item: &InventoryItem) -> Self {
        Self {
            type_id: item.type_id,
            is_wall: item.wall,
            data: item.data.state.parse().ok().filter(|_| item.wall),
            can_be_traded: item.tradeable,
            can_be_sold: item.sellable,
            can_be_recycled: item.recyclable,
            expires_in: item.expires_in,
        }
    }
}

impl Furni {
    fn class(self, state: &State) -> FurniClass {
        class_with_type(state, self.type_id, self.is_wall, &self.data.map(poster_code).unwrap_or_default())
    }

    fn described(self, state: &State, id: i32) -> OwnedFurni {
        OwnedFurni {
            id,
            class: self.class(state),
            can_be_traded: self.can_be_traded,
            can_be_sold: self.can_be_sold,
            can_be_recycled: self.can_be_recycled,
            expires_in: u64::try_from(self.expires_in).ok().map(Duration::from_secs),
        }
    }
}

fn bot(bot: &BotData) -> OwnedBot {
    OwnedBot { id: bot.id, name: bot.name.clone(), motto: bot.motto.clone(), figure: bot.figure.clone() }
}

fn pet(state: &State, pet: &PetData) -> OwnedPet {
    let kind = text(state, &format!("pet.type.{}", pet.figure.type_id)).unwrap_or_default();
    OwnedPet { id: pet.id, name: pet.name.clone(), level: pet.level, kind }
}

/// When a part was asked for and whether it has arrived.
#[derive(Default, Clone, Copy)]
struct Arrival {
    asked: Option<f64>,
    is_loaded: bool,
}

impl Arrival {
    fn wants(&mut self, now: f64) -> bool {
        let is_wanted = !self.is_loaded && self.asked.is_none_or(|asked| now - asked > PATIENCE);
        if is_wanted {
            self.asked = Some(now);
        }
        is_wanted
    }

    fn arrive(&mut self) {
        *self = Self { asked: None, is_loaded: true };
    }
}

#[derive(Default)]
pub struct Inventory {
    furni: BTreeMap<i32, Furni>,
    furni_parts: Fragments<InventoryItem>,
    badges: BTreeMap<String, Option<i32>>,
    badge_parts: Fragments<Badge>,
    worn: Vec<String>,
    pets: BTreeMap<i32, PetData>,
    pet_parts: Fragments<PetData>,
    bots: BTreeMap<i32, BotData>,
    arrivals: [Arrival; 4],
}

fn place(part: Belongings) -> Option<usize> {
    match part {
        Belongings::Furni => Some(0),
        Belongings::Badges => Some(1),
        Belongings::Bots => Some(2),
        Belongings::Pets => Some(3),
        _ => None,
    }
}

impl Inventory {
    /// Whether it has to be asked to the hotel now.
    pub fn wants(&mut self, part: Belongings, now: f64) -> bool {
        place(part).is_some_and(|part| self.arrivals[part].wants(now))
    }

    pub fn is_loaded(&self, part: Belongings) -> bool {
        place(part).is_none_or(|part| self.arrivals[part].is_loaded)
    }

    fn arrive(&mut self, part: Belongings, happened: &mut Vec<Event>) {
        if let Some(part) = place(part) {
            self.arrivals[part].arrive();
        }
        happened.push(InventoryLoaded { part }.into());
    }

    pub fn furni(&self, state: &State) -> Vec<OwnedFurni> {
        self.furni.iter().map(|(&id, furni)| furni.described(state, id)).collect()
    }

    fn named(&self, state: &State, name: &str) -> impl Iterator<Item = (i32, Furni)> {
        let mut known: BTreeMap<(i32, bool, Option<i32>), bool> = BTreeMap::new();
        self.furni.iter().map(|(&id, &furni)| (id, furni)).filter(move |(_, furni)| {
            *known.entry((furni.type_id, furni.is_wall, furni.data)).or_insert_with(|| furni.class(state).is_called(name))
        })
    }

    /// The kinds by their name, each one with how many there are.
    pub fn kinds(&self, state: &State) -> Vec<OwnedKind> {
        let mut counts: BTreeMap<(i32, bool, Option<i32>), (Furni, u32)> = BTreeMap::new();
        for &furni in self.furni.values() {
            counts.entry((furni.type_id, furni.is_wall, furni.data)).or_insert((furni, 0)).1 += 1;
        }
        let mut kinds: BTreeMap<(String, String), OwnedKind> = BTreeMap::new();
        for (furni, count) in counts.into_values() {
            let class = furni.class(state);
            let kind = kinds.entry((class.name.to_lowercase(), class.code.clone())).or_insert(OwnedKind { class, count: 0 });
            kind.count += count;
        }
        kinds.into_values().collect()
    }

    pub fn find(&self, state: &State, name: &str) -> Option<OwnedFurni> {
        self.named(state, name).next().map(|(id, furni)| furni.described(state, id))
    }

    pub fn count(&self, state: &State, name: &str) -> usize {
        self.named(state, name).count()
    }

    pub fn is_wall(&self, id: i32) -> Option<bool> {
        self.furni.get(&id).map(|furni| furni.is_wall)
    }

    fn badge(&self, state: &State, code: &str, owners: Option<i32>) -> OwnedBadge {
        let texts = |key: &str| text(state, key);
        OwnedBadge {
            code: code.to_owned(),
            name: badge_name(texts, code),
            description: badge_description(texts, &state.badge_limits, code),
            owners,
            is_worn: self.worn.iter().any(|worn| worn == code),
        }
    }

    pub fn badges(&self, state: &State) -> Vec<OwnedBadge> {
        self.badges.iter().map(|(code, &owners)| self.badge(state, code, owners)).collect()
    }

    pub fn bots(&self) -> Vec<OwnedBot> {
        self.bots.values().map(bot).collect()
    }

    pub fn pets(&self, state: &State) -> Vec<OwnedPet> {
        self.pets.values().map(|one| pet(state, one)).collect()
    }

    fn receive(&mut self, state: &State, badge: Badge, happened: &mut Vec<Event>) {
        let owners = Some(badge.owner_count).filter(|count| *count > 0);
        if self.badges.insert(badge.code.clone(), owners).is_none() {
            happened.push(BadgeArrived { badge: self.badge(state, &badge.code, owners) }.into());
        }
    }

    fn remove(&mut self, state: &State, ids: &[i32], happened: &mut Vec<Event>) {
        for &id in ids {
            if let Some(furni) = self.furni.remove(&id) {
                happened.push(FurniGone { furni: furni.described(state, id) }.into());
            }
        }
    }

    pub fn hear(&mut self, state: &State, name: &str, r: &mut Reader, happened: &mut Vec<Event>) -> WireResult<()> {
        match name {
            "FurniList" => {
                let part = parse_furni_list(r)?;
                if let Some(items) = self.furni_parts.add(part.total, part.index, part.items) {
                    self.furni = items.iter().map(|item| (item.id, item.into())).collect();
                    self.arrive(Belongings::Furni, happened);
                }
            }
            "FurniListAddOrUpdate" if self.is_loaded(Belongings::Furni) => {
                for item in parse_inventory_items(r)? {
                    let furni = Furni::from(&item);
                    if self.furni.insert(item.id, furni).is_none() {
                        happened.push(FurniArrived { furni: furni.described(state, item.id) }.into());
                    }
                }
            }
            "FurniListRemove" => {
                let id = r.int()?;
                self.remove(state, &[id], happened);
            }
            "FurniListRemoveMultiple" => {
                let ids = parse_furni_list_removed(r)?;
                self.remove(state, &ids, happened);
            }
            "FurniListInvalidate" => self.arrivals[0] = Arrival::default(),
            "PostItPlaced" => {
                let placed = PostItPlaced::parse(r)?;
                if placed.items_left <= 0 {
                    self.remove(state, &[placed.id], happened);
                }
            }
            "Badges" => {
                let part = parse_badges(r)?;
                if let Some(badges) = self.badge_parts.add(part.total, part.index, part.badges) {
                    let owners = |badge: &Badge| Some(badge.owner_count).filter(|count| *count > 0);
                    self.badges = badges.into_iter().map(|badge| (badge.code.clone(), owners(&badge))).collect();
                    self.arrive(Belongings::Badges, happened);
                }
            }
            "UserBadges" => {
                let user = parse_user_badges(r)?;
                if state.me.as_ref().is_some_and(|me| me.id == user.user_id) {
                    self.worn = user.badges.into_iter().map(|badge| badge.code).collect();
                }
            }
            "BadgeReceived" => {
                let badge = Badge::parse(r)?;
                self.receive(state, badge, happened);
            }
            "AchievementNotification" => {
                let up = parse_achievement_level_up(r)?;
                self.badges.remove(&up.removed_badge);
                self.receive(state, up.badge, happened);
            }
            "BotInventory" => {
                self.bots = parse_bot_inventory(r)?.into_iter().map(|bot| (bot.id, bot)).collect();
                self.arrive(Belongings::Bots, happened);
            }
            "BotAddedToInventory" => {
                let added = BotAdded::parse(r)?.bot;
                happened.push(BotArrived { bot: bot(&added) }.into());
                self.bots.insert(added.id, added);
            }
            "BotRemovedFromInventory" => _ = self.bots.remove(&r.int()?),
            "PetInventory" => {
                let part = PetInventoryFragment::parse(r)?;
                if let Some(pets) = self.pet_parts.add(part.total, part.index, part.pets) {
                    self.pets = pets.into_iter().map(|pet| (pet.id, pet)).collect();
                    self.arrive(Belongings::Pets, happened);
                }
            }
            "PetAddedToInventory" => {
                let added = PetAdded::parse(r)?.pet;
                happened.push(PetArrived { pet: pet(state, &added) }.into());
                self.pets.insert(added.id, added);
            }
            "PetRemovedFromInventory" => _ = self.pets.remove(&r.int()?),
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::client_plugins::translate::body_of;

    fn hear(inventory: &mut Inventory, name: &str, body: &[u8]) -> Vec<Event> {
        let (state, mut happened) = (Engine::new(Settings::default(), |_| {}).state, Vec::new());
        inventory.hear(&state, name, &mut Reader::new(body), &mut happened).expect("a message");
        happened
    }

    #[test]
    fn a_part_is_asked_for_once_and_again_when_nobody_answers() {
        let mut inventory = Inventory::default();
        let asked = [0.0, 1.0, PATIENCE + 1.0].map(|now| inventory.wants(Belongings::Bots, now));
        assert_eq!(asked, [true, false, true]);
        let loaded = hear(&mut inventory, "BotInventory", &body_of(|w| _ = w.int(0)));
        assert_eq!(loaded, [InventoryLoaded { part: Belongings::Bots }.into()]);
        assert!(inventory.is_loaded(Belongings::Bots) && !inventory.wants(Belongings::Bots, 99.0));
        assert!(!inventory.is_loaded(Belongings::Furni));
    }

    #[test]
    fn what_arrives_and_goes_is_told() {
        let mut inventory = Inventory::default();
        let badge = Badge { id: 1, code: "TEST1".into(), owner_count: 0, rarity: 0 };
        let body = body_of(|w| badge.write(w));
        let first = hear(&mut inventory, "BadgeReceived", &body);
        assert!(matches!(&first[..], [Event::BadgeArrived(arrived)] if arrived.badge.code == "TEST1" && arrived.badge.owners.is_none()));
        assert!(hear(&mut inventory, "BadgeReceived", &body).is_empty());
        let furni =
            Furni { type_id: 1, is_wall: false, data: None, can_be_traded: true, can_be_sold: true, can_be_recycled: true, expires_in: -1 };
        inventory.furni.insert(-5, furni);
        let gone = hear(&mut inventory, "FurniListRemove", &body_of(|w| _ = w.int(-5)));
        assert!(matches!(&gone[..], [Event::FurniGone(gone)] if gone.furni.id == -5 && gone.furni.expires_in.is_none()));
    }
}
