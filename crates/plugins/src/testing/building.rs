use std::collections::BTreeMap;

use super::Client;
use super::world::World;
use crate::api::{Call, FurnitureCall, Holder, InventoryCall, RoomCall, WiredCall, WiredOwner, WiredValue, WiredVariable};
use crate::belongings::OwnedFurni;
use crate::color::Color;
use crate::objects::Tile;
use crate::program::Program;
use crate::room::{Alike, Direction, Furni, FurniClass, FurniId};
use crate::wire;

const STACKING_TILE: &str = "tile_stackmagic";
const BLOCK: &str = "recolorable";
const HIGH: f32 = 1.0;
const FIRST_NEW: i32 = 500_000;
const STATES: [i32; 3] = [0, 1, 2];
const PALETTE: [Color; 3] = [Color::WHITE, Color::RED, Color::BLUE];

pub fn class_of(code: &str) -> FurniClass {
    FurniClass { code: code.to_owned(), name: code.to_owned(), width: 1, length: 1, ..FurniClass::default() }
}

fn is_stacking(furni: &Furni) -> bool {
    furni.class.code.starts_with(STACKING_TILE)
}

fn covers(furni: &Furni, tile: Tile) -> bool {
    let (width, length) = (i32::from(furni.class.width), i32::from(furni.class.length));
    let (width, length) = if matches!(furni.direction, Direction::East | Direction::West) { (length, width) } else { (width, length) };
    furni.tile.is_some_and(|at| (at.x..at.x + width).contains(&tile.x) && (at.y..at.y + length).contains(&tile.y))
}

impl World {
    fn top(&self, tile: Tile, without: Option<FurniId>) -> f32 {
        let here = || self.room_furni.iter().filter(|furni| Some(furni.id) != without && covers(furni, tile));
        let pad = here().find(|furni| is_stacking(furni)).map(|pad| pad.height);
        pad.unwrap_or_else(|| here().map(|furni| furni.height + HIGH).fold(0.0, f32::max))
    }

    fn appear(&mut self, class: FurniClass, tile: Tile, direction: Direction) {
        let height = if class.code.starts_with(STACKING_TILE) { 0.0 } else { self.top(tile, None) };
        self.arrived += 1;
        let id = FurniId::from(FIRST_NEW + self.arrived);
        self.room_furni.push(Furni { id, class, tile: Some(tile), height, direction, ..Furni::default() });
    }

    pub fn obey(&mut self, call: &Call) {
        if !self.obeys {
            return;
        }
        match call {
            Call::Furniture(FurnitureCall::MoveTo { id, tile, direction }) => {
                let top = self.top(*tile, Some(*id));
                if let Some(furni) = self.room_furni.iter_mut().find(|furni| furni.id == *id) {
                    let height = if is_stacking(furni) { furni.height } else { top };
                    (furni.tile, furni.direction, furni.height) = (Some(*tile), *direction, height);
                }
            }
            Call::Furniture(FurnitureCall::SetStackHeight { id, height }) => {
                let pad = self.room_furni.iter_mut().find(|furni| furni.id == *id && is_stacking(furni));
                pad.into_iter().for_each(|pad| pad.height = *height);
            }
            Call::Furniture(FurnitureCall::UseIt { id }) => {
                let used = self.room_furni.iter_mut().find(|furni| furni.id == *id);
                used.into_iter().for_each(|furni| furni.state = (furni.state + 1) % STATES.len() as i32);
            }
            Call::Furniture(FurnitureCall::Recolor { id, color }) if PALETTE.contains(color) => {
                self.painted.insert(id.number, *color);
            }
            Call::Furniture(FurnitureCall::RecolorAlike { id, alike, color }) if PALETTE.contains(color) => {
                let code = self.room_furni.iter().find(|furni| furni.id == *id).map(|furni| furni.class.code.clone());
                let before = *self.painted.get(&id.number).unwrap_or(&PALETTE[0]);
                let blocks = self.room_furni.iter().filter(|furni| furni.class.code.contains(BLOCK));
                let like = blocks.filter(|furni| {
                    let is_kind = Some(&furni.class.code) == code.as_ref();
                    let is_color = *self.painted.get(&furni.id.number).unwrap_or(&PALETTE[0]) == before;
                    (is_kind || *alike == Alike::Color) && (is_color || *alike == Alike::Kind)
                });
                let like: Vec<i32> = like.map(|furni| furni.id.number).collect();
                self.painted.extend(like.into_iter().map(|number| (number, *color)));
            }
            Call::Wired(WiredCall::SetValue { owner, variable, value }) => {
                let known = self.wired.iter_mut().find(|(whose, known)| whose == owner && known.name == *variable);
                known.into_iter().for_each(|(_, known)| known.value = i64::from(*value));
            }
            Call::Furniture(FurnitureCall::PickUp { id }) => {
                if let Some(at) = self.room_furni.iter().position(|furni| furni.id == *id) {
                    let picked = self.room_furni.remove(at);
                    if !self.lent.contains(&picked.class.code) {
                        let (can_be_traded, can_be_sold, can_be_recycled) = (true, true, true);
                        self.furni.push(OwnedFurni {
                            id: id.number,
                            class: picked.class,
                            can_be_traded,
                            can_be_sold,
                            can_be_recycled,
                            expires_in: None,
                        });
                    }
                }
            }
            Call::Inventory(InventoryCall::PlaceLooking { furni, tile, direction }) => {
                if let Some(at) = self.furni.iter().position(|own| own.id == *furni) {
                    let own = self.furni.remove(at);
                    self.appear(own.class, *tile, *direction);
                }
            }
            Call::Inventory(InventoryCall::PlaceLentAt { name, tile, look }) if self.lent.contains(name) => {
                self.appear(class_of(name), *tile, look.direction.unwrap_or_default());
            }
            _ => {}
        }
    }

