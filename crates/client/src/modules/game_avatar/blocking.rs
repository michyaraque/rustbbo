use proto::messages::{RoomUnit, UnitKind, WornCollectibles};

use super::{Unit, Units};
use crate::session::social::Social;

const NO_RANK: i32 = -1;
const NO_GROUP: i32 = -1;
const MALE: &str = "M";

fn blanked(info: &RoomUnit) -> RoomUnit {
    RoomUnit {
        name: String::new(),
        motto: String::new(),
        figure: String::new(),
        sex: MALE.into(),
        group_id: NO_GROUP,
        group_name: String::new(),
        achievement_score: 0,
        badges_rank: NO_RANK,
        collectibles: WornCollectibles::default(),
        ..info.clone()
    }
}

impl Unit {
    pub fn info_mut(&mut self) -> &mut RoomUnit {
        self.concealed.as_deref_mut().unwrap_or(&mut self.info)
    }

    fn set_blocked(&mut self, blocked: bool) {
        self.blocked = blocked;
        self.look.forget();
    }

    fn conceal(&mut self) {
        if self.concealed.is_none() {
            let blank = blanked(&self.info);
            self.concealed = Some(Box::new(std::mem::replace(&mut self.info, blank)));
        }
        self.set_blocked(true);
    }

    fn reveal(&mut self) {
        if let Some(info) = self.concealed.take() {
            self.info = *info;
        }
        self.set_blocked(false);
    }
}

impl Units {
    pub fn mark_blocked(&mut self, social: &Social) {
        for unit in self.map.values_mut().filter(|unit| unit.info.kind == UnitKind::User && !unit.blocked) {
            if social.is_blocked(unit.info.web_id) {
                unit.set_blocked(true);
            }
        }
    }

    pub fn block(&mut self, user_id: i32) {
        self.user_mut(user_id).into_iter().for_each(Unit::conceal);
    }

    pub fn unblock(&mut self, user_id: i32) {
        self.user_mut(user_id).into_iter().for_each(Unit::reveal);
    }

    fn user_mut(&mut self, user_id: i32) -> Option<&mut Unit> {
        self.map.values_mut().find(|unit| unit.info.kind == UnitKind::User && unit.info.web_id == user_id)
    }
}
