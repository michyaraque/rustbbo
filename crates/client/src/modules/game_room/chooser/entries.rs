use std::rc::Rc;

use assets::gamedata::{Gamedata, base_class};
use proto::messages::UnitKind;

use crate::engine::pick::Target;
use crate::host::State;
use crate::modules::game_furni::Furni;
use crate::session::ownership::Ownership;
use crate::windows::table::{Cell, TableRow};

const CLUB_OWNER: &str = "Builders Club";
const TEMPORARY_OWNER: &str = "Temp (Wired)";
const NO_OWNER: &str = "-";
const POSTER: &str = "poster";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Users,
    Furni,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Detail {
    User { code: i32, label: String },
    Furni { id: i32, owner: String, ownership: Ownership },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub target: Target,
    name: String,
    lowered: String,
    detail: Detail,
}

#[derive(Debug, Clone, Copy)]
pub enum Choice<'a> {
    All,
    UserType(i32),
    Owner(&'a str),
}

impl Entry {
    fn new(target: Target, name: String, detail: Detail) -> Self {
        Self { target, lowered: name.to_lowercase(), name, detail }
    }

    fn furni(target: Target, id: i32, name: String, owner: &str) -> Self {
        let ownership = Ownership::of(id);
        let owner = match ownership {
            Ownership::BuildersClub => CLUB_OWNER,
            Ownership::Temporary => TEMPORARY_OWNER,
            Ownership::Player => owner,
        };
        Self::new(target, name, Detail::Furni { id, owner: owner.into(), ownership })
    }

    pub fn owner(&self) -> Option<&str> {
        match &self.detail {
            Detail::Furni { owner, .. } => Some(owner),
            Detail::User { .. } => None,
        }
    }

    fn number(&self) -> i32 {
        match self.target {
            Target::Unit(id) | Target::Furni(id) | Target::WallItem(id) => id,
        }
    }

    pub fn matches(&self, typed: &str, choice: Choice) -> bool {
        let typed = typed.to_lowercase();
        let named = match self.detail {
            Detail::User { .. } => self.lowered.contains(&typed),
            Detail::Furni { .. } => typed.split(' ').all(|word| self.lowered.contains(word)),
        };
        named
            && match (choice, &self.detail) {
                (Choice::UserType(wanted), Detail::User { code, .. }) => *code == wanted,
                (Choice::Owner(wanted), Detail::Furni { owner, .. }) => owner == wanted,
                _ => true,
            }
    }
}

impl TableRow for Rc<Entry> {
    fn id(&self) -> String {
        match self.target {
            Target::Unit(index) => format!("unit-{index}"),
            Target::Furni(id) => format!("furni-{id}"),
            Target::WallItem(id) => format!("wall-{id}"),
        }
    }

    fn cell(&self, column: usize) -> Cell {
        match (column, &self.detail) {
            (0, _) => Cell::text(self.name.clone()).inspectable(false, None),
            (1, Detail::User { label, .. }) => Cell::text(label.clone()),
            (1, Detail::Furni { ownership: Ownership::Player, owner, .. }) => Cell::text(owner.clone()).inspectable(false, None),
            (1, Detail::Furni { .. }) => Cell::text(NO_OWNER),
            (_, Detail::Furni { id, .. }) => Cell::text(id.to_string()).inspectable(false, None),
            (_, Detail::User { .. }) => Cell::text(""),
        }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        false
    }
}

fn type_code(kind: UnitKind) -> i32 {
    match kind {
        UnitKind::User => 1,
        UnitKind::Pet => 2,
        UnitKind::Bot => 3,
        UnitKind::RentableBot => 4,
        UnitKind::Unknown(code) => code,
    }
}

fn users(state: &State, gamedata: &Gamedata) -> Vec<Entry> {
    let entry = |(&index, unit): (&i32, &crate::modules::game_avatar::Unit)| {
        let code = type_code(unit.info.kind);
        let label = gamedata.texts.get(&format!("new_user_chooser.usertype.{code}")).unwrap_or_default();
        Entry::new(Target::Unit(index), unit.info.name.clone(), Detail::User { code, label })
    };
    state.units.map.iter().map(entry).collect()
}

fn wall_name(gamedata: &Gamedata, class: &str, type_id: i32) -> String {
    if let Some(number) = class.strip_prefix(POSTER) {
        let key = format!("poster_{}_name", number.trim());
        return gamedata.texts.get(&key).unwrap_or(key);
    }
    let name = gamedata.furnidata.wall(type_id).map(|kind| kind.name.to_string());
    name.filter(|name| !name.is_empty()).unwrap_or_else(|| base_class(class).to_string())
}