    fn is_block(&self, id: FurniId) -> bool {
        self.room_furni.iter().any(|furni| furni.id == id && furni.class.code.contains(BLOCK))
    }

    fn variables(&self) -> Vec<WiredVariable> {
        let holder = |owner: &WiredOwner| match owner {
            WiredOwner::Room => Holder::Room,
            WiredOwner::User(_) => Holder::User,
            WiredOwner::Furni(_) => Holder::Furni,
        };
        let mut all: Vec<WiredVariable> = Vec::new();
        for (owner, WiredValue { name, .. }) in &self.wired {
            let variable = WiredVariable { name: name.clone(), holder: holder(owner), has_value: true };
            if !all.contains(&variable) {
                all.push(variable);
            }
        }
        all
    }

    fn classes(&self) -> BTreeMap<String, FurniClass> {
        let placed = self.room_furni.iter().map(|furni| &furni.class);
        let known = placed.chain(self.furni.iter().map(|furni| &furni.class)).cloned();
        known.chain(self.lent.iter().map(|code| class_of(code))).map(|class| (class.code.clone(), class)).collect()
    }

    pub fn seen(&self, call: &Call) -> Option<Vec<u8>> {
        match call {
            _ if !self.obeys => None,
            Call::Room(RoomCall::Height { tile }) => Some(wire::encode(&Some(self.top(*tile, None)))),
            Call::Furniture(FurnitureCall::Palette { id }) => Some(wire::encode(&if self.is_block(*id) { PALETTE.to_vec() } else { Vec::new() })),
            Call::Furniture(FurnitureCall::Color { id }) => {
                let color = self.is_block(*id).then(|| self.painted.get(&id.number).unwrap_or(&PALETTE[0]));
                Some(wire::encode(&color))
            }
            Call::Wired(WiredCall::Variables {}) => Some(wire::encode(&self.variables())),
            Call::Furniture(FurnitureCall::States { .. }) => Some(wire::encode(&STATES)),
            Call::Furniture(FurnitureCall::ClassNamed { name }) => {
                Some(wire::encode(&self.classes().into_values().find(|class| class.is_called(name))))
            }
            Call::Furniture(FurnitureCall::SearchClasses { words }) => {
                let words = words.to_lowercase();
                let mut found: Vec<FurniClass> = self.classes().into_values().collect();
                let is_code = words.contains('_');
                found.retain(|class| class.name.to_lowercase().contains(&words) || (is_code && class.code.starts_with(&words)));
                Some(wire::encode(&found))
            }
            _ => None,
        }
    }
}

impl<P: Program> Client<P> {
    /// From now on the room does what is asked of its furni, as the hotel does with somebody who has rights: they are moved, raised with
    /// a stacking tile, used, painted when their code has `recolorable`, placed and picked up. Until this is said they stay as they are, and `client.did(…)` says what was asked.
    pub fn room_obeys(&mut self) {
        self.room_is_mine();
        self.world().obeys = true;
    }
}
