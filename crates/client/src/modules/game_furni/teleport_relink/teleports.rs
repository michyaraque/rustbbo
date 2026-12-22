use assets::gamedata::Furnidata;

use crate::host::State;
use crate::modules::game_furni::{Furni, actions};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teleport {
    pub id: i32,
    pub label: String,
}

fn display_name<'a>(furnidata: &'a Furnidata, furni: &Furni) -> Option<&'a str> {
    let kind = furnidata.floor(furni.object.type_id).filter(|kind| kind.can_relink)?;
    Some(if kind.name.is_empty() { &kind.classname } else { &kind.name })
}

fn owned_name(state: &State, furni_id: i32) -> Option<&str> {
    let boot = state.boot.as_ref()?;
    let furni = state.furni.floor.get(&furni_id).filter(|_| actions::is_owner(state, furni_id))?;
    display_name(&boot.gamedata.furnidata, furni)
}

pub fn is_relinkable(state: &State, furni_id: i32) -> bool {
    owned_name(state, furni_id).is_some()
}

pub fn others(state: &State, source_id: i32) -> Vec<Teleport> {
    let mut teleports: Vec<Teleport> = state
        .furni
        .floor
        .iter()
        .filter(|(id, _)| **id != source_id)
        .filter_map(|(&id, furni)| {
            let name = owned_name(state, id)?;
            Some(Teleport { id, label: format!("{name} ({}, {}) #{id}", furni.object.x, furni.object.y) })
        })
        .collect();
    teleports.sort_unstable_by_key(|teleport| teleport.id);
    teleports
}
