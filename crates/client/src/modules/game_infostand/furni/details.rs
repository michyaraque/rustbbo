use proto::messages::StuffValues;

use super::super::furni_purchase::Offers;
use super::opening::NFT_CLASS;
use crate::engine::pick::Target;
use crate::host::{Ctx, State};
use crate::modules::game_furni::actions;

pub(super) const ROOM_CONTROLLER: i32 = 1;
pub(super) const GUILD_ADMIN: i32 = 3;
const MODERATOR: i32 = 5;
pub(super) const POLICY_CONTROLLER: i32 = 1;
pub(super) const POLICY_EVERYBODY: i32 = 2;
pub(super) const FURNI_CHEST: i32 = 24;
pub(super) const COINS_CHEST: i32 = 25;
pub(super) const RECOLORABLE_LOGIC: &str = "furniture_recolorable";
const CRACKABLE_LOGIC: &str = "furniture_crackable";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Pickup {
    #[default]
    None,
    Eject,
    Full,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Rights {
    pub(super) room_owner: bool,
    pub(super) level: i32,
    pub(super) any_controller: bool,
}

pub(super) struct FurniData {
    pub(super) id: i32,
    pub(super) type_id: i32,
    pub(super) name: String,
    pub(super) wall: bool,
    pub(super) stickie: bool,
    pub(super) nft: bool,
    pub(super) usage_policy: i32,
    pub(super) owner_id: i32,
    pub(super) owner_name: String,
    pub(super) is_owner: bool,
    pub(super) rights: Rights,
    pub(super) label_settings: bool,
    pub(super) offers: Offers,
    pub(super) expiration: f64,
}

impl FurniData {
    pub(super) fn of(ctx: &Ctx, boot: &crate::host::Boot, target: Target) -> Option<Self> {
        let furnidata = &boot.gamedata.furnidata;
        let (id, wall, class, info, usage_policy, owner_id, owner_name) = match target {
            Target::Furni(id) => {
                let f = ctx.state.furni.floor.get(&id)?;
                (
                    id,
                    false,
                    f.class.clone(),
                    furnidata.floor(f.object.type_id)?,
                    f.object.usage_policy,
                    f.object.owner_id,
                    f.object.owner_name.clone(),
                )
            }
            Target::WallItem(id) => {
                let f = ctx.state.furni.wall.get(&id)?;
                (id, true, f.class.clone(), furnidata.wall(f.type_id)?, f.usage_policy, f.owner_id, f.owner_name.clone())
            }
            Target::Unit(_) => return None,
        };
        let name = match class.strip_prefix("poster") {
            Some(n) if wall => boot.gamedata.texts.get(&format!("poster_{}_name", n.trim())).unwrap_or_default(),
            _ => info.name.to_string(),
        };
        let room = ctx.state.room.as_ref();
        let me = ctx.state.me.as_ref();
        let expiration = match target {
            Target::Furni(id) => ctx.state.furni.floor.get(&id).map_or(-1.0, |f| {
                let left = f.object.expiry as f64;
                if left < 0.0 { left } else { (left - (ctx.time() * 1000.0 - f.received_ms) / 1000.0).max(0.0) }
            }),
            _ => -1.0,
        };
        let offers = Offers {
            purchase: info.offer_id,
            rent: info.rent_offer_id,
            builders_club: info.bc_offer_id,
            buyout: info.buyout,
            rent_buyout: info.rent_buyout,
            available_for_builders_club: info.builders_club,
        };
        Some(Self {
            offers,
            expiration,
            id,
            type_id: info.id,
            name,
            wall,
            stickie: class.contains("post_it"),
            nft: info.classname.starts_with(NFT_CLASS),
            usage_policy,
            owner_id,
            owner_name,
            is_owner: me.is_some_and(|m| m.id == owner_id),
            label_settings: !wall && !ctx.state.is_play_testing() && ctx.state.furni_labels.label(id).is_some() && ctx.state.wired_write(),
            rights: Rights {
                room_owner: room.is_some_and(|r| r.rights.owner),
                level: ctx.state.controller_level(),
                any_controller: me.is_some_and(|m| m.security_level >= MODERATOR),
            },
        })
    }
}

pub(super) fn crackable_hits(state: &State, target: Target) -> Option<(i32, i32)> {
    let Target::Furni(id) = target else { return None };
    if actions::logic_of(state, id) != Some(CRACKABLE_LOGIC) {
        return None;
    }
    Some(match state.furni.floor.get(&id)?.object.data.values {
        StuffValues::Crackable { hits, target } => (hits, target),
        _ => (0, 0),
    })
}
