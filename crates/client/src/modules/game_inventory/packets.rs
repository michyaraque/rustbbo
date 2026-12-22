use proto::messages::{
    Badge, BotAdded, PetAdded, PetInventoryFragment, PetRequestResult, PostItPlaced, RequestSpamWallPostIt, parse_achievement_level_up,
    parse_badge_point_limits, parse_badges, parse_bot_inventory, parse_furni_list, parse_furni_list_removed, parse_guest_room_result, parse_inventory_items,
    parse_user_badges,
};
use proto::wire::Reader;

use super::{Inventory, bots, by_room, collectibles, selling, trading, variable, wired_trading};
use crate::host::{Ctx, Event};

const BOTS_MAX: &str = "inventory.bots.max";
const POST_IT_TYPE: &str = "post_it";
const POST_IT_TYPE_PREFIX: &str = "post_it_";

impl Inventory {
    pub(super) fn packet_received(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            name if selling::PACKETS.contains(&name) => self.selling_packet(ctx, name, r),
            "UnseenItems" => ctx.state.unseen.parse(r),
            "FurniList" => {
                let Ok(fragment) = parse_furni_list(r) else { return };
                if let Some(boot) = ctx.state.boot.as_ref() {
                    self.info.warn_from(&boot.gamedata.variables);
                }
                self.info.stamp(&fragment.items);
                let total = fragment.total.max(1) as usize;
                if self.fragments.len() != total {
                    self.fragments = vec![None; total];
                }
                if let Some(slot) = self.fragments.get_mut(fragment.index.max(0) as usize) {
                    *slot = Some(fragment.items);
                }
                if self.fragments.iter().all(Option::is_some) {
                    self.items = std::mem::take(&mut self.fragments).into_iter().flatten().flatten().collect();
                    self.loaded = true;
                    self.requested = false;
                    self.outdated = false;
                    self.refresh(ctx);
                }
            }
            "FurniListAddOrUpdate" if self.loaded => {
                let items = parse_inventory_items(r).unwrap_or_default();
                self.info.stamp(&items);
                self.unseen.updated(&items);
                for item in items {
                    match self.items.iter_mut().find(|i| i.id == item.id) {
                        Some(existing) => *existing = item,
                        None => self.items.push(item),
                    }
                }
                self.refresh(ctx);
            }
            "FurniListRemove" => {
                if let Ok(id) = r.int() {
                    self.remove_furni(ctx, &[id]);
                }
            }
            "FurniListRemoveMultiple" => match parse_furni_list_removed(r) {
                Ok(ids) => self.remove_furni(ctx, &ids),
                Err(e) => log::warn!("removed furni: {e}"),
            },
            "PostItPlaced" => {
                let Ok(placed) = PostItPlaced::parse(r) else { return };
                let Some(index) = self.items.iter().position(|i| i.id == placed.id) else { return };
                let item = self.items.remove(index);
                if placed.items_left > 0 {
                    self.items.insert(0, item);
                }
                self.refresh(ctx);
            }
            "RequestSpamWallPostIt" => {
                let Ok(request) = RequestSpamWallPostIt::parse(r) else { return };
                let wall_type = self
                    .items
                    .iter()
                    .find(|i| i.id == request.item_id && i.wall)
                    .and_then(|i| ctx.state.boot.as_ref()?.gamedata.furnidata.wall(i.type_id).map(|k| k.classname.to_string()));
                let object_type = wall_type.filter(|t| t.contains(POST_IT_TYPE_PREFIX)).unwrap_or_else(|| POST_IT_TYPE.to_string());
                ctx.emit(Event::SpamWallPostItRequested { item_id: request.item_id, location: request.location, object_type });
            }
            "BadgePointLimits" => {
                if let Ok(limits) = parse_badge_point_limits(r) {
                    ctx.state.badge_limits.learn(limits);
                    self.refresh_badges(ctx);
                }
            }
            "Badges" => {
                if let Ok(fragment) = parse_badges(r) {
                    self.badges.add_fragment(fragment, &ctx.state.unseen);
                    self.refresh_badges(ctx);
                }
            }
            "UserBadges" => {
                let Ok(user) = parse_user_badges(r) else { return };
                if ctx.state.me.as_ref().is_none_or(|me| me.id != user.user_id) {
                    return;
                }
                for b in user.badges {
                    self.badges.update(Badge { id: 0, code: b.code, owner_count: b.owner_count, rarity: b.rarity }, true, false);
                }
                self.refresh_badges(ctx);
            }
            "AchievementNotification" => {
                if let Ok(up) = parse_achievement_level_up(r) {
                    self.receive_badge(ctx, up.badge);
                    self.badges.remove(&up.removed_badge);
                    self.refresh_badges(ctx);
                }
            }
            "BadgeReceived" => {
                if let Ok(badge) = Badge::parse(r) {
                    self.receive_badge(ctx, badge);
                    self.refresh_badges(ctx);
                }
            }
            "FurniListInvalidate" => {
                self.outdated = true;
                if self.visible {
                    self.request(ctx);
                }
            }
            "PetInventory" => {
                if let Ok(fragment) = PetInventoryFragment::parse(r)
                    && let Some(list) = self.pets.add_fragment(fragment)
                {
                    self.pets_received(ctx, list);
                }
            }
            "PetAddedToInventory" => {
                if let Ok(added) = PetAdded::parse(r) {
                    self.pet_rooms.remove(&added.pet.id);
                    self.pets.add(added.pet);
                    self.refresh_pets(ctx);
                }
            }
            "PetRemovedFromInventory" => {
                if let Ok(id) = r.int() {
                    self.pet_removed(ctx, id);
                }
            }
            "PetHolidayCreditValue" => {
                if let Ok(credits) = r.int() {
                    self.holiday_credits(ctx, credits);
                }
            }
            "SendPetToHolidayResult" => {
                if let Ok(result) = PetRequestResult::parse(r) {
                    self.holiday_answered(ctx, result);
                }
            }
            "BotInventory" => {
                if let Ok(list) = parse_bot_inventory(r) {
                    self.bots.set(list);
                    self.refresh_bots(ctx);
                }
            }
            "BotAddedToInventory" => {
                if let Ok(added) = BotAdded::parse(r) {
                    let max = variable(ctx, BOTS_MAX).and_then(|v| v.trim().parse().ok()).unwrap_or(bots::MAX_DEFAULT);
                    self.bots.add(added.bot, max);
                    self.refresh_bots(ctx);
                }
            }
            "BotRemovedFromInventory" => {
                if let Ok(id) = r.int() {
                    self.bots.remove(id);
                    self.refresh_bots(ctx);
                }
            }
            "RoomEntryInfo" => self.show_awaited_item(ctx),
            by_room::ROOMS => self.rooms_received(ctx, r),
            by_room::PICKED_UP => self.room_emptied(ctx, r),
            collectibles::PACKET => self.tokens_packet(ctx, r),
            name if trading::PACKETS.contains(&name) => self.trade_packet(ctx, name, r),
            name if wired_trading::PACKETS.contains(&name) => self.wired_trade_packet(ctx, name, r),
            "GetGuestRoomResult" => {
                let Ok(result) = parse_guest_room_result(r) else { return };
                self.room_described(&result);
                if !result.forward && Self::room_id(ctx) == Some(result.room.id) {
                    self.pets_allowed = Some((result.room.id, result.room.allow_pets));
                    self.refresh_pets(ctx);
                }
            }
            _ => {}
        }
    }
}
