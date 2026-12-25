use proto::messages::UnitKind;

use super::AvatarMenu;
use super::choosing::MAX_HAND_ITEM;
use super::info::{self, AvatarInfo, Peer, RoomContext};
use super::own;
use super::peer::Flags;
use crate::host::{Ctx, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomSettings {
    pub room_id: i32,
    pub trade_mode: i32,
    pub guild_room: bool,
    pub moderation: proto::messages::RoomModeration,
}

pub(super) fn flag(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

fn room_context(state: &State) -> RoomContext {
    let room = state.room.as_ref();
    let room_id = room.map_or(0, |r| r.room_id);
    let settings = state.room_settings.filter(|s| s.room_id == room_id);
    RoomContext {
        room_id,
        am_i_owner: room.is_some_and(|r| r.rights.owner),
        my_level: state.controller_level(),
        guild_room: settings.is_some_and(|s| s.guild_room),
        trade_mode: settings.map_or(info::NO_TRADING, |s| s.trade_mode),
        moderation: settings.map(|s| s.moderation),
    }
}

pub fn peer_info(state: &State, index: i32) -> Option<AvatarInfo> {
    let unit = state.units.get(index)?;
    let id = unit.info.web_id;
    let me = state.me.as_ref();
    let social = &state.social;
    let is_friend = state.friends.contains_key(&id);
    let own_role = me.and_then(|m| state.units.map.values().find(|u| u.info.web_id == m.id && u.info.kind == UnitKind::User));
    let own_role = own_role.filter(|own| own.info.web_id != id && !social.is_blocked(id)).map_or(0, |own| own.info.room_group_role);
    let peer = Peer {
        target_level: unit.flat_control,
        is_friend,
        is_ignored: social.is_ignored(id),
        is_blocked: social.is_blocked(id),
        can_be_asked_as_friend: social.can_ask_for_friend(id, is_friend),
        can_be_invited: info::may_invite(own_role, unit.info.room_group_role),
        respect_left: me.map_or(0, |m| m.respect_left),
        respect_replenishes_left: me.map_or(0, |m| m.respect_replenishes_left),
        system_shutdown: state.hotel.availability.shutting_down,
    };
    Some(AvatarInfo::peer(room_context(state), peer))
}

fn hand_items_blocked(ctx: &Ctx) -> bool {
    ctx.state.room.as_ref().is_some_and(|room| room.hand_items_blocked)
}

impl AvatarMenu {
    pub(super) fn flags(&self, ctx: &Ctx) -> Flags {
        let me = ctx.state.me.as_ref();
        let own_carry = me
            .and_then(|m| ctx.state.units.map.values().find(|u| u.info.web_id == m.id && u.info.kind == UnitKind::User))
            .and_then(|u| u.carry)
            .is_some_and(|c| c.item < MAX_HAND_ITEM);
        Flags {
            report: flag(ctx, "infostand.report.show"),
            account_safety_locked: me.is_some_and(|m| m.account_safety_locked),
            citizenship: flag(ctx, "talent.track.citizenship.enabled"),
            pass_hand_item: flag(ctx, "handitem.give.enabled") && own_carry && !hand_items_blocked(ctx),
            relationships: flag(ctx, "relationship.status.enabled"),
            ambassador: me.is_some_and(|m| m.ambassador),
            wired_inspect: ctx.state.wired_inspect_button(),
        }
    }

    pub(super) fn own_viewer(&self, ctx: &Ctx) -> own::Viewer {
        let me = ctx.state.me.as_ref();
        let unit = self.unit.and_then(|i| ctx.state.units.get(i));
        let room = ctx.state.room.as_ref();
        let posture = unit.and_then(|u| u.posture.as_deref()).unwrap_or("std");
        own::Viewer {
            club: me.is_some_and(|m| m.has_club()),
            vip: me.is_some_and(|m| m.has_vip()),
            effect_on: ctx.state.avatar_effects.has_effect_on(),
            effect: unit.map_or(0, |u| u.effect.id),
            posture_stand: posture == "std",
            swim_posture: posture == "swim",
            resting: matches!(posture, "sit" | "lay"),
            can_stand_up: unit.is_some_and(|u| u.can_stand_up),
            dancing: unit.is_some_and(|u| u.dance.is_some()),
            name_change: me.is_some_and(|m| m.name_change_allowed),
            controller: ctx.state.controller_level(),
            owner: room.is_some_and(|r| r.rights.owner),
            carry: unit.and_then(|u| u.carry).map_or(0, |c| c.item),
            wired_inspect: ctx.state.wired_inspect_button(),
            settings: own::Settings {
                expressions_menu: flag(ctx, "avatar.expressions_menu.enabled"),
                signs: flag(ctx, "avatar.signs.enabled"),
                sitting: flag(ctx, "avatar.sitting.enabled"),
                hand_item_drop: flag(ctx, "handitem.drop.enabled") && !hand_items_blocked(ctx),
                effects_widget_disabled: flag(ctx, "memenu.effects.widget.disabled"),
                expression_67: flag(ctx, "avatar.expression.67.enabled"),
            },
        }
    }
}