fn floor_name(gamedata: &Gamedata, furni: &Furni) -> String {
    gamedata.furnidata.floor(furni.object.type_id).map_or_else(|| furni.class.to_string(), |kind| kind.name.to_string())
}

pub fn name(state: &State, gamedata: &Gamedata, target: Target) -> Option<String> {
    match target {
        Target::Unit(index) => state.units.get(index).map(|unit| unit.info.name.clone()),
        Target::Furni(id) => state.furni.floor.get(&id).map(|furni| floor_name(gamedata, furni)),
        Target::WallItem(id) => state.furni.wall.get(&id).map(|item| wall_name(gamedata, &item.class, item.type_id)),
    }
}

fn furni(state: &State, gamedata: &Gamedata) -> Vec<Entry> {
    let floor = state.furni.floor.iter().map(|(&id, furni)| {
        Entry::furni(Target::Furni(id), id, floor_name(gamedata, furni), &furni.object.owner_name)
    });
    let wall = state.furni.wall.iter().map(|(&id, item)| {
        Entry::furni(Target::WallItem(id), id, wall_name(gamedata, &item.class, item.type_id), &item.owner_name)
    });
    floor.chain(wall).filter(|entry| entry.number() > 0).collect()
}

pub fn list(kind: Kind, state: &State, gamedata: &Gamedata) -> Vec<Rc<Entry>> {
    let mut entries = match kind {
        Kind::Users => users(state, gamedata),
        Kind::Furni => furni(state, gamedata),
    };
    entries.sort_by(|a, b| a.lowered.cmp(&b.lowered).then_with(|| a.number().cmp(&b.number())));
    entries.into_iter().map(Rc::new).collect()
}

pub fn fingerprint(kind: Kind, state: &State) -> u64 {
    let hasher = ahash::RandomState::with_seeds(1, 2, 3, 4);
    let sum = |hashes: &mut dyn Iterator<Item = u64>| hashes.fold(0u64, u64::wrapping_add);
    match kind {
        Kind::Users => sum(&mut state.units.map.iter().map(|(index, unit)| hasher.hash_one((index, &unit.info.name)))),
        Kind::Furni => {
            let floor = sum(&mut state.furni.floor.iter().map(|(id, furni)| hasher.hash_one((id, furni.object.type_id))));
            let wall = sum(&mut state.furni.wall.iter().map(|(id, item)| hasher.hash_one((id, item.type_id, true))));
            floor.wrapping_add(wall)
        }
    }
}

pub fn owners(entries: &[Rc<Entry>]) -> Vec<String> {
    let mut owners: Vec<String> = Vec::new();
    for owner in entries.iter().filter_map(|entry| entry.owner()) {
        if !owners.iter().any(|known| known == owner) {
            owners.push(owner.to_string());
        }
    }
    owners
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str, code: i32) -> Entry {
        Entry::new(Target::Unit(code), name.into(), Detail::User { code, label: String::new() })
    }

    #[test]
    fn users_are_found_by_a_part_of_their_name_and_their_type() {
        let (alma, rex) = (user("Alma", 1), user("Rex", 2));
        assert!(alma.matches("LM", Choice::All) && !rex.matches("lm", Choice::All));
        assert!(rex.matches("", Choice::UserType(2)) && !alma.matches("", Choice::UserType(2)));
    }

    #[test]
    fn furni_are_found_by_every_word_and_their_owner() {
        let chair = Entry::furni(Target::Furni(9), 9, "Black Office Chair".into(), "Alma");
        assert!(chair.matches("chair black", Choice::All) && !chair.matches("chair red", Choice::All));
        assert!(chair.matches("", Choice::Owner("Alma")) && !chair.matches("", Choice::Owner("Nico")));
    }

    #[test]
    fn club_and_temporary_furni_show_no_owner() {
        let club = Rc::new(Entry::furni(Target::Furni(i32::MAX), i32::MAX, "Wall".into(), "Alma"));
        assert_eq!(Ownership::of(i32::MAX), Ownership::BuildersClub);
        assert_eq!((club.owner(), club.cell(1).text.as_str()), (Some(CLUB_OWNER), NO_OWNER));
        let own = Rc::new(Entry::furni(Target::WallItem(4), 4, "Lamp".into(), "Alma"));
        assert_eq!((own.cell(1).text.as_str(), own.cell(2).text.as_str()), ("Alma", "4"));
        assert_eq!(owners(&[own.clone(), club, own]), ["Alma", CLUB_OWNER]);
    }
}
